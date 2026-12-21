//! Policy for the pinned echo launch's captured output stream. Descriptor
//! one is separate from the immutable library file service and its handles.

use crate::{invocation, loader_policy::read_error};

const destination: u64 = 0x7fff_0000_faf0;

// Linux x86-64 stat for a synthetic pipe. Use the launch UID and GID.
// Device, length, timestamps, block count, padding and reserved fields stay zero.
const status: [u8; 144] = {
    let mut bytes = [0; 144];
    let (_, rest) = bytes.split_at_mut(8);
    let (inode, rest) = rest.split_at_mut(8);
    let (links, rest) = rest.split_at_mut(8);
    let (mode, rest) = rest.split_at_mut(4);
    let (uid, rest) = rest.split_at_mut(4);
    let (gid, rest) = rest.split_at_mut(4);
    let (_, rest) = rest.split_at_mut(20);
    let (block_size, _) = rest.split_at_mut(8);
    inode.copy_from_slice(&1u64.to_le_bytes());
    links.copy_from_slice(&1u64.to_le_bytes());
    mode.copy_from_slice(&0o010600u32.to_le_bytes());
    uid.copy_from_slice(&1000u32.to_le_bytes());
    gid.copy_from_slice(&1000u32.to_le_bytes());
    block_size.copy_from_slice(&4096u64.to_le_bytes());
    bytes
};

/// Match the observed fstat after the successful private allocation.
/// The native stack copy gate still validates the live caller and extent.
pub fn stdout_stat(request: invocation, acknowledged: u64) -> Option<(u64, &'static [u8; 144])> {
    let [descriptor, output, ..] = request.arguments();
    (request.sequence() == 32
        && acknowledged == 31
        && request.number() == 5
        && descriptor == 1
        && output == destination)
        .then_some((output, &status))
}

const source: u64 = 0x1_8000_02f0;
pub const write_bytes: usize = 10;

/// The pinned write follows the committed status report. Its unused
/// argument registers do not describe the data to be delivered.
pub fn stdout_write(request: invocation, acknowledged: u64) -> Option<u64> {
    let [descriptor, buffer, count, ..] = request.arguments();
    (request.sequence() == 33
        && acknowledged == 32
        && request.number() == 1
        && descriptor == 1
        && buffer == source
        && count == write_bytes as u64)
        .then_some(buffer)
}

/// Copy exactly the selected bytes, including any interior zero. A failed
/// read stops immediately and never returns a partially filled record.
pub fn capture_stdout(
    buffer: u64,
    mut read: impl FnMut(u64) -> Result<u8, read_error>,
) -> Result<[u8; write_bytes], read_error> {
    if buffer != source {
        return Err(read_error::unsupported);
    }
    let mut bytes = [0; write_bytes];
    for (offset, byte) in bytes.iter_mut().enumerate() {
        *byte = read(buffer + offset as u64)?;
    }
    Ok(bytes)
}

/// Only the two standard streams, in order after a completed write.
/// Linux close uses only the descriptor word.
pub fn close_stream(request: invocation, acknowledged: u64) -> bool {
    matches!(request.sequence(), 34 | 35)
        && acknowledged == request.sequence() - 1
        && request.number() == 3
        && request.arguments()[0] == request.sequence() - 33
}

#[cfg(test)]
mod tests {
    use super::*;

    const pinned: [u64; 6] = [
        1,
        0x7fff_0000_faf0,
        0x1_0020_2ee0,
        0,
        0x8002,
        0x201_0000_0001,
    ];

    #[test]
    fn encodes_the_complete_pipe_status_and_ignores_unused_registers() {
        let mut expected = [0u8; 144];
        expected[8..16].copy_from_slice(&1u64.to_le_bytes());
        expected[16..24].copy_from_slice(&1u64.to_le_bytes());
        expected[24..28].copy_from_slice(&(0o010000u32 | 0o600).to_le_bytes());
        expected[28..32].copy_from_slice(&1000u32.to_le_bytes());
        expected[32..36].copy_from_slice(&1000u32.to_le_bytes());
        expected[56..64].copy_from_slice(&4096u64.to_le_bytes());
        for args in [pinned, [1, pinned[1], 0, u64::MAX, 2, 3]] {
            let request = invocation::new(32, 5, args).unwrap();
            assert_eq!(stdout_stat(request, 31), Some((pinned[1], &expected)));
        }
    }

