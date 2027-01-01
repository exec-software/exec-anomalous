//! Receive one bounded sequence of reviewed console applications. Only the
//! catalog is linked into the kernel. Each task gets a separate user root.
use super::super::ny_console_load::{
    catalog_limits, max_input_bytes, output_header_bytes, output_range, receive, receive_count,
    receive_input, report_output, request_input, transfer, validate_catalog, validate_output_input,
};
use super::*;

unsafe extern "C" {
    static kernel_rodata_start: u8;
    static kernel_rodata_end: u8;
    static x86_64_console_catalog_start: u8;
    static x86_64_console_catalog_end: u8;
}

fn catalog() -> Result<&'static [u8], &'static str> {
    let start = ptr::addr_of!(x86_64_console_catalog_start);
    let end = ptr::addr_of!(x86_64_console_catalog_end);
    if start < ptr::addr_of!(kernel_rodata_start)
        || end > ptr::addr_of!(kernel_rodata_end)
        || start >= end
    {
        return Err("console_loader_catalog_extent");
    }
    // SAFETY: Both symbols bound one nonempty linked span in immutable
    // supervisor rodata. The header and record count are checked separately.
    Ok(unsafe { core::slice::from_raw_parts(start, end as usize - start as usize) })
}

pub(super) fn run(
    allocator: &mut frame_allocator<'_>,
    kernel_cr3: u64,
    mut screen: screen_console,
    serial: &mut serial_port,
    initial: frame_accounting,
) -> Result<(), &'static str> {
    let catalog = catalog()?;
    let catalog_limits {
        approved,
        max_file_bytes,
    } = validate_catalog(catalog)?;
    // Exercise admission and restoration before promising a CPU profile.
    // No state remains active while receiving untrusted transport bytes.
    #[cfg(feature = "ny_console_fp_loader_test")]
    let profile_field = {
        let mut cpu = console_cpu::new();
        // SAFETY: This preflight runs exclusively on the bootstrap processor
        // with IF and NMI masked. No user state is selected or published.
        unsafe { cpu.prepare()? };
        if !unsafe { cpu.finish() } {
            return Err("console_loader_cpu_preflight");
        }
        r#","cpu_profile":"x87_sse2""#
    };
    #[cfg(not(feature = "ny_console_fp_loader_test"))]
    let profile_field = "";
    writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.console_loader.ready","level":"info","transport":"com1","approved":{approved},"max_programs":8,"max_file_bytes":{max_file_bytes}{profile_field}}}"#
    ).map_err(|_| "console_loader_report")?;
    // Use the full serial frame budget even for the largest ELF. Each
    // part has one bounded allowance shared across all of its bytes.
    let count = receive_count(|part| serial.receive_raw(part))?;
    for index in 1..=count {
        writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.console_loader.request","level":"info","index":{index}}}"#
        ).map_err(|_| "console_loader_report")?;
        let (mut header, space) = prepare(
            allocator,
            kernel_cr3,
            serial,
            catalog,
            index,
            max_file_bytes,
        )?;
        console_ready(serial, &header)?;
        // run_once also reports the deliveries its peer observed; a console
        // launch has no peer, so the count is not read here.
        let (next_screen, _) = run_once(
            allocator,
            kernel_cr3,
            &mut header,
            #[cfg(feature = "ny_selectable_peer_test")]
            session::single,
            vessel_mode::console,
            screen,
            serial,
            initial,
            Some(space),
        )?;
        screen = next_screen;
        // run_once has already checked the allocator, mappings and channel.
        // Do not start receiving the next image in a task's address space.
        if paging::read_cr3() != kernel_cr3 || !maskable_interrupts_are_disabled() {
            return Err("console_loader_root_not_restored");
        }
    }
    Ok(())
}

pub(super) const input_tag: u64 = 0x3150_4e49_0000_0000;
const _: () = {
    assert!(vessel_layout::compact.mailbox_address() + page_size == 0x6000_0000_6000);
    assert!(vessel_layout::large.mailbox_address() + page_size == 0x6000_0001_0000);
    assert!(vessel_layout::expanded.mailbox_address() + page_size == 0x6000_0010_2000);
};

pub(super) fn extra_pages(input: Option<&[u8]>) -> u64 {
    // Map at least one valid page for an explicitly empty snapshot.
    input.map_or(0, |data| (data.len().max(1) as u64).div_ceil(page_size))
}

/// The caller holds a fresh, unmapped RW/NX extent disjoint from the
/// supervisor's input. Only the tail beyond the mailbox may be written.
pub(super) unsafe fn populate(
    data: &[u8],
    writable: physical_range,
    layout: vessel_layout,
) -> Result<(), &'static str> {
    let start = layout.writable_pages() * page_size;
    if data.len() > max_input_bytes
        || writable.length != start + extra_pages(Some(data)) * page_size
    {
        return Err("console_input_extent");
    }
    let destination = writable.base + start;
    // SAFETY: The checked tail of this private lease covers the full input.
    unsafe { ptr::copy_nonoverlapping(data.as_ptr(), destination as *mut u8, data.len()) };
    compiler_fence(Ordering::SeqCst);
    if !payload_matches(data.as_ptr(), data.len(), destination) {
        return Err("console_input_copy");
    }
    Ok(())
}

