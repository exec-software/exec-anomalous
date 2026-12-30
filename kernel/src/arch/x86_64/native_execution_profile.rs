//! Profile-specific evidence for a native userspace interpreter.

#[cfg(not(feature = "native_setup_test"))]
use super::super::super::arena_profile::manifest_loader_arena_bases as arena_bases;
#[cfg(feature = "native_setup_test")]
use super::super::super::arena_profile::setup_arena_bases as arena_bases;
use super::*;
use anomalous_native_runtime::execution_report::{
    reason, report, report_bytes, report_error, status,
};

#[cfg(not(feature = "native_setup_test"))]
pub(super) use super::super::super::arena_profile::execution_code_pages as program_code_pages;
#[cfg(all(
    feature = "native_setup_test",
    not(feature = "native_setup_state_test")
))]
pub(super) use super::super::super::arena_profile::setup_code_pages as program_code_pages;
#[cfg(feature = "native_setup_state_test")]
pub(super) use super::super::super::arena_profile::setup_state_code_pages as program_code_pages;
#[cfg(not(feature = "native_setup_test"))]
pub(super) const arena_bytes: u64 = 131_072;
#[cfg(feature = "native_setup_test")]
pub(super) const arena_bytes: u64 = 1_310_720;
#[cfg(not(feature = "native_setup_test"))]
pub(super) const stack_bytes: u64 = 32_768;
#[cfg(feature = "native_setup_test")]
pub(super) const stack_bytes: u64 = 1_048_576;
// Two private data pages and four kernel transition stack pages.
pub(super) const expected_data_frames: usize =
    (program_code_pages + (arena_bytes + stack_bytes) / paging::page_size + 6) as usize;
#[cfg(not(any(feature = "native_setup_state_test", feature = "native_mixed_test")))]
const scenarios_count: usize = 4;
#[cfg(all(
    feature = "native_mixed_test",
    not(feature = "native_setup_state_test")
))]
const scenarios_count: usize = 2;
#[cfg(feature = "native_setup_state_test")]
const scenarios_count: usize = 6;
#[cfg(not(feature = "native_setup_test"))]
const console_bytes: u64 = 26;
#[cfg(all(
    feature = "native_setup_test",
    not(any(feature = "native_setup_state_test", feature = "native_mixed_test"))
))]
const console_bytes: u64 = 113;
#[cfg(all(
    feature = "native_mixed_test",
    not(feature = "native_setup_state_test")
))]
const console_bytes: u64 = 0;

// The existing compiler-produced console and arithmetic packages have
// provisioning identities independent of their semantic manifests.
#[cfg(not(feature = "native_setup_test"))]
const sources: [(&[u8], u64, u64); scenarios_count] = [
    (b"opt/anomalous-execution-0", 596, 0x771a45936b84d907),
    (b"opt/anomalous-execution-1", 596, 0x771a45936b84d907),
    (b"opt/anomalous-execution-2", 596, 0x771a45936b84d907),
    (b"opt/anomalous-execution-3", 856, 0x991225a06ba96b59),
];

// Exact textual Matrix witness packages, bound independently at provisioning.
#[cfg(all(
    feature = "native_setup_test",
    not(any(feature = "native_setup_state_test", feature = "native_mixed_test"))
))]
const sources: [(&[u8], u64, u64); scenarios_count] = [
    (b"opt/anomalous-setup-0", 40_554, 0xc6b165f4e6137e82),
    (b"opt/anomalous-setup-1", 40_016, 0xb7b4478aa69318d9),
    (b"opt/anomalous-setup-2", 40_104, 0xb2636295a5f14184),
    (b"opt/anomalous-setup-3", 40_554, 0xc6b165f4e6137e82),
];

// The two tasks get the same exact profile-2 package at separate arena bases.
// The controller changes only their instruction budget.
#[cfg(all(
    feature = "native_mixed_test",
    not(feature = "native_setup_state_test")
))]
const sources: [(&[u8], u64, u64); scenarios_count] = [
    (b"opt/anomalous-mixed-0", 884, 0xd82917946e905823),
    (b"opt/anomalous-mixed-1", 884, 0xd82917946e905823),
];

#[cfg(feature = "native_setup_state_test")]
const sources: [(&[u8], u64, u64); scenarios_count] = [
    (b"opt/anomalous-setup-state-0", 42_471, 0xfe65c66cdac715b0),
    (b"opt/anomalous-setup-state-1", 42_471, 0xfe65c66cdac715b0),
    (b"opt/anomalous-setup-state-2", 42_471, 0xfe65c66cdac715b0),
    (b"opt/anomalous-setup-state-3", 42_471, 0xfe65c66cdac715b0),
    (b"opt/anomalous-setup-state-4", 42_471, 0xfe65c66cdac715b0),
    (b"opt/anomalous-setup-state-5", 42_471, 0xfe65c66cdac715b0),
];