    #[test]
    fn rejects_other_descriptors_addresses_and_unacknowledged_calls() {
        for index in 0..2 {
            for bit in 0..64 {
                let mut args = pinned;
                args[index] ^= 1 << bit;
                assert_eq!(stdout_stat(invocation::new(32, 5, args).unwrap(), 31), None);
            }
        }
        for (sequence, number, ack) in [
            (31, 5, 30),
            (33, 5, 32),
            ((1 << 32) | 32, 5, 31),
            (32, 262, 31),
            (32, (1 << 32) | 5, 31),
            (32, 5, 30),
            (32, 5, 32),
            (32, 5, (1 << 32) | 31),
        ] {
            let request = invocation::new(sequence, number, pinned).unwrap();
            assert_eq!(stdout_stat(request, ack), None);
        }
    }

    const write: [u64; 6] = [1, 0x1_8000_02f0, 10, 1, 0, 0];

    #[test]
    fn write_requires_the_exact_request_after_the_status_acknowledgement() {
        for args in [write, [1, write[1], 10, u64::MAX, 2, 3]] {
            let packet = invocation::new(33, 1, args).unwrap();
            assert_eq!(stdout_write(packet, 32), Some(write[1]));
            assert_eq!(stdout_stat(packet, 32), None);
        }
        for index in 0..3 {
            for bit in 0..64 {
                let mut args = write;
                args[index] ^= 1 << bit;
                assert_eq!(
                    stdout_write(invocation::new(33, 1, args).unwrap(), 32),
                    None
                );
            }
        }
        for (sequence, number, acknowledged) in [
            (32, 1, 31),
            (34, 1, 33),
            ((1 << 32) | 33, 1, 32),
            (33, 20, 32),
            (33, (1 << 32) | 1, 32),
            (33, 1, 31),
            (33, 1, 33),
            (33, 1, (1 << 32) | 32),
        ] {
            let query = invocation::new(sequence, number, write).unwrap();
            assert_eq!(stdout_write(query, acknowledged), None);
        }
    }

    #[test]
    fn capture_preserves_each_caller_byte_including_zero_and_non_text() {
        let input = [0, 12, 0xef, 0xa0, 0, 22, 0xff, 0x11, 0, 3];
        let mut calls = 0;
        let output = capture_stdout(write[1], |address| {
            assert_eq!(address, write[1] + calls as u64);
            let byte = input[calls];
            calls += 1;
            Ok(byte)
        });
        assert_eq!(output, Ok(input));
        assert_eq!(calls, input.len());
    }

    #[test]
    fn capture_fails_at_the_first_read_error_without_returning_a_prefix() {
        for address in [0, write[1] - 1, write[1] + 1, u64::MAX] {
            assert_eq!(
                capture_stdout(address, |_| unreachable!()),
                Err(read_error::unsupported)
            );
        }
        for error in [read_error::inaccessible, read_error::unsupported] {
            for failure in 0..write_bytes {
                let mut calls = 0;
                let result = capture_stdout(write[1], |address| {
                    assert_eq!(address, write[1] + calls as u64);
                    calls += 1;
                    if calls == failure + 1 {
                        Err(error)
                    } else {
                        Ok(0x5a)
                    }
                });
                assert_eq!(result, Err(error));
                assert_eq!(calls, failure + 1);
            }
        }
    }

    #[test]
    fn closes_only_the_two_streams_in_order_after_the_captured_write() {
        for (sequence, fd) in [(34, 1), (35, 2)] {
            for args in [[fd, 0, 0, 0, 0, 0], [fd, u64::MAX, 5, 1, 2, 3]] {
                let request = invocation::new(sequence, 3, args).unwrap();
                assert!(close_stream(request, sequence - 1));
                assert!(!close_stream(request, sequence));
                assert!(!close_stream(request, sequence - 2));
                assert!(!close_stream(request, (1 << 32) | (sequence - 1)));
                assert_eq!(stdout_write(request, sequence - 1), None);
            }
            for other in [0, 3 - fd, 3, (1 << 32) | fd, u64::MAX] {
                let request = invocation::new(sequence, 3, [other, 0, 0, 0, 0, 0]).unwrap();
                assert!(!close_stream(request, sequence - 1));
            }
            for (call, number) in [
                (33, 3),
                (36, 3),
                ((1 << 32) | sequence, 3),
                (sequence, 1),
                (sequence, (1 << 32) | 3),
            ] {
                let request = invocation::new(call, number, [fd, 0, 0, 0, 0, 0]).unwrap();
                assert!(!close_stream(request, call - 1));
            }
        }
    }
}
