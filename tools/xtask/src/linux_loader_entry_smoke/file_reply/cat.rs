//! Cat inspects both standard descriptors with the same stack buffer.
//! Bind each complete frame, including the unused syscall arguments.

use super::*;
use zero::words;

pub(super) const status_address: u64 = 0x7fff_0000_fb30;
pub(super) const status_offset: u64 = 0xa8;
pub(super) const input_event: &str = "kernel.linux_loader_entry_test.stdin_stat";
const stdin_stat: u64 = stdout_stat::sequence + 1;
const advice: u64 = stdin_stat + 1;
const read: u64 = advice + 1;
pub(super) const write: u64 = read + 1;
pub(super) const exit_scenario: u64 = 36;
const close_stdin: u64 = eof + 1;
const close_stdout: u64 = close_stdin + 1;
const close_stderr: u64 = close_stdout + 1;
pub(super) const last_call: u64 = close_stderr + 1;
pub(super) const buffer: u64 = libc_startup::heap_base + memory_frame_size;
const capacity: u64 = 128 * 1024;
const eof: u64 = write + 1;
pub(super) const read_event: &str = "kernel.linux_loader_entry_test.stdin_read";

pub(super) fn input(scenario: u64) -> &'static [u8] {
    if scenario == last_scenario {
        b"Cat\n"
    } else {
        b"alpha\0\xffomega\n"
    }
}

pub(super) fn verify_invocation(
    boundary: &structured_record,
    frame: &[u64; 22],
    sequence: u64,
    returned: bool,
    scenario: u64,
) -> Result<(), String> {
    let saved = [
        frame[1], frame[4], frame[11], frame[12], frame[13], frame[14],
    ];
    if sequence == last_call {
        // process_exit verifies the final packet, volatile registers and retirement.
        return check(
            !returned && saved == [0x1_0020_5fa8, 0x7fff_0000_fd70, 2, 0, 0, 0x1_0020_5fc0],
            "cat exit changed the preserved registers or resumed the caller",
        );
    }
    let length = input(scenario).len() as u64;
    let stat_frame = [0, 0x7fff_0000_fd80, 1, 0x4000_71a5, capacity, 0];
    let (number, args, instruction, rsp, preserved) = match sequence {
        stdout_stat::sequence => (
            5,
            [1, status_address, 0x1_0020_4240, 0x4000_71a5, 0, 0],
            0x1_0011_7659,
            0x7fff_0000_fa88,
            [
                0x7fff_0000_ffd6,
                0x7fff_0000_fd80,
                0x4000_7cb4,
                0x4000_71a5,
                0x4000_9aa0,
                0,
            ],
        ),
        stdin_stat => (
            5,
            [0, status_address, 0xfff, 0x4000_71a5, 0, 0],
            0x1_0011_7659,
            0x7fff_0000_fa88,
            stat_frame,
        ),
        advice => (
            221,
            [0, 0, 0, 2, 0, 0],
            0x1_0011_b7fc,
            0x7fff_0000_fa88,
            stat_frame,
        ),
        read | eof => (
            0,
            [0, buffer, capacity, 1, 0x1_0020_4b20, 0],
            0x1_0011_bd2f,
            0x7fff_0000_fa58,
            [capacity, 0x7fff_0000_fa80, capacity, buffer, 0, 0],
        ),
        write => (
            1,
            [1, buffer, length, 1, 0x1_0020_4b20, 0],
            0x1_0011_c842,
            0x7fff_0000_fa48,
            [capacity, 0x7fff_0000_fa80, length, buffer, length, 0],
        ),
        close_stdin => (
            3,
            [0, 0xffd20, 0xffff_ffff_ffff_f000, 1, 0x1_8000_0010, 0],
            0x1_0011_69c2,
            0x7fff_0000_fa88,
            [capacity, 0x7fff_0000_fd80, 0, buffer, capacity, 0],
        ),
        close_stdout | close_stderr => {
            let (fd, stream) = if sequence == close_stdout {
                (1, 0x1_0020_55c0)
            } else {
                (2, 0x1_0020_54e0)
            };
            (
                3,
                [fd, 1, 0x1_0020_2ee0, 1, 0, 0],
                0x1_0011_c8d9,
                0x7fff_0000_fc68,
                [stream, 0x7fff_0000_fc90, 0, 0x1_0020_3030, 0, 0x1_0020_5fc0],
            )
        }
        _ => return Err("cat reached an unobserved invocation".into()),
    };
    let request = boundary_invocation(boundary)?;
    check(
        request.sequence() == sequence && request.number() == number && request.arguments() == args,
        "cat differs from the observed libc invocation",
    )?;
    if returned {
        let result = if matches!(sequence, read | write) {
            length
        } else {
            0
        };
        require_number(boundary, events[9], "result_bits", result)?;
        if matches!(sequence, close_stdin..=close_stderr) {
            check(
                anomalous_veil_protocol::loader_cat_policy::close_stream(request, sequence - 1),
                "cat closed an unacknowledged stream",
            )?;
        }
    }
    require_number(boundary, events[9], "syscall_instruction", instruction)?;
    require_number(boundary, events[9], "stack_pointer", rsp)?;
    let flags = match sequence {
        write | close_stdin => 0x202,
        close_stdout | close_stderr => 0x297,
        _ => 0x246,
    };
    require_number(boundary, events[9], "r11", flags)?;
    check(
        saved == preserved,
        "cat preserved registers differ from the caller",
    )
}

