//! The pinned x86-64 loader probes restartable sequences after registering
//! its robust list. This veil has no restartable-sequences service.

use crate::invocation;

const enosys: u64 = (-38i64) as u64;

/// Match only the observed probe. Keep the full pinned address and size
/// while interpreting flags and signature as Linux 32-bit arguments.
pub fn unsupported_rseq(request: invocation, acknowledged: u64) -> Option<u64> {
    let [address, size, flags, signature, ..] = request.arguments();
    (request.sequence() == 21
        && acknowledged == 20
        && request.number() == 334
        && address == 0x1_4000_1aa0
        && size == 32
        && flags as u32 == 0
        && signature as u32 == 0x5305_3053)
        .then_some(enosys)
}

#[cfg(test)]
mod tests {
    use super::*;

    const pinned: [u64; 6] = [0x1_4000_1aa0, 32, 0, 0x5305_3053, 0, 0];

    #[test]
    fn returns_full_width_enosys_and_ignores_unused_bits() {
        let mut other = pinned;
        other[2] |= u64::MAX << 32;
        other[3] |= 1 << 63;
        other[4] = 17;
        other[5] = u64::MAX;
        for args in [pinned, other] {
            let request = invocation::new(21, 334, args).unwrap();
            assert_eq!(unsupported_rseq(request, 20), Some(0xffff_ffff_ffff_ffda));
        }
    }

    #[test]
    fn rejects_unrelated_requests_and_unacknowledged_history() {
        for (sequence, number, acknowledged) in [
            (20, 334, 20),
            (22, 334, 20),
            ((1 << 32) | 21, 334, 20),
            (21, 273, 20),
            (21, (1 << 32) | 334, 20),
            (21, 334, 19),
            (21, 334, 21),
            (21, 334, (1 << 32) | 20),
        ] {
            let request = invocation::new(sequence, number, pinned).unwrap();
            assert_eq!(unsupported_rseq(request, acknowledged), None);
        }
    }

    #[test]
    fn rejects_changed_extent_flags_or_signature() {
        for (index, value) in [
            (0, 0),
            (0, 0x4000_1aa0),
            (0, pinned[0] + 32),
            (1, 0),
            (1, 31),
            (1, 33),
            (1, (1 << 32) | 32),
            (2, 1),
            (2, 1 << 31),
            (3, 0),
            (3, pinned[3] ^ (1 << 31)),
        ] {
            let mut args = pinned;
            args[index] = value;
            let request = invocation::new(21, 334, args).unwrap();
            assert_eq!(unsupported_rseq(request, 20), None);
        }
    }
}
