//! Descriptor 1 denotes the captured output pipe. Check its x86-64 stat
//! layout independently of the veil encoder and the closed library service.

use super::*;
use zero::words;

pub(super) const event: &str = "kernel.linux_loader_entry_test.stdout_stat";
pub(super) const sequence: u64 = libc_startup::heap + 1;

pub(super) fn verify(
    record: &structured_record,
    heap: &structured_record,
    flow: &flow,
    plan: &[u64; plan_word_count],
    scenario: u64,
) -> Result<(), String> {
    let (address, rsp_offset) = match flow.profile {
        program_profile::echo => (0x7fff_0000_faf0, 8),
        program_profile::cat => (cat::status_address, cat::status_offset),
        program_profile::true_program => return Err("true has no stdout status".into()),
    };
    let request = staged_output::journal {
        name: event,
        seq: sequence,
        address,
        target: staged_output::target::stack { rsp_offset },
        length: 144,
        additional: &[],
    }
    .verify(record, flow, plan, scenario)?;
    check(
        request.number() == 5 && request.arguments()[..2] == [1, address],
        "stdout status is detached from the captured fstat request",
    )?;
    check(
        words::<4>(heap, heap::event, "next_correlation_hex")?
            == words::<4>(record, event, "correlation_hex")?
            && words::<4>(record, event, "next_correlation_hex")?
                == [flow.generation, 0, sequence * 2 + 1, sequence * 2 + 2],
        "stdout fstat lost the heap successor or the following invocation",
    )?;
    // Include all timestamps, reserved fields and padding. st_mode and
    // the launch uid share one little-endian 64-bit word.
    let mut expected = [0u64; 18];
    expected[1] = 1; // inode
    expected[2] = 1; // link count
    expected[3] = (1000 << 32) | 0o10_600; // uid, FIFO, owner read/write
    expected[4] = 1000; // gid followed by zero padding
    expected[7] = 4096; // preferred block size
    check(
        words::<18>(record, event, "stage_bytes_hex")? == expected
            && words::<18>(record, event, "after_hex")? == expected,
        "stdout fstat stage or publication differs from the complete pipe metadata",
    )
}