#[cfg(feature = "native_setup_state_test")]
pub(super) fn snapshot_source(index: usize) -> Option<(&'static [u8], u64, u64)> {
    match index {
        1 => Some((
            b"opt/anomalous-setup-state-snapshot-1",
            150,
            0xf254b0db78767939,
        )),
        2 => Some((
            b"opt/anomalous-setup-state-snapshot-2",
            1,
            0xaf63f64c860218ba,
        )),
        _ => None,
    }
}

pub(super) fn scenario(index: usize) -> scenario_profile {
    let &(source_name, edition_length, source_fnv) = sources
        .get(index)
        .unwrap_or_else(|| fail("execution_scenario"));
    #[cfg(not(feature = "native_setup_test"))]
    let (console, arguments): (_, &[u8]) =
        (index < 2, if index == 1 { b"fuel=2" } else { b"fuel=64" });
    #[cfg(all(
        feature = "native_setup_test",
        not(any(feature = "native_setup_state_test", feature = "native_mixed_test"))
    ))]
    let (console, arguments): (_, &[u8]) = (index < 3, b"fuel=2048");
    #[cfg(all(
        feature = "native_mixed_test",
        not(feature = "native_setup_state_test")
    ))]
    let (console, arguments): (_, &[u8]) = (false, if index == 0 { b"fuel=64" } else { b"fuel=2" });
    #[cfg(feature = "native_setup_state_test")]
    let (console, arguments): (_, &[u8]) = (index != 5, b"fuel=2048");
    let granted_services = service::file_read | if console { service::console_write } else { 0 };
    #[cfg(feature = "native_setup_state_test")]
    let state_handle = (index != 4).then_some(0x83);
    #[cfg(feature = "native_setup_state_test")]
    let granted_services = granted_services
        | if state_handle.is_some() {
            service::setup_state_read
        } else {
            0
        };
    scenario_profile {
        base: arena_bases[index % arena_bases.len()],
        console_handle: if console { 0x62 } else { 0 },
        granted_services,
        edition_handle: 0x41,
        edition_length,
        arguments,
        source_fnv,
        source_name,
        #[cfg(feature = "native_setup_state_test")]
        state_handle,
    }
}

fn decode(bytes: &[u8]) -> Result<report<'_>, report_error> {
    #[cfg(any(
        not(feature = "native_setup_test"),
        all(
            feature = "native_mixed_test",
            not(feature = "native_setup_state_test")
        )
    ))]
    let decoded = report::decode(bytes);
    #[cfg(all(
        feature = "native_setup_test",
        not(any(feature = "native_setup_state_test", feature = "native_mixed_test"))
    ))]
    let decoded = report::decode_setup(bytes);
    #[cfg(feature = "native_setup_state_test")]
    let decoded = report::decode_setup_state(bytes);
    decoded
}

