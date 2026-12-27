//! One read-only standard input per pinned cat launch. The supervisor
//! authenticates the live caller and commits the bytes before resumption.

use crate::{invocation, loader_stdout_policy::stream_status};

const buffer: u64 = 0x1_8000_1000;
const read_size: u64 = 1 << 17;
const binary_input: &[u8; 13] = b"alpha\0\xffomega\n";
const short_input: &[u8; 4] = b"Cat\n";
pub const capacity: usize = binary_input.len();

/// The launch selects a single immutable snapshot. The caller and its
/// requests cannot choose another one during the lifetime.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum input_file {
    binary,
    short,
}

impl input_file {
    const fn bytes(self) -> &'static [u8] {
        match self {
            Self::binary => binary_input,
            Self::short => short_input,
        }
    }

    /// Cat reuses its stdout status buffer for the read-only regular file.
    pub fn stat(self, request: invocation, acknowledged: u64) -> Option<(u64, &'static [u8; 144])> {
        const binary: [u8; 144] = stream_status(2, 0o100400, binary_input.len() as u64, 1);
        const short: [u8; 144] = stream_status(2, 0o100400, short_input.len() as u64, 1);
        let [fd, output, ..] = request.arguments();
        (request.sequence() == 33
            && acknowledged == 32
            && request.number() == 5
            && fd == 0
            && output == 0x7fff_0000_fb30)
            .then_some((
                output,
                match self {
                    Self::binary => &binary,
                    Self::short => &short,
                },
            ))
    }

    /// The first read takes the whole file. Only after that read and the
    /// subsequent write commit can the next read return EOF without a copy.
    pub fn read(self, request: invocation, acknowledged: u64) -> Option<(u64, &'static [u8])> {
        let seq = request.sequence();
        (matches!(seq, 35 | 37)
            && acknowledged == seq - 1
            && request.number() == 0
            && request.arguments()[..3] == [0, buffer, read_size])
        .then_some((buffer, if seq == 35 { self.bytes() } else { &[] }))
    }

    /// Require the exact successful read length. The veil must read the
    /// actual output bytes from the caller under the new write authority.
    pub fn write(self, request: invocation, acknowledged: u64) -> Option<(u64, usize)> {
        let length = self.bytes().len();
        (request.sequence() == 36
            && acknowledged == 35
            && request.number() == 1
            && request.arguments()[..3] == [1, buffer, length as u64])
        .then_some((buffer, length))
    }
}

/// Acknowledge the hint for the complete file without changing its offset.
pub fn sequential_advice(request: invocation, acknowledged: u64) -> Option<u64> {
    (request.sequence() == 34
        && acknowledged == 33
        && request.number() == 221
        && request.arguments()[..4] == [0, 0, 0, 2])
    .then_some(0)
}

/// After EOF each standard stream may be closed once, in order.
pub fn close_stream(request: invocation, acknowledged: u64) -> bool {
    let seq = request.sequence();
    matches!(seq, 38..=40)
        && acknowledged == seq - 1
        && request.number() == 3
        && request.arguments()[0] == seq - 38
}

#[cfg(test)]
mod tests {
    use super::*;

    const status_address: u64 = 0x7fff_0000_fb30;
    const read_args: [u64; 6] = [0, 0x1_8000_1000, 131072, 1, 0x1_0020_4b20, 0];

    #[test]
    fn each_input_has_its_own_size_and_exact_regular_file_metadata() {
        let query = invocation::new(33, 5, [0, status_address, 0xfff, 0x4000_71a5, 0, 0]).unwrap();
        for (file, size) in [(input_file::binary, 13u64), (input_file::short, 4u64)] {
            let mut expected = [0; 144];
            expected[8..16].copy_from_slice(&2u64.to_le_bytes());
            expected[16..24].copy_from_slice(&1u64.to_le_bytes());
            expected[24..28].copy_from_slice(&(0o100000u32 | 0o400).to_le_bytes());
            expected[28..32].copy_from_slice(&1000u32.to_le_bytes());
            expected[32..36].copy_from_slice(&1000u32.to_le_bytes());
            expected[48..56].copy_from_slice(&size.to_le_bytes());
            expected[56..64].copy_from_slice(&4096u64.to_le_bytes());
            expected[64..72].copy_from_slice(&1u64.to_le_bytes());
            let (address, bytes) = file.stat(query, 32).unwrap();
            assert_eq!(address, status_address);
            assert_eq!(*bytes, expected);
        }
    }

