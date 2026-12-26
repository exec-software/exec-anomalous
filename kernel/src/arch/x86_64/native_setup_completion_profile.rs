//! One native setup-completion vessel and one controller-owned IDE extent.

use super::super::super::arena_profile::setup_arena_bases as arena_bases;
pub(super) use super::super::super::arena_profile::setup_completion_code_pages as program_code_pages;
use super::super::super::native_storage_device::{device, extent_sectors, sector_bytes};
use super::*;
use anomalous_native_runtime::{
    execution_report::{reason, report, report_bytes, status},
    program_setup_clock_read_operation as clock_read,
    program_setup_sector_flush_operation as sector_flush,
    program_setup_sector_read_operation as sector_read,
    program_setup_sector_write_operation as sector_write,
};

pub(super) const arena_bytes: u64 = 1_310_720;
pub(super) const stack_bytes: u64 = 1_048_576;
pub(super) const expected_data_frames: usize =
    (program_code_pages + (arena_bytes + stack_bytes) / paging::page_size + 6) as usize;
pub(super) const setup_grants: u64 =
    service::setup_state_read | service::setup_state_write | service::setup_clock_read;
const read_trace: u64 = 0x12345;
const commit_trace: u64 = 0x123459bab;
const count: usize = 2;
const fuel: u64 = 4096;
const sector_read_mask: u64 = 31;
const edition_length: u64 = 53_092;
const edition_reads: u64 = edition_length.div_ceil(paging::page_size);
const full_ceiling: u64 = 0x189;
const denied_ceiling: u64 = 0x89;

pub(super) fn scenario(index: usize) -> scenario_profile {
    scenario_profile {
        base: *arena_bases
            .get(index)
            .unwrap_or_else(|| fail("setup_completion_scenario")),
        console_handle: 0x62 + index as u64,
        granted_services: service::file_read
            | service::console_write
            | if index == 0 {
                setup_grants & !service::setup_state_write
            } else {
                setup_grants
            },
        edition_handle: 0x41 + index as u64,
        edition_length,
        arguments: b"fuel=4096",
        source_fnv: 0xfef80a8f09f4b3c9,
        source_name: b"opt/anomalous-setup-completion",
        state_handle: Some(0x83 + index as u64),
    }
}

pub(super) struct boot_context {
    device: device,
    clock: Option<i64>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct observation {
    sector_attempts: u64,
    sector_read_mask: u64,
    sector_reads: u64,
    sector_writes: u64,
    sector_flushes: u64,
    sector_trace: u64,
    clock_attempts: u64,
    clock_reads: u64,
    clock_ms: Option<i64>,
    rejected: u64,
}

pub(super) struct binding {
    owner: task_identity,
    handle: Option<u64>,
    grants: u64,
    page: u64,
    device: *mut device,
    clock: Option<i64>,
    clock_present: bool,
    seen: observation,
}

impl binding {
    pub(super) fn new(
        selected: scenario_profile,
        owner: task_identity,
        context: &mut boot_context,
    ) -> Self {
        Self {
            owner,
            handle: selected.state_handle,
            grants: selected.granted_services & setup_grants,
            page: selected.base + arena_bytes - paging::page_size,
            device: ptr::addr_of_mut!(context.device),
            clock: context.clock,
            clock_present: context.clock.is_some(),
            seen: observation::default(),
        }
    }

    pub(super) fn close(&mut self) {
        self.handle = None;
        self.grants = 0;
        self.device = ptr::null_mut();
        self.clock = None;
    }

    pub(super) const fn observation(&self) -> observation {
        self.seen
    }

