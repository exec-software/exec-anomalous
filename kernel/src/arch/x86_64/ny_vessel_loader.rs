//! Receive one bounded sequence of reviewed console applications. Only the
//! catalog is linked into the kernel. Each task gets a separate user root.
use super::super::ny_console_load::{max_file_bytes, receive, receive_count, validate_catalog};
use super::*;

const source_pages: u64 = (max_file_bytes as u64).div_ceil(page_size);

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
    let approved = validate_catalog(catalog)?;
    writeln!(
        serial,
        r#"{{"schema":1,"event":"kernel.console_loader.ready","level":"info","transport":"com1","approved":{approved},"max_programs":8,"max_file_bytes":{max_file_bytes}}}"#
    ).map_err(|_| "console_loader_report")?;
    // Use the full serial frame budget even for the largest ELF. Each
    // part has one bounded allowance shared across all of its bytes.
    let count = receive_count(|part| serial.receive_raw(part))?;
    for index in 1..=count {
        writeln!(
            serial,
            r#"{{"schema":1,"event":"kernel.console_loader.request","level":"info","index":{index}}}"#
        ).map_err(|_| "console_loader_report")?;
        let (header, space) = prepare(allocator, kernel_cr3, serial, catalog, index)?;
        console_ready(serial, &header)?;
        screen = run_once(
            allocator,
            kernel_cr3,
            &header,
            vessel_mode::console,
            screen,
            serial,
            initial,
            Some(space),
        )?;
        // run_once has already checked the allocator, mappings and channel.
        // Do not start receiving the next image in a task's address space.
        if paging::read_cr3() != kernel_cr3 || !maskable_interrupts_are_disabled() {
            return Err("console_loader_root_not_restored");
        }
    }
    Ok(())
}

fn prepare(
    allocator: &mut frame_allocator<'_>,
    kernel_cr3: u64,
    serial: &mut serial_port,
    catalog: &[u8],
    index: usize,
) -> Result<(vessel_header, task_space), &'static str> {
    let initial = allocator.accounting();
    let mut lease = allocate_pages(allocator, source_pages, "console_loader_source_allocation")?;
    let prepared = (|| {
        let range = lease
            .range()
            .filter(|r| r.length == source_pages * page_size)
            .ok_or("console_loader_source_extent")?;
        // SAFETY: No user mappings refer to this exclusive zeroed lease.
        // Its checked pages cover the entire fixed receive capacity. Both
        // the borrow and the RX subslice end before the release below.
        let buffer =
            unsafe { core::slice::from_raw_parts_mut(range.base as *mut u8, max_file_bytes) };
        let file = receive(catalog, buffer, |part| serial.receive_raw(part))?;
        let header = checked_header(file.words, file.rx.len())?;
        if header.console_return == header.exit_return {
            return Err("console_vessel_profile_invalid");
        }
        let space = prepare_task_space(
            allocator,
            kernel_cr3,
            &task_image::native(&header),
            Some(file.rx),
        )?;
        Ok((header, space, file.file_bytes, file.digest))
    })();
    // SAFETY: Only the independently mapped, read-back-verified copy of the
    // executable can survive. The full ELF never enters the user root.
    unsafe { allocator.release_with(&mut lease, |range| memory::clear_and_verify(range)) }
        .map_err(|_| "console_loader_source_release")?;
    if prepared.is_err() && allocator.accounting() != initial {
        return Err("console_loader_source_accounting");
    }
    let (header, space, input_bytes, digest) = prepared?;
    write!(serial,
        r#"{{"schema":1,"event":"kernel.console_loader.accepted","level":"info","index":{index},"source_released":true,"input_bytes":{input_bytes},"sha256":""#
    ).map_err(|_| "console_loader_report")?;
    for byte in digest {
        write!(serial, "{byte:02x}").map_err(|_| "console_loader_report")?;
    }
    writeln!(serial, "\"}}").map_err(|_| "console_loader_report")?;
    Ok((header, space))
}
