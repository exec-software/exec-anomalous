//! Linux policy for the pinned x86-64 loader's robust-list registration.

use crate::invocation;

const head_address: u64 = 0x1_4000_1460;
const head_length: u64 = 24;

/// Recognize the exact head after the TID reply. The embedding verifies
/// task identity, live ownership and the acknowledged sequence.
pub fn set_robust_list(request: invocation, acknowledged: u64) -> Option<u64> {
    let [address, length, ..] = request.arguments();
    (request.sequence() == 20
        && acknowledged == 19
        && request.number() == 273
        && address == head_address
        && length == head_length)
        .then_some(address)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_observed_head_and_ignores_unused_registers() {
        let pinned = [5368714336, 24, 1610846408, 136, 136, 0];
        let request = invocation::new(20, 273, pinned).unwrap();
        assert_eq!(set_robust_list(request, 19), Some(0x1_4000_1460));
        let other = invocation::new(20, 273, [pinned[0], 24, u64::MAX, 0, 1, 2]).unwrap();
        assert_eq!(set_robust_list(other, 19), Some(pinned[0]));
        #[cfg(feature = "source-mapping")]
        assert_eq!(head_length, crate::robust_list_stage::robust_list_bytes);
    }

    #[test]
    fn rejects_wrong_history_number_pointer_or_length_without_truncating() {
        let head = head_address;
        for (sequence, number, address, length, acknowledged) in [
            (19, 273, head, 24, 19),
            (21, 273, head, 24, 19),
            (20, 218, head, 24, 19),
            (20, (1 << 32) | 273, head, 24, 19),
            (20, 273, 0, 24, 19),
            (20, 273, head - 16, 24, 19),
            (20, 273, head + 8, 24, 19),
            (20, 273, head, 0, 19),
            (20, 273, head, 23, 19),
            (20, 273, head, 25, 19),
            (20, 273, head, (1 << 32) | 24, 19),
            (20, 273, head, 24, 18),
            (20, 273, head, 24, 20),
        ] {
            let request = invocation::new(sequence, number, [address, length, 0, 0, 0, 0]).unwrap();
            assert_eq!(set_robust_list(request, acknowledged), None);
        }
    }
}