    fn completed(&self) -> bool {
        let seen = self.seen;
        seen.rejected == 0
            && seen.sector_read_mask == sector_read_mask
            && seen.sector_reads == 5
            && if self.clock_present {
                seen.sector_attempts == 9
                    && seen.sector_trace == commit_trace
                    && seen.sector_writes == 2
                    && seen.sector_flushes == 2
                    && seen.clock_attempts == 1
                    && seen.clock_reads == 1
                    && seen.clock_ms.is_some()
            } else {
                seen.sector_attempts == 5
                    && seen.sector_trace == read_trace
                    && seen.sector_writes == 0
                    && seen.sector_flushes == 0
                    && seen.clock_attempts == 0
                    && seen.clock_reads == 0
                    && seen.clock_ms.is_none()
            }
    }
}

pub(super) fn validate_console_phase(state: &program) {
    if state.scenario != 1 || !state.completion.completed() || state.console_attempts != 0 {
        fail("setup_completion_console_phase");
    }
}

pub(super) fn gate(state: &mut program, frame: scheduler_frame) -> (u64, u64, u64) {
    let reading_clock = frame.accumulator == clock_read;
    if reading_clock {
        state.completion.seen.clock_attempts += 1;
    } else {
        state.completion.seen.sector_attempts += 1;
    }

    match request(state, frame) {
        Ok((sequence, length)) => (program_status::ok, sequence, length),
        Err(status) => {
            state.completion.seen.rejected += 1;
            (status, 0, 0)
        }
    }
}

fn request(state: &mut program, frame: scheduler_frame) -> Result<(u64, u64), u64> {
    let scope = &mut state.completion;
    let seen = &mut scope.seen;
    let operation = frame.accumulator;
    let required = match operation {
        sector_read => service::setup_state_read,
        sector_write | sector_flush => service::setup_state_write,
        clock_read => service::setup_clock_read,
        _ => return Err(program_status::invalid),
    };
    if scope.device.is_null() {
        return Err(program_status::closed);
    }
    if scope.owner != state.identity
        || scope.handle != Some(frame.destination_index)
        || scope.grants & required == 0
    {
        return Err(program_status::denied);
    }
    if frame.register_8 != 0 {
        return Err(program_status::invalid);
    }
    if operation == clock_read {
        if frame.counter != 1
            || frame.source_index != 0
            || frame.data != 0
            || seen.clock_attempts != 1
            || seen.sector_trace != read_trace
        {
            return Err(program_status::invalid);
        }
        let sample = scope.clock.take().ok_or(program_status::unavailable)?;
        seen.clock_reads += 1;
        seen.clock_ms = Some(sample);
        return Ok((1, sample as u64));
    }
    let flush = operation == sector_flush;
    if seen.sector_attempts > 15
        || (flush && (frame.source_index != 0 || frame.data != 0 || frame.counter != 0))
        || (!flush && (frame.data != sector_bytes as u64 || frame.counter >= extent_sectors))
    {
        return Err(program_status::invalid);
    }
    if operation == sector_write && frame.counter == 0 {
        return Err(program_status::denied);
    }
    if required == service::setup_state_write && seen.clock_reads != 1 {
        return Err(program_status::denied);
    }
    if !flush && frame.source_index != scope.page {
        return Err(program_status::bad_address);
    }

    let mut scratch = [0; sector_bytes];
    let address = frame.source_index;
    let relative = frame.counter;
    let copying = &mut state.execution;
    if operation == sector_read {
        copying
            .preflight_to_user(
                &state.tasks,
                &state.circles,
                &state.scheduler,
                state.identity,
                address,
                sector_bytes,
            )
            .map_err(|_| program_status::bad_address)?;
    } else if operation == sector_write {
        copying
            .copy_from_user(
                &state.tasks,
                &state.circles,
                &state.scheduler,
                state.identity,
                address,
                &mut scratch,
            )
            .map_err(|_| program_status::bad_address)?;
    }
    // SAFETY: This scope borrows the controller's unique device only after
    // authenticating the exact live task/root/grant. The controller stays
    // suspended, IF clear and NMI masked, throughout this call.
    let device = unsafe { &mut *scope.device };
    let io = match operation {
        sector_read => device.read_sector(relative, &mut scratch),
        sector_write => device.write_sector(relative, &scratch),
        sector_flush => device.flush(),
        _ => unreachable!(),
    };
    if io.is_ok() && operation == sector_read {
        copying
            .copy_to_user(
                &state.tasks,
                &state.circles,
                &state.scheduler,
                state.identity,
                address,
                &scratch,
            )
            .unwrap_or_else(|_| fail("setup_completion_copy_after_preflight"));
    }
    for byte in &mut scratch {
        // SAFETY: Every byte belongs to this private complete sector scratch.
        unsafe { ptr::write_volatile(byte, 0) };
    }
    io.map_err(|_| program_status::unavailable)?;
    let digit = match operation {
        sector_read => {
            seen.sector_reads += 1;
            seen.sector_read_mask |= 1 << relative;
            1 + relative
        }
        sector_write => {
            seen.sector_writes += 1;
            6 + relative
        }
        sector_flush => {
            seen.sector_flushes += 1;
            11
        }
        _ => unreachable!(),
    };
    seen.sector_trace = (seen.sector_trace << 4) | digit;
    Ok((relative, if flush { 0 } else { sector_bytes as u64 }))
}

pub(super) fn validate_report(state: &program) -> ([u8; report_bytes], u64) {
    let mut bytes = [0; report_bytes];
    for (word, chunk) in bytes.chunks_exact_mut(8).enumerate() {
        chunk.copy_from_slice(
            &state
                .execution
                .read_arena(0, word as u64 * 8)
                .unwrap_or_else(|| fail("setup_completion_report_readback"))
                .to_le_bytes(),
        );
    }
    let value = report::decode_setup_completion(&bytes)
        .unwrap_or_else(|_| fail("setup_completion_report_encoding"));
    let selected = scenario(state.scenario);
    let completion = &state.completion;
    let seen = completion.seen;
    let (ceiling, writes) = if state.scenario == 1 {
        if !completion.completed()
            || value.status() != status::returned
            || value.reason() != reason::none
            || value.result() != Some(0)
            || value.required_services() != full_ceiling
            || !matches!(value.console_bytes(), 123 | 171)
        {
            fail("setup_completion_admitted_report");
        }
        (full_ceiling, 1)
    } else {
        if seen != observation::default()
            || value.status() != status::admission_refused
            || value.reason() != reason::ceiling
        {
            fail("setup_completion_denied_report");
        }
        (denied_ceiling, 0)
    };
    // The execution receipt cannot authorize or invent a transport effect.
    if state.granted[2] != selected.granted_services
        || value.ceiling() != ceiling
        || value.fuel() != fuel
        || value.image_length() != edition_length
        || value.read_calls() != edition_reads
        || value.read_bytes() != edition_length
        || state.calls != edition_reads + writes + seen.sector_attempts + seen.clock_attempts + 2
        || state.exits != 1
        || state.invalid != 0
        || value.console_calls() != writes
        || state.console_attempts != writes
        || state.console_rejected != 0
        || state.console.written() != writes
        || state.console.bytes_written() != value.console_bytes()
        || !state.console.is_closed()
        || state.console_scratch.iter().any(|byte| *byte != 0)
        || state.edition_attempts != edition_reads
        || state.edition_rejected != 0
        || state.edition.reads() != edition_reads
        || state.edition.bytes_read() != edition_length
        || state.edition_source_reads != edition_reads
        || !state.edition.is_closed()
        || state.edition_scratch.iter().any(|byte| *byte != 0)
        || state.allocator_service_borrows != 2
        || state.allocator_nested_denials != 1
        || completion.handle.is_some()
        || completion.grants != 0
        || !completion.device.is_null()
        || completion.clock.is_some()
    {
        fail("setup_completion_transport_evidence");
    }
    let first_nonzero = (0..stack_bytes)
        .step_by(8)
        .find(|&offset| {
            state
                .execution
                .read_stack(0, offset)
                .unwrap_or_else(|| fail("setup_completion_stack_readback"))
                != 0
        })
        .unwrap_or_else(|| fail("setup_completion_stack_evidence"));
    (bytes, stack_bytes - first_nonzero)
}

pub(super) fn run(
    image: program_image,
    kernel_cr3: u64,
    bootstrap_stack: u64,
    initial: frame_accounting,
) -> ! {
    // SAFETY: The controller is alone on the BSP. The runner provisions one
    // disposable disk on this dedicated secondary-master channel.
    let mut device =
        unsafe { device::acquire(8) }.unwrap_or_else(|_| fail("setup_completion_device_owner"));
    let geometry = device
        .identify()
        .unwrap_or_else(|_| fail("setup_completion_device_geometry"));
    if geometry.logical_sector_bytes != sector_bytes as u64 || device.geometry() != Some(geometry) {
        fail("setup_completion_device_identity");
    }
    // SAFETY: No task has been activated and this boot owns the fw_cfg ports.
    let clock = unsafe { linux_loader_source::setup_completion_clock() }
        .unwrap_or_else(|error| fail(error.as_str()));
    let mut context = boot_context { device, clock };
    let mut records = [None; count];
    let mut vendor = "";
    for (index, slot) in records.iter_mut().enumerate() {
        let before = context.device.counters();
        let (observed_vendor, record) = run_program(
            image,
            index,
            kernel_cr3,
            bootstrap_stack,
            initial,
            &mut context,
        );
        let after = context.device.counters();
        let seen = record.completion;
        if (index == 0 && before != after)
            || after.sectors_read.checked_sub(before.sectors_read) != Some(seen.sector_reads)
            || after.sectors_written.checked_sub(before.sectors_written) != Some(seen.sector_writes)
            || after.flushes.checked_sub(before.flushes) != Some(seen.sector_flushes)
            || context.device.is_poisoned()
            || (index == 1 && seen.clock_ms != clock)
        {
            fail("setup_completion_device_evidence");
        }
        if index == 0 {
            vendor = observed_vendor;
        } else if vendor != observed_vendor {
            fail("setup_completion_cpu_evidence");
        }
        *slot = Some(record);
    }
    interrupts::disable_external_interrupts();
    if !interrupts::scheduler_interrupts_are_masked() {
        fail("setup_completion_final_interrupts");
    }
    let records = records.map(|record| record.unwrap_or_else(|| fail("setup_completion_record")));
    emit(vendor, initial, clock.is_some(), &records);
    super::super::super::qemu_exit_success();
    super::super::super::halt_forever()
}

fn emit(
    vendor: &str,
    initial: frame_accounting,
    clock_present: bool,
    records: &[program_record; count],
) {
    let mut serial = serial_port::com1();
    let table_frames = expected_table_frames();
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"{event_prefix}.ready","level":"info","vendor":"{vendor}","tasks":1,"scenarios":{count},"code_pages":{program_code_pages},"descriptor_bytes":{program_startup_size},"arena_bytes":{arena_bytes},"stack_bytes":{stack_bytes},"mappings":4,"data_frames":{expected_data_frames},"table_frames":{table_frames},"leases":{expected_leases},"free_frames":{},"edition_mapped":false,"clock_present":{clock_present}}}"#,
        initial.free,
    );
    for (index, record) in records.iter().enumerate() {
        emit_scenario(&mut serial, index, record);
    }
    let accepted = &records[1];
    let seen = accepted.completion;
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"{event_prefix}.passed","level":"info","program_tasks":{count},"descriptor_bytes":{program_startup_size},"arena_bytes":{arena_bytes},"zeroed_bytes":{},"editions_executed":1,"returned":1,"execution_refused":0,"admission_refused":1,"console_writes":{},"console_bytes":{},"sector_attempts":{},"sector_reads":{},"sector_writes":{},"sector_flushes":{},"clock_attempts":{},"clock_reads":{},"clock_present":{clock_present},"device_healthy":true,"source_released":true,"allocator_available":true,"resources_restored":true,"authority_revoked":true,"edition_frame_preserved":true,"source_language":"rust"}}"#,
        records[0].zeroed_bytes + accepted.zeroed_bytes,
        accepted.console_writes,
        accepted.console_bytes,
        seen.sector_attempts,
        seen.sector_reads,
        seen.sector_writes,
        seen.sector_flushes,
        seen.clock_attempts,
        seen.clock_reads,
    );
}

