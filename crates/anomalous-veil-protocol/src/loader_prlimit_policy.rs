//! The pinned x86-64 loader asks for its own stack limits after relocation.
//! The launch provides sixteen fixed pages with no stack growth.

use crate::invocation;

const stack_bytes: u64 = 16 * 4096;
const rlimit_stack: u64 = 3;
const output_address: u64 = 0x7fff_0000_faa0;
// The additional argv pointer and string lower the aligned echo stack by 16 bytes.
const echo_output_address: u64 = 0x7fff_0000_fa90;
const limits: [u8; 16] = {
    let mut bytes = [0; 16];
    let (soft, hard) = bytes.split_at_mut(8);
    soft.copy_from_slice(&stack_bytes.to_le_bytes());
    hard.copy_from_slice(&stack_bytes.to_le_bytes());
    bytes
};

/// Match only the observed query. The native copy gate checks the live output.
pub fn stack_limit(request: invocation, acknowledged: u64) -> Option<(u64, &'static [u8; 16])> {
    stack_limit_at(request, acknowledged, output_address)
}

/// Match the query on the separate two-argument echo launch stack.
pub fn echo_stack_limit(
    request: invocation,
    acknowledged: u64,
) -> Option<(u64, &'static [u8; 16])> {
    stack_limit_at(request, acknowledged, echo_output_address)
}

fn stack_limit_at(
    request: invocation,
    acknowledged: u64,
    destination: u64,
) -> Option<(u64, &'static [u8; 16])> {
    let [pid, resource, new_limit, old_limit, ..] = request.arguments();
    (request.sequence() == 25
        && acknowledged == 24
        && request.number() == 302
        && pid == 0
        && resource == rlimit_stack
        && new_limit == 0
        && old_limit == destination)
        .then_some((old_limit, &limits))
}

#[cfg(test)]
mod tests {
    use super::*;

    const pinned: [u64; 6] = [0, 3, 0, 0x7fff_0000_faa0, 0, 13];

    #[test]
    fn returns_two_little_endian_limits_and_ignores_unused_registers() {
        let mut other = pinned;
        other[4] = u64::MAX;
        other[5] = 0;
        for args in [pinned, other] {
            let request = invocation::new(25, 302, args).unwrap();
            let (destination, bytes) = stack_limit(request, 24).unwrap();
            assert_eq!(destination, 0x7fff_0000_faa0);
            assert_eq!(bytes, &[0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0]);
        }
    }

    #[test]
    fn echo_stack_reply_is_bound_to_the_two_argument_launch() {
        let mut echo = pinned;
        echo[3] = 0x7fff_0000_fa90;
        for args in [echo, [0, 3, 0, echo[3], u64::MAX, 7]] {
            let query = invocation::new(25, 302, args).unwrap();
            assert_eq!(echo_stack_limit(query, 24), Some((echo[3], &limits)));
            assert_eq!(stack_limit(query, 24), None);
        }
        let original = invocation::new(25, 302, pinned).unwrap();
        assert_eq!(echo_stack_limit(original, 24), None);
        for index in 0..4 {
            for mask in [1, 1 << 32] {
                let mut args = echo;
                args[index] ^= mask;
                let query = invocation::new(25, 302, args).unwrap();
                assert_eq!(echo_stack_limit(query, 24), None);
            }
        }
        for (sequence, number, acknowledged) in [(26, 302, 25), (25, 302, 23), (25, 97, 24)] {
            let query = invocation::new(sequence, number, echo).unwrap();
            assert_eq!(echo_stack_limit(query, acknowledged), None);
        }
    }

    #[test]
    fn requires_the_exact_query_after_interpreter_protection() {
        for (sequence, number, acknowledged) in [
            (24, 302, 23),
            (26, 302, 25),
            ((1 << 32) | 25, 302, 24),
            (25, 97, 24),
            (25, (1 << 32) | 302, 24),
            (25, 302, 23),
            (25, 302, 25),
            (25, 302, (1 << 32) | 24),
        ] {
            let request = invocation::new(sequence, number, pinned).unwrap();
            assert_eq!(stack_limit(request, acknowledged), None);
        }
    }

    #[test]
    fn refuses_other_processes_resources_limit_sets_and_outputs() {
        for (index, value) in [
            (0, 1),
            (0, 1 << 32),
            (1, 0),
            (1, 7),
            (1, (1 << 32) | 3),
            (2, 1),
            (2, 1 << 32),
            (2, pinned[3]),
            (3, 0),
            (3, pinned[3] - 8),
            (3, pinned[3] + 1),
            (3, pinned[3] + 16),
            (3, pinned[3] & 0xffff_ffff),
            (3, u64::MAX),
        ] {
            let mut args = pinned;
            args[index] = value;
            let request = invocation::new(25, 302, args).unwrap();
            assert_eq!(stack_limit(request, 24), None);
        }
    }
}
