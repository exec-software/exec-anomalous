//! Echo obtains stdout metadata, writes one line and closes both streams
//! before the final exit_group(0).

use super::*;

const close_stdout: u64 = stdout_write::sequence + 1;
const close_stderr: u64 = close_stdout + 1;
pub(super) const last_call: u64 = close_stderr + 1;

pub(super) fn verify_invocation(
    boundary: &structured_record,
    frame: &[u64; 22],
    sequence: u64,
    returned: bool,
) -> Result<(), String> {
    if sequence == last_call {
        // process_exit verifies the request, volatile registers and retirement.
        return check(
            !returned
                && [
                    frame[1], frame[4], frame[11], frame[12], frame[13], frame[14],
                ] == [0x1_0020_5fa8, 0x7fff_0000_fd60, 2, 0, 0, 0x1_0020_5fc0],
            "echo exit changed the preserved registers or resumed the caller",
        );
    }
    let (number, args, instruction, rsp, rbx) = match sequence {
        stdout_stat::sequence => (
            5,
            [
                1,
                0x7fff_0000_faf0,
                0x1_0020_2ee0,
                0,
                0x8002,
                0x201_0000_0001,
            ],
            0x1_0011_7659,
            0x7fff_0000_fae8,
            0x1_0020_55c0,
        ),
        stdout_write::sequence => (
            1,
            [1, stdout_write::address, 10, 1, 0, 0],
            0x1_0011_c842,
            0x7fff_0000_fbc8,
            10,
        ),
        close_stdout | close_stderr => {
            let (fd, rsi, stream) = if sequence == close_stdout {
                (1, stdout_write::address, 0x1_0020_55c0)
            } else {
                (2, 1, 0x1_0020_54e0)
            };
            (
                3,
                [fd, rsi, 0x1_0020_2ee0, 1, 0, 0],
                0x1_0011_c8d9,
                0x7fff_0000_fc58,
                stream,
            )
        }
        _ => return Err("echo resumed past the observed exit".into()),
    };
    let request = boundary_invocation(boundary)?;
    check(
        request.sequence() == sequence && request.number() == number && request.arguments() == args,
        "echo differs from the observed libc invocation",
    )?;
    if returned && sequence == stdout_stat::sequence {
        require_number(boundary, events[9], "result_bits", 0)?;
    }
    // The shared hardware check verifies 0f05 in the retained libc RX file
    // and binds both RIP and RCX to the instruction immediately after it.
    require_number(boundary, events[9], "syscall_instruction", instruction)?;
    require_number(boundary, events[9], "stack_pointer", rsp)?;
    let flags = match sequence {
        stdout_stat::sequence | close_stdout | close_stderr => 0x297,
        stdout_write::sequence => 0x202,
        _ => unreachable!(),
    };
    require_number(boundary, events[9], "r11", flags)?;
    if matches!(sequence, close_stdout | close_stderr) {
        if returned {
            require_number(boundary, events[9], "result_bits", 0)?;
            check(
                anomalous_veil_protocol::loader_stdout_policy::close_stream(request, sequence - 1),
                "echo closed an unacknowledged stream",
            )?;
        }
        return check(
            [
                frame[1], frame[4], frame[11], frame[12], frame[13], frame[14],
            ] == [rbx, 0x7fff_0000_fc80, 0, 0x1_0020_3030, 0, 0x1_0020_5fc0],
            "echo preserved registers differ from the stream close caller",
        );
    }
    if sequence == stdout_write::sequence {
        if returned {
            require_number(boundary, events[9], "result_bits", 10)?;
        }
        return check(
            [
                frame[1], frame[4], frame[11], frame[12], frame[13], frame[14],
            ] == [
                rbx,
                0x7fff_0000_fbf0,
                10,
                stdout_write::address,
                0x1_0020_55c0,
                0x1_0020_2ee0,
            ],
            "echo preserved registers differ from the stdout write caller",
        );
    }
    check(
        [
            frame[1], frame[4], frame[11], frame[12], frame[13], frame[14],
        ] == [rbx, 0x7fff_0000_fbb0, 0x1_0020_3030, 9, 0x7fff_0000_ffd8, 9],
        "echo preserved registers differ from the stdout fstat caller",
    )
}