fn emit_scenario(serial: &mut serial_port, index: usize, record: &program_record) {
    if record.granted != record.stated || record.granted[2] != scenario(index).granted_services {
        fail("setup_completion_grants_evidence");
    }
    let value = report::decode_setup_completion(&record.report)
        .unwrap_or_else(|_| fail("setup_completion_record_encoding"));
    let (status, reason) = if index == 0 {
        ("admission_refused", "manifest_ceiling")
    } else {
        ("returned", "none")
    };
    let seen = record.completion;
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"{event_prefix}.scenario","level":"info","scenario":{index},"arena_base":{},"zeroed_bytes":{},"stack_touched_bytes":{},"calls":{},"timer_ticks":{},"invalid":{},"exits":{},"bootstrap_services":{},"console_attempts":{},"console_writes":{},"console_rejected":{},"console_bytes":{},"edition_attempts":{},"edition_reads":{},"edition_rejected":{},"edition_read_bytes":{},"edition_source_reads":{},"allocator_service_borrows":{},"allocator_nested_denials":{},"sector_attempts":{},"sector_read_mask":{},"sector_reads":{},"sector_writes":{},"sector_flushes":{},"sector_trace":{},"clock_attempts":{},"clock_reads":{},"status":"{status}","reason":"{reason}","instructions":{},"line":{},"resources_restored":true,"authority_revoked":true,"source_released":true,"clock_ms":"#,
        scenario(index).base,
        record.zeroed_bytes,
        record.stack_touched_bytes,
        record.calls,
        record.timer_ticks,
        record.invalid,
        record.exits,
        record.granted[2],
        record.console_attempts,
        record.console_writes,
        record.console_rejected,
        record.console_bytes,
        record.edition_attempts,
        record.edition_reads,
        record.edition_rejected,
        record.edition_read_bytes,
        record.edition_source_reads,
        record.allocator_service_borrows,
        record.allocator_nested_denials,
        seen.sector_attempts,
        seen.sector_read_mask,
        seen.sector_reads,
        seen.sector_writes,
        seen.sector_flushes,
        seen.sector_trace,
        seen.clock_attempts,
        seen.clock_reads,
        value.instructions(),
        value.line(),
    );
    match seen.clock_ms {
        Some(milliseconds) => {
            let _ = write!(serial, "{milliseconds}");
        }
        None => {
            let _ = write!(serial, "null");
        }
    }
    let _ = write!(serial, r#","result":"#);
    match value.result() {
        Some(result) => {
            let _ = write!(serial, "{result}");
        }
        None => {
            let _ = write!(serial, "null");
        }
    }
    let _ = write!(serial, r#","report_hex":""#);
    for byte in record.report {
        let _ = write!(serial, "{byte:02x}");
    }
    let _ = writeln!(serial, r#""}}"#);
}