/// The callback may return only owned results, never a borrow into the
/// supervisor buffer. A refused transfer must restore the frame ledger.
fn with_source<T>(
    allocator: &mut frame_allocator<'_>,
    capacity: usize,
    consume: impl FnOnce(&mut frame_allocator<'_>, &mut [u8]) -> Result<T, &'static str>,
) -> Result<T, &'static str> {
    let initial = allocator.accounting();
    // The catalog determines the executable lease before any frame arrives.
    // Snapshot delivery always gets its own smaller lease.
    let source_pages = (capacity as u64).div_ceil(page_size);
    let mut lease = allocate_pages(allocator, source_pages, "console_loader_source_allocation")?;
    let result = (|| {
        let range = lease
            .range()
            .filter(|r| r.length == source_pages * page_size)
            .ok_or("console_loader_source_extent")?;
        // SAFETY: No user mappings refer to this exclusive zeroed lease.
        // Its checked pages cover the entire requested receive capacity.
        let buffer = unsafe { core::slice::from_raw_parts_mut(range.base as *mut u8, capacity) };
        consume(allocator, buffer)
    })();
    // SAFETY: The callback is finished and all its source borrows have ended.
    unsafe { allocator.release_with(&mut lease, |range| memory::clear_and_verify(range)) }
        .map_err(|_| "console_loader_source_release")?;
    if result.is_err() && allocator.accounting() != initial {
        return Err("console_loader_source_accounting");
    }
    result
}

fn finish_digest(serial: &mut serial_port, digest: &[u8; 32]) -> Result<(), &'static str> {
    for byte in digest {
        write!(serial, "{byte:02x}").map_err(|_| "console_loader_report")?;
    }
    writeln!(serial, "\"}}").map_err(|_| "console_loader_report")
}

fn prepare(
    allocator: &mut frame_allocator<'_>,
    kernel_cr3: u64,
    serial: &mut serial_port,
    catalog: &[u8],
    index: usize,
    max_file_bytes: usize,
) -> Result<(vessel_header, task_space), &'static str> {
    let (header, space, input_bytes, digest, snapshot) =
        with_source(allocator, max_file_bytes, |allocator, buffer| {
            let file = receive(catalog, buffer, |part| serial.receive_raw(part))?;
            let header = checked_header(file.words, file.rx.len(), profile::standard)?;
            if header.console_return == header.exit_return {
                return Err("console_vessel_profile_invalid");
            }
            let make_space = |allocator: &mut frame_allocator<'_>, input: Option<&[u8]>| {
                prepare_task_space(
                    allocator,
                    kernel_cr3,
                    &task_image::native(&header),
                    Some(task_delivery { rx: file.rx, input }),
                )
            };
            let (space, snapshot) = if file.transfer != transfer::program {
                // Ask for data only once the complete ELF has matched a trusted
                // catalog record. The sender checks both the index and digest.
                request_input(serial, index, &file).map_err(|_| "console_loader_report")?;
                with_source(allocator, max_input_bytes, |allocator, buffer| {
                    let input = receive_input(index, &file.digest, buffer, |part| {
                        serial.receive_raw(part)
                    })?;
                    let output = if file.transfer == transfer::input_output {
                        validate_output_input(input.bytes)?;
                        Some(output_binding {
                            index,
                            recipient: file.digest,
                        })
                    } else {
                        None
                    };
                    let mut space = make_space(allocator, Some(input.bytes))?;
                    space.output = output;
                    Ok((space, Some((input.bytes.len(), input.digest))))
                })?
            } else {
                (make_space(allocator, None)?, None)
            };
            Ok((header, space, file.file_bytes, file.digest, snapshot))
        })?;
    write!(serial,
        r#"{{"schema":1,"event":"kernel.console_loader.accepted","level":"info","index":{index},"source_released":true,"input_bytes":{input_bytes},"sha256":""#
    ).map_err(|_| "console_loader_report")?;
    finish_digest(serial, &digest)?;
    if let Some((bytes, hash)) = snapshot {
        write!(serial,
            r#"{{"schema":1,"event":"kernel.console_loader.input_ready","level":"info","index":{index},"source_released":true,"bytes":{bytes},"sha256":""#
        ).map_err(|_| "console_loader_report")?;
        finish_digest(serial, &hash)?;
    }
    Ok((header, space))
}

/// Retained by the supervisor and bound to this occurrence of the approved ELF.
pub(super) struct output_binding {
    index: usize,
    recipient: [u8; 32],
}

/// # Safety
///
/// The caller holds the completed task's exclusive, still mapped writable
/// lease after returning to the kernel root. User execution cannot resume.
pub(super) unsafe fn finish_output(
    space: &task_space,
    code: Option<i32>,
    serial: &mut serial_port,
) -> Result<(), &'static str> {
    let Some(binding) = &space.output else {
        return Ok(());
    };
    if code != Some(0) {
        return Ok(());
    }
    if space.layout != vessel_layout::expanded
        || space.input_length.is_none_or(|n| n < output_header_bytes)
    {
        return Err("console_output_layout");
    }
    compiler_fence(Ordering::SeqCst);
    let snapshot = space.mailbox_alias() + page_size;
    // SAFETY: This occurrence's checked input mapping starts directly after
    // the mailbox and contains at least the fixed descriptor. Alignment is one.
    let descriptor = unsafe { &*(snapshot as *const [u8; output_header_bytes]) };
    let range = output_range(descriptor)?;
    // SAFETY: The validated range lies entirely in the first 160 state pages
    // of this same lease. Neither alias can escape past the return to retirement.
    let state = space.writable_base as *const u8;
    let bytes = unsafe { core::slice::from_raw_parts(state.add(range.start), range.len()) };
    report_output(serial, binding.index, &binding.recipient, bytes)
        .map_err(|_| "console_loader_report")
}