pub(super) fn validate_report(state: &program) -> ([u8; report_bytes], u64) {
    let mut bytes = [0; report_bytes];
    for (word, chunk) in bytes.chunks_exact_mut(8).enumerate() {
        chunk.copy_from_slice(
            &state
                .execution
                .read_arena(0, word as u64 * 8)
                .unwrap_or_else(|| fail("execution_report_readback"))
                .to_le_bytes(),
        );
    }
    let value = decode(&bytes).unwrap_or_else(|_| fail("execution_report_encoding"));
    let selected = scenario(state.scenario);
    let ceiling = u64::from(selected.granted_services & service::console_write != 0);
    #[cfg(feature = "native_setup_state_test")]
    let ceiling = ceiling | (u64::from(selected.state_handle.is_some()) << 7);
    let length = selected.edition_length;
    let reads = length.div_ceil(paging::page_size);
    #[cfg(not(feature = "native_setup_test"))]
    let (fuel, writes) = (if state.scenario == 1 { 2 } else { 64 }, ceiling);
    #[cfg(all(
        feature = "native_setup_test",
        not(any(feature = "native_setup_state_test", feature = "native_mixed_test"))
    ))]
    let (fuel, writes) = (
        anomalous_native_runtime::execution_report::setup_fuel,
        u64::from(state.scenario == 0),
    );
    #[cfg(all(
        feature = "native_mixed_test",
        not(feature = "native_setup_state_test")
    ))]
    let (fuel, writes) = (if state.scenario == 0 { 64 } else { 2 }, 0);
    #[cfg(not(feature = "native_setup_state_test"))]
    let (output_bytes, state_attempts) = (writes * console_bytes, 0);
    #[cfg(feature = "native_setup_state_test")]
    let (fuel, writes, output_bytes, state_attempts) = {
        use program_setup_state::outcome;
        let (expected, source_reads, output_bytes) = match state.scenario {
            0 => (outcome::absent, 0, 113),
            1 => (outcome::present(150), 1, 171),
            2 => (outcome::present(1), 1, 0),
            3 => (outcome::present(0), 0, 0),
            _ => (outcome::unread, 0, 0),
        };
        let attempts = u64::from(expected != outcome::unread);
        if state.setup_attempts != attempts
            || state.setup_state.outcome() != expected
            || state.setup_source_reads != source_reads
            || !state.setup_state.is_closed()
        {
            fail("setup_state_transport_evidence");
        }
        (
            anomalous_native_runtime::execution_report::setup_fuel,
            u64::from(output_bytes != 0),
            output_bytes,
            attempts,
        )
    };
    // Kernel checks launch and gate facts against its retained task.
    // The host verifies the reported language result and exact bytes.
    if state.granted[2] != selected.granted_services
        || value.ceiling() != ceiling
        || value.fuel() != fuel
        || value.image_length() != length
        || value.read_calls() != reads
        || value.read_bytes() != length
        || state.calls != reads + writes + state_attempts + 2
        || state.exits != 1
        || state.invalid != 0
        || value.console_calls() != writes
        || value.console_bytes() != output_bytes
        || state.console_attempts != writes
        || state.console_rejected != 0
        || state.console.written() != writes
        || state.console.bytes_written() != output_bytes
        || !state.console.is_closed()
        || state.console_scratch.iter().any(|byte| *byte != 0)
        || state.edition_attempts != reads
        || state.edition_rejected != 0
        || state.edition.reads() != reads
        || state.edition.bytes_read() != length
        || state.edition_source_reads != reads
        || !state.edition.is_closed()
        || state.edition_scratch.iter().any(|byte| *byte != 0)
        || state.allocator_service_borrows != 2
        || state.allocator_nested_denials != 1
    {
        fail("execution_transport_evidence");
    }
    // The initial stack was checked zero. The earliest changed word gives a
    // lower bound on the space used, with the mapping still retained.
    let first_nonzero = (0..stack_bytes)
        .step_by(8)
        .find(|&offset| {
            state
                .execution
                .read_stack(0, offset)
                .unwrap_or_else(|| fail("execution_stack_readback"))
                != 0
        })
        .unwrap_or_else(|| fail("execution_stack_evidence"));
    (bytes, stack_bytes - first_nonzero)
}