    #[test]
    fn reads_preserve_binary_bytes_and_bind_the_write_length_before_eof() {
        let first = invocation::new(35, 0, read_args).unwrap();
        let next = invocation::new(37, 0, read_args).unwrap();
        for (file, other, bytes) in [
            (
                input_file::binary,
                input_file::short,
                &b"alpha\0\xffomega\n"[..],
            ),
            (input_file::short, input_file::binary, &b"Cat\n"[..]),
        ] {
            assert_eq!(file.read(first, 34), Some((read_args[1], bytes)));
            assert!(bytes.len() <= capacity);
            let write =
                invocation::new(36, 1, [1, read_args[1], bytes.len() as u64, 1, 0, 0]).unwrap();
            assert_eq!(file.write(write, 35), Some((read_args[1], bytes.len())));
            assert_eq!(other.write(write, 35), None);
            assert_eq!(file.read(next, 36), Some((read_args[1], &[][..])));
            assert_eq!(file.read(first, 36), None);
            assert_eq!(file.read(next, 34), None);
        }
    }

    // Each operation has a fixed number of Linux arguments. Its unused
    // registers may vary, but even a high bit of a used word matters.
    fn check_gate(
        sequence: u64,
        number: u64,
        args: [u64; 6],
        used: usize,
        accepts: impl Fn(invocation, u64) -> bool,
    ) {
        let ack = sequence - 1;
        let exact = invocation::new(sequence, number, args).unwrap();
        assert!(accepts(exact, ack));
        let mut unused = args;
        unused[used..].fill(u64::MAX);
        assert!(accepts(
            invocation::new(sequence, number, unused).unwrap(),
            ack
        ));
        for other in [ack - 1, sequence, ack | (1 << 32)] {
            assert!(!accepts(exact, other));
        }
        for other in [sequence - 1, sequence + 1, sequence | (1 << 32)] {
            assert!(!accepts(
                invocation::new(other, number, args).unwrap(),
                other - 1
            ));
        }
        for bit in 0..64 {
            let changed = invocation::new(sequence, number ^ (1 << bit), args).unwrap();
            assert!(!accepts(changed, ack));
            for i in 0..used {
                let mut mutated = args;
                mutated[i] ^= 1 << bit;
                assert!(!accepts(
                    invocation::new(sequence, number, mutated).unwrap(),
                    ack
                ));
            }
        }
    }

    #[test]
    fn only_the_measured_requests_after_the_matching_predecessor_are_accepted() {
        check_gate(34, 221, [0, 0, 0, 2, 0, 0], 4, |r, a| {
            sequential_advice(r, a) == Some(0)
        });
        for file in [input_file::binary, input_file::short] {
            check_gate(33, 5, [0, status_address, 0, 0, 0, 0], 2, |r, a| {
                file.stat(r, a).is_some()
            });
            for seq in [35, 37] {
                check_gate(seq, 0, read_args, 3, |r, a| file.read(r, a).is_some());
            }
            check_gate(
                36,
                1,
                [1, read_args[1], file.bytes().len() as u64, 0, 0, 0],
                3,
                |r, a| file.write(r, a).is_some(),
            );
        }
        for (seq, fd) in [(38, 0), (39, 1), (40, 2)] {
            check_gate(seq, 3, [fd, 0, 0, 0, 0, 0], 1, close_stream);
        }
    }
}
