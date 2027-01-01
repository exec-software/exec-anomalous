//! Bounded serial delivery for a planned peer. Only a digest, planner
//! and empty native template for each supported profile travel in the boot image.
use super::super::ny_peer_plan::{
    admitted, bindings, check_planner_exit, image_error, input_length, offer_bytes, receive_image,
    refusal,
};
use super::*;
use sha2::{Digest, Sha256};

pub(super) const input_pages: u64 = (input_length as u64).div_ceil(page_size);

pub(super) enum source<'a> {
    native,
    planner {
        code: &'static [u8],
        input: &'a [u8],
    },
    prepared(&'a admitted<'a>),
}

unsafe extern "C" {
    static kernel_rodata_start: u8;
    static kernel_rodata_end: u8;
    static x86_64_ny_plan_code_start: u8;
    static x86_64_ny_plan_code_end: u8;
    static x86_64_ny_plan_digest: u8;
    static x86_64_ny_plan_exit: u8;
}

pub(super) struct carrier {
    pub(super) start: *const u8,
    pub(super) end: *const u8,
    pub(super) digest: *const u8,
    pub(super) exit: *const u8,
}

impl carrier {
    pub(super) fn primary() -> Self {
        Self {
            start: ptr::addr_of!(x86_64_ny_plan_code_start),
            end: ptr::addr_of!(x86_64_ny_plan_code_end),
            digest: ptr::addr_of!(x86_64_ny_plan_digest),
            exit: ptr::addr_of!(x86_64_ny_plan_exit),
        }
    }
}

fn artifact(start: *const u8, end: *const u8, limit: u64) -> Result<&'static [u8], &'static str> {
    let length = (end as usize)
        .checked_sub(start as usize)
        .ok_or("ny_plan_artifact_extent")?;
    if start < ptr::addr_of!(kernel_rodata_start)
        || end > ptr::addr_of!(kernel_rodata_end)
        || length == 0
        || length as u64 > limit
    {
        return Err("ny_plan_artifact_extent");
    }
    // SAFETY: Both labels bound one nonempty, immutable linked rodata span.
    Ok(unsafe { core::slice::from_raw_parts(start, length) })
}

fn input_base(launch_profile: profile, writable: u64) -> u64 {
    writable + launch_profile.writable_pages() * page_size
}

/// The caller owns both inactive, exclusive extents. They are not yet mapped
/// in any user root. The original file stays in a separate supervisor lease.
pub(super) unsafe fn populate(
    launch_profile: profile,
    image: &source<'_>,
    code: physical_range,
    writable: physical_range,
    length: usize,
) -> Result<(), &'static str> {
    match image {
        source::native => Ok(()),
        source::planner { input, .. } => {
            if writable.length != (launch_profile.writable_pages() + input_pages) * page_size
                || input.len() as u64 > input_pages * page_size
            {
                return Err("ny_plan_input_extent");
            }
            let destination = input_base(launch_profile, writable.base) as *mut u8;
            // SAFETY: The checked extension of the private RW/NX lease fits
            // the complete input and is disjoint from the supervisor lease.
            unsafe { ptr::copy_nonoverlapping(input.as_ptr(), destination, input.len()) };
            if !payload_matches(input.as_ptr(), input.len(), destination as u64) {
                return Err("ny_plan_input_copy");
            }
            Ok(())
        }
        source::prepared(plan) => {
            if length as u64 > code.length {
                return Err("ny_plan_code_extent");
            }
            #[cfg(feature = "ny_filter_peer_test")]
            if launch_profile == profile::filter {
                if writable.length != launch_profile.writable_pages() * page_size {
                    return Err("ny_plan_filter_writable_extent");
                }
                // SAFETY: The inactive, cleared writable lease covers the
                // prefix before the mailbox. Only the verified state area
                // can receive a mode cell after this check.
                let private = unsafe {
                    core::slice::from_raw_parts(
                        writable.base as *const u8,
                        launch_profile.mailbox_offset() as usize,
                    )
                };
                plan.filter_data(private)?;
            }
            // SAFETY: The inactive code lease covers the checked template.
            // This borrow ends before the first user mapping is installed.
            let bytes = unsafe { core::slice::from_raw_parts_mut(code.base as *mut u8, length) };
            plan.populate(bytes)
        }
    }
}

