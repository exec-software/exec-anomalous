//! One-shot planning for the opt-in serial peer. The input and the planner
//! are distinct immutable build artifacts. Only the latter gets an RX mapping.
use super::super::ny_peer_plan::{admitted, bindings, offer_bytes};
use super::*;

pub(super) const input_pages: u64 = 3;

unsafe extern "C" {
    static kernel_rodata_start: u8;
    static kernel_rodata_end: u8;
    static x86_64_ny_plan_code_start: u8;
    static x86_64_ny_plan_code_end: u8;
    static x86_64_ny_plan_input_start: u8;
    static x86_64_ny_plan_input_end: u8;
    static x86_64_ny_plan_exit: u8;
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

fn input_base(writable: u64) -> u64 {
    writable + native_writable_pages * page_size
}

/// The caller owns both inactive, exclusive extents. They are not yet mapped
/// in any user root. The original file always stays in supervisor rodata.
pub(super) unsafe fn populate(
    image: &task_image,
    code: physical_range,
    writable: physical_range,
    length: usize,
) -> Result<(), &'static str> {
    match image {
        task_image::native => Ok(()),
        task_image::planner { input, .. } => {
            if writable.length != (native_writable_pages + input_pages) * page_size
                || input.len() as u64 > input_pages * page_size
            {
                return Err("ny_plan_input_extent");
            }
            let destination = input_base(writable.base) as *mut u8;
            // SAFETY: The checked extension of the private RW/NX lease fits
            // the complete input and is disjoint from linked rodata.
            unsafe { ptr::copy_nonoverlapping(input.as_ptr(), destination, input.len()) };
            if !payload_matches(input.as_ptr(), input.len(), destination as u64) {
                return Err("ny_plan_input_copy");
            }
            Ok(())
        }
        task_image::prepared(plan) => {
            if length as u64 > code.length {
                return Err("ny_plan_code_extent");
            }
            // SAFETY: The inactive code lease covers the checked template.
            // This borrow ends before the first user mapping is installed.
            let bytes = unsafe { core::slice::from_raw_parts_mut(code.base as *mut u8, length) };
            plan.populate(bytes)
        }
    }
}

pub(super) fn prepare(
    allocator: &mut frame_allocator<'_>,
    kernel_cr3: u64,
    header: &vessel_header,
    screen: *mut screen_console,
) -> Result<task_image, &'static str> {
    let code = artifact(
        ptr::addr_of!(x86_64_ny_plan_code_start),
        ptr::addr_of!(x86_64_ny_plan_code_end),
        code_pages * page_size,
    )?;
    let input = artifact(
        ptr::addr_of!(x86_64_ny_plan_input_start),
        ptr::addr_of!(x86_64_ny_plan_input_end),
        input_pages * page_size,
    )?;
    let template = artifact(
        ptr::addr_of!(x86_64_ny_vessel_payload_start),
        ptr::addr_of!(x86_64_ny_vessel_payload_end),
        header.image_length,
    )?;
    let slot = ptr::addr_of!(x86_64_ny_plan_exit);
    let exit_return = u64::from_le_bytes(
        artifact(slot, slot.wrapping_add(8), 8)?
            .try_into()
            .map_err(|_| "ny_plan_exit_slot")?,
    );
    if !(code_address..code_address + code.len() as u64).contains(&exit_return) {
        return Err("ny_plan_exit_return");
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
        &planner_header,
        screen,
        vessel_mode::planning,
        &task_image::planner { code, input },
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
        input_base(task.space.writable_base),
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
        return Err("ny_plan_retirement");
    }
    if status != Some(0) {
        return Err("ny_plan_declined");
    }
    if !unchanged {
        return Err("ny_plan_input_changed");
    }
    // Only immutable kernel sources survive retirement. The offer selects
    // spans, never a pointer into the discarded address space.
    admitted::check(template, code_address, header.peer_entry, input, &offer)
        .map(task_image::prepared)
}

// Called only once the peer has passed the full post-mapping readback.
pub(super) fn report(serial: &mut serial_port, image: &task_image) -> Result<(), &'static str> {
    let task_image::prepared(plan) = image else {
        return Err("ny_plan_missing");
    };
    writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.ny_vessel.image.prepared","level":"info","input_bytes":{},"copied_bytes":{},"bindings":{},"planner_exits":1,"planner_released":true}}"#,
        plan.input_bytes, plan.copied_bytes(), bindings
    ).map_err(|_| "ny_plan_report_failed")
}