fn emit(vendor: &str, initial: frame_accounting, records: &[program_record; scenarios_count]) {
    let mut serial = serial_port::com1();
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"{}.ready","level":"info","vendor":"{}","tasks":1,"scenarios":{},"code_pages":{},"descriptor_bytes":{},"arena_bytes":{},"stack_bytes":{},"mappings":4,"data_frames":{},"table_frames":{},"leases":{},"free_frames":{},"edition_mapped":false}}"#,
        event_prefix,
        vendor,
        scenarios_count,
        program_code_pages,
        program_startup_size,
        arena_bytes,
        stack_bytes,
        expected_data_frames,
        expected_table_frames(),
        expected_leases,
        initial.free
    );
    let mut zeroed = 0;
    let mut writes = 0;
    let mut output_bytes = 0;
    let mut returned = 0;
    let mut execution_refused = 0;
    let mut admission_refused = 0;
    #[cfg(feature = "native_setup_state_test")]
    let mut state_totals = (0, 0, 0, 0);
    for (index, record) in records.iter().enumerate() {
        zeroed += record.zeroed_bytes;
        writes += record.console_writes;
        output_bytes += record.console_bytes;
        if record.granted != record.stated || record.granted[2] != scenario(index).granted_services
        {
            fail("execution_bootstrap_record");
        }
        let value = decode(&record.report).unwrap_or_else(|_| fail("execution_record"));
        let status = match value.status() {
            status::returned => {
                returned += 1;
                "returned"
            }
            status::execution_refused => {
                execution_refused += 1;
                "execution_refused"
            }
            status::admission_refused => {
                admission_refused += 1;
                "admission_refused"
            }
            _ => fail("execution_status"),
        };
        let reason = match value.reason() {
            0 => "none",
            reason::instruction_limit => "instruction_limit",
            anomalous_native_runtime::manifest_report::reason::ceiling => "manifest_ceiling",
            _ => fail("execution_reason"),
        };
        let _ = write!(
            serial,
            r#"{{"schema":1,"event":"{}.scenario","level":"info","scenario":{},"arena_base":{},"zeroed_bytes":{},"stack_touched_bytes":{},"calls":{},"timer_ticks":{},"invalid":{},"exits":{},"bootstrap_services":{},"console_attempts":{},"console_writes":{},"console_rejected":{},"console_bytes":{},"edition_attempts":{},"edition_reads":{},"edition_rejected":{},"edition_read_bytes":{},"edition_source_reads":{},"allocator_service_borrows":{},"allocator_nested_denials":{},"status":"{}","reason":"{}","instructions":{},"line":{},"resources_restored":true,"authority_revoked":true,"source_released":true,"result":"#,
            event_prefix,
            index,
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
            status,
            reason,
            value.instructions(),
            value.line(),
        );
        match value.result() {
            Some(result) => {
                let _ = write!(serial, "{result}");
            }
            None => {
                let _ = write!(serial, "null");
            }
        }
        #[cfg(feature = "native_setup_state_test")]
        {
            let (reads, bytes, absent) = state_counts(record.setup_outcome);
            state_totals.0 += record.setup_attempts;
            state_totals.1 += reads;
            state_totals.2 += bytes;
            state_totals.3 += absent;
            let _ = write!(
                serial,
                r#","state_attempts":{},"state_reads":{reads},"state_bytes":{bytes},"state_absent":{absent},"state_source_released":true"#,
                record.setup_attempts
            );
        }
        let _ = write!(serial, r#","report_hex":""#);
        for byte in record.report {
            let _ = write!(serial, "{byte:02x}");
        }
        let _ = writeln!(serial, "\"}}");
    }
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"{}.passed","level":"info","program_tasks":{},"descriptor_bytes":{},"arena_bytes":{},"zeroed_bytes":{},"editions_executed":{},"returned":{},"execution_refused":{},"admission_refused":{},"console_writes":{},"console_bytes":{},"source_released":true,"allocator_available":true,"resources_restored":true,"authority_revoked":true,"edition_frame_preserved":true,"source_language":"rust""#,
        event_prefix,
        scenarios_count,
        program_startup_size,
        arena_bytes,
        zeroed,
        returned + execution_refused,
        returned,
        execution_refused,
        admission_refused,
        writes,
        output_bytes
    );
    #[cfg(feature = "native_setup_state_test")]
    {
        let (attempts, reads, bytes, absent) = state_totals;
        let _ = write!(
            serial,
            r#","state_attempts":{attempts},"state_reads":{reads},"state_bytes":{bytes},"state_absent":{absent},"state_source_released":true"#
        );
    }
    let _ = writeln!(serial, "}}");
}

#[cfg(feature = "native_setup_state_test")]
fn state_counts(outcome: program_setup_state::outcome) -> (u64, u64, u64) {
    use program_setup_state::outcome;
    match outcome {
        outcome::unread => (0, 0, 0),
        outcome::absent => (0, 0, 1),
        outcome::present(length) => (1, length as u64, 0),
    }
}

struct retained_records(UnsafeCell<[core::mem::MaybeUninit<program_record>; scenarios_count]>);
// SAFETY: Only the bootstrap CPU writes these records during the terminal proof.
unsafe impl Sync for retained_records {}
static record_storage: retained_records = retained_records(UnsafeCell::new(
    [const { core::mem::MaybeUninit::uninit() }; scenarios_count],
));

pub(super) fn run(
    image: program_image,
    kernel_cr3: u64,
    bootstrap_stack: u64,
    initial: frame_accounting,
) -> ! {
    let mut vendor = "";
    let pointer = record_storage.0.get().cast::<program_record>();
    for index in 0..scenarios_count {
        let (current_vendor, record) =
            run_program(image, index, kernel_cr3, bootstrap_stack, initial);
        if index == 0 {
            vendor = current_vendor;
        } else if current_vendor != vendor {
            fail("execution_cpu_comparison");
        }
        // SAFETY: This slot is written once by the bootstrap CPU after retirement.
        unsafe { pointer.add(index).write(record) };
    }
    interrupts::disable_external_interrupts();
    if !interrupts::scheduler_interrupts_are_masked() {
        fail("execution_final_interrupts");
    }
    // SAFETY: All slots are initialized and no task or writer remains active.
    let records = unsafe { &*pointer.cast::<[program_record; scenarios_count]>() };
    emit(vendor, initial, records);
    super::super::super::qemu_exit_success();
    super::super::super::halt_forever()
}