pub(super) fn verify_stdin(
    record: &structured_record,
    stdout: &structured_record,
    flow: &flow,
    plan: &[u64; plan_word_count],
    scenario: u64,
) -> Result<(), String> {
    let request = staged_output::journal {
        name: input_event,
        seq: stdin_stat,
        address: status_address,
        target: staged_output::target::stack {
            rsp_offset: status_offset,
        },
        length: 144,
        additional: &[],
    }
    .verify(record, flow, plan, scenario)?;
    check(
        request.number() == 5 && request.arguments()[..2] == [0, status_address],
        "stdin status is detached from the observed fstat",
    )?;
    check(
        words::<4>(stdout, stdout_stat::event, "next_correlation_hex")?
            == words::<4>(record, input_event, "correlation_hex")?
            && words::<4>(record, input_event, "next_correlation_hex")?
                == [flow.generation, 0, advice * 2 - 1, advice * 2],
        "stdin status is detached from stdout or the sequential advice",
    )?;
    // Both statuses use the same address. Require the entire committed
    // pipe image to survive until the second fstat overwrites it.
    check(
        words::<18>(record, input_event, "before_hex")?
            == words::<18>(stdout, stdout_stat::event, "after_hex")?,
        "stdin status did not replace the previous stdout status",
    )?;
    let mut expected = [0u64; 18];
    expected[1] = 2; // distinct inode
    expected[2] = 1;
    expected[3] = (1000 << 32) | 0o100_400; // uid and regular read-only file
    expected[4] = 1000;
    expected[6] = input(scenario).len() as u64;
    expected[7] = 4096;
    expected[8] = 1;
    check(
        words::<18>(record, input_event, "stage_bytes_hex")? == expected
            && words::<18>(record, input_event, "after_hex")? == expected,
        "stdin status differs from the immutable input file",
    )
}

pub(super) fn verify_read(
    record: &structured_record,
    heap: &structured_record,
    flow: &flow,
    plan: &[u64; plan_word_count],
    scenario: u64,
) -> Result<(), String> {
    let bytes = input(scenario);
    let request = staged_output::journal {
        name: read_event,
        seq: read,
        address: buffer,
        target: staged_output::target::heap { capacity },
        length: bytes.len(),
        additional: &[],
    }
    .verify(record, flow, plan, scenario)?;
    check(
        request.number() == 0 && request.arguments()[..3] == [0, buffer, capacity],
        "stdin read is detached from the caller's full heap request",
    )?;
    let generation = flow.generation;
    check(
        words::<4>(record, read_event, "next_correlation_hex")?
            == [generation, 0, write * 2 - 1, write * 2],
        "stdin read lost the following write",
    )?;
    // The aligned destination starts at the second heap page. Its first
    // four bytes also appear independently in the terminal seam readback.
    let seam = decode_hex(heap, heap::event, "seam_hex", 8)?;
    check(
        decode_hex(record, read_event, "before_hex", bytes.len())?
            .iter()
            .all(|b| *b == 0)
            && decode_hex(record, read_event, "stage_bytes_hex", bytes.len())? == bytes
            && decode_hex(record, read_event, "after_hex", bytes.len())? == bytes
            && seam[4..] == bytes[..4],
        "stdin heap stage, committed content or terminal seam differs from the input",
    )
}