fn prepare<'a>(
    allocator: &mut frame_allocator<'_>,
    kernel_cr3: u64,
    header: &vessel_header,
    screen: *mut screen_console,
    input: &'a [u8],
) -> Result<admitted<'a>, image_error> {
    let bundle = header.profile.carrier();
    let code = artifact(bundle.plan.start, bundle.plan.end, code_pages * page_size)?;
    let template = artifact(
        bundle.payload_start,
        bundle.payload_end,
        header.image_length,
    )?;
    let slot = bundle.plan.exit;
    let exit_return = u64::from_le_bytes(
        artifact(slot, slot.wrapping_add(8), 8)?
            .try_into()
            .map_err(|_| "ny_plan_exit_slot")?,
    );
    if !(code_address..code_address + code.len() as u64).contains(&exit_return) {
        return Err("ny_plan_exit_return".into());
    }
    let planner_header = vessel_header {
        image_length: code.len() as u64,
        entry: code_address,
        exit_return,
        ..*header
    };
    let initial = allocator.accounting();
    let mut task = prepare_peer(
        allocator,
        kernel_cr3,
        screen,
        vessel_mode::planning,
        &task_image {
            header: &planner_header,
            source: source::planner { code, input },
        },
    )?;
    // Enter directly from the bootstrap stack. No other task exists yet.
    execute_task(
        &mut task.context,
        &task.space,
        task.task,
        kernel_cr3,
        code_address,
        true,
    )?;
    let arena = task.space.arena_alias();
    check_run_evidence(&task.context, task.task, arena)?;
    let status = task.context.exit_code;
    let unchanged = payload_matches(
        input.as_ptr(),
        input.len(),
        input_base(header.profile, task.space.writable_base),
    );
    let mut offer = [0u8; offer_bytes];
    // SAFETY: The kernel root is restored. The inactive task still owns
    // the whole arena page and the fixed offer fits in its first 112 bytes.
    unsafe { ptr::copy_nonoverlapping(arena as *const u8, offer.as_mut_ptr(), offer.len()) };
    let cleared = clear_and_verify_bytes(&mut task.context.scratch)
        && clear_and_verify_bytes(&mut task.context.console_copy);
    release_peer(allocator, &mut task)?;
    if !cleared
        || allocator.accounting() != initial
        || task.context.tasks.active_count() != 0
        || task.context.circles.accounting().circles != 0
        || task.context.channel.is_some()
        || !active_context.load(Ordering::Acquire).is_null()
        || gate_active.load(Ordering::Acquire)
    {
        return Err("ny_plan_retirement".into());
    }
    check_planner_exit(status, unchanged, &offer)?;
    // All references in the offer are offsets. Only the template and
    // our original receive buffer supply bytes after planner retirement.
    admitted::check(template, code_address, header.peer_entry, input, &offer)
}

