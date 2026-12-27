//! The prlimit64 query publishes the actual fixed stack span as both limits.
//! It neither changes a resource limit nor consumes the file-read service.

use super::*;
use zero::words;

pub(super) const event: &str = "kernel.linux_loader_entry_test.stack_limit";
pub(super) const sequence: u64 = interpreter_relro::next_sequence;
pub(super) const next_sequence: u64 = sequence + 1;
pub(super) fn output_address(profile: program_profile) -> u64 {
    match profile {
        program_profile::true_program | program_profile::cat => 0x7fff_0000_faa0,
        program_profile::echo => 0x7fff_0000_fa90,
    }
}

pub(super) fn verify(
    record: &structured_record,
    interpreter: &structured_record,
    flow: &flow,
    plan: &[u64; plan_word_count],
    scenario: u64,
) -> Result<(), String> {
    let address = output_address(flow.profile);
    let request = staged_output::journal {
        name: event,
        seq: sequence,
        address,
        target: staged_output::target::stack { rsp_offset: 8 },
        length: 16,
        additional: &[],
    }
    .verify(record, flow, plan, scenario)?;
    check(
        request.number() == 302 && request.arguments()[..4] == [0, 3, 0, address],
        "stack-limit staging packet differs from the captured prlimit64 query",
    )?;
    let expected = [staged_output::stack_bytes; 2];
    check(
        words::<2>(record, event, "stage_bytes_hex")? == expected
            && words::<2>(record, event, "after_hex")? == expected,
        "staged or published prlimit64 limits differ from the admitted stack size",
    )?;
    let prior = words::<4>(interpreter, interpreter_relro::event, "correlation_hex")?;
    check(
        required_number(interpreter, interpreter_relro::event, "sequence")? == sequence - 1
            && words::<4>(record, event, "previous_correlation_hex")? == prior
            && words::<4>(
                interpreter,
                interpreter_relro::event,
                "next_correlation_hex",
            )? == words::<4>(record, event, "correlation_hex")?,
        "stack-limit reply is detached from the observed interpreter successor",
    )
}