/// COM1 is already initialized. Keep the receive lease outside both user
/// roots and release it on framing, planning, identity or console input rejection too.
pub(super) fn receive_peer(
    allocator: &mut frame_allocator<'_>,
    kernel_cr3: u64,
    header: &vessel_header,
    screen: *mut screen_console,
    serial: &mut serial_port,
    #[cfg(feature = "ny_selectable_peer_test")] launch: session,
) -> Result<peer_handoff, image_error> {
    let initial = allocator.accounting();
    let mut lease = allocate_pages(allocator, input_pages, "ny_plan_source_allocation")?;
    let received = (|| {
        let range = lease
            .range()
            .filter(|r| r.length == input_pages * page_size)
            .ok_or("ny_plan_source_extent")?;
        // SAFETY: These freshly cleared, exclusively leased frames cover
        // input_length. No user mapping ever refers to this storage. All
        // borrows, including the validated transfers, end in this closure.
        let input = unsafe { core::slice::from_raw_parts_mut(range.base as *mut u8, input_length) };
        receive_image(input, |part| {
            serial
                .receive_bounded(part, peer_polls)
                .map_err(|_| "ny_plan_transfer_failed")
        })?;

        // Only the trusted Ny planner can run at this point. It inspects a
        // separate NX copy. Even a valid offer cannot authorize changed code.
        let plan = prepare(allocator, kernel_cr3, header, screen, input)?;
        let digest: [u8; 32] = Sha256::digest(&*input).into();
        let pin = header.profile.carrier().plan.digest;
        if artifact(pin, pin.wrapping_add(32), 32)? != digest {
            return Err(image_error::refused(refusal::digest));
        }
        write!(serial, r#"{{"schema":1,"event":"kernel.ny_vessel.image.accepted","level":"info","transport":"com1","input_bytes":{},"sha256":""#, plan.input_bytes)
            .map_err(|_| "ny_plan_report_failed")?;
        for byte in digest {
            write!(serial, "{byte:02x}").map_err(|_| "ny_plan_report_failed")?;
        }
        writeln!(serial, "\"}}").map_err(|_| "ny_plan_report_failed")?;
        #[cfg(feature = "ny_selectable_peer_test")]
        let text = match header.profile {
            profile::standard => receive_key_text(serial)?,
            profile::filter if launch == session::stream => receive_peer_text(serial)?.stream()?,
            profile::filter if launch == session::failover => {
                receive_peer_text(serial)?.supervise()?
            }
            profile::filter => receive_peer_text(serial)?,
        };
        #[cfg(not(feature = "ny_selectable_peer_test"))]
        let text = receive_peer_text(serial)?;
        let peer = prepare_peer(
            allocator,
            kernel_cr3,
            screen,
            vessel_mode::peering(Some(text)),
            &task_image {
                header,
                source: source::prepared(&plan),
            },
        )?;
        Ok((peer, plan.input_bytes, plan.copied_bytes()))
    })();
    // SAFETY: No borrow escaped. The planner has its own copy and only
    // fully populated, read-back-checked peer frames can survive success.
    unsafe { allocator.release_with(&mut lease, |range| memory::clear_and_verify(range)) }
        .map_err(|_| "ny_plan_source_release")?;
    if received.is_err() && allocator.accounting() != initial {
        return Err("ny_plan_source_accounting".into());
    }
    let (peer, input_bytes, copied_bytes) = received?;
    write!(
        serial,
        r#"{{"schema":1,"event":"kernel.ny_vessel.image.prepared","level":"info","input_bytes":{},"copied_bytes":{},"bindings":{},"planner_exits":1,"planner_released":true,"source_released":true"#,
        input_bytes, copied_bytes, bindings
    ).map_err(|_| "ny_plan_report_failed")?;
    #[cfg(feature = "ny_filter_peer_test")]
    if header.profile == profile::filter {
        write!(serial, r#","zeroed_bytes":{}"#, filter::zeroed_bytes)
            .map_err(|_| "ny_plan_report_failed")?;
    }
    writeln!(serial, "}}").map_err(|_| "ny_plan_report_failed")?;
    // Walk the peer's private tables independently of the mapping policy.
    // Both physical destinations and the effective rights must match.
    let space = &peer.space;
    let code = space
        .root
        .validate_mapping(code_address)
        .map_err(|_| "ny_plan_text_walk")?;
    let data = space
        .root
        .validate_mapping(code_address + page_size)
        .map_err(|_| "ny_plan_data_walk")?;
    validate_mapping(code, space.code_page, false, true)?;
    validate_mapping(data, space.code_page + page_size, false, false)?;
    if !paging::protections_are_enabled() {
        return Err("ny_plan_protection_disabled".into());
    }
    writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.ny_vessel.image.sections","level":"info","code_pages":1,"read_only_pages":1,"code_writable":{},"data_writable":{},"data_executable":{},"verified":true}}"#,
        code.permissions.writable, data.permissions.writable, data.permissions.executable
    ).map_err(|_| "ny_plan_report_failed")?;
    Ok(peer)
}
