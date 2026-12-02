//! Linux policy for the pinned loader's one-task namespace.

use crate::invocation;

pub const initial_task_id: u64 = 1;
const tid_sequence: u64 = 19;
const acknowledged_fs_sequence: u64 = 18;
const tid_address: u64 = 0x1_4000_1450;

/// Recognize the pinned registration after the FS reply. The embedding still
/// authenticates the current caller, previous acknowledgement and live owner.
pub fn set_tid_address(request: invocation, acknowledged: u64) -> Option<u64> {
    let address = request.arguments()[0];
    (request.sequence() == tid_sequence
        && acknowledged == acknowledged_fs_sequence
        && request.number() == 218
        && address == tid_address)
        .then_some(address)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_actual_pointer_and_leaves_unused_arguments_opaque() {
        let pinned = [5368714320, 5368713600, 1610846408, 136, 136, 0];
        let request = invocation::new(19, 218, pinned).unwrap();
        assert_eq!(set_tid_address(request, 18), Some(0x1_4000_1450));
        let other = invocation::new(19, 218, [pinned[0], 0, u64::MAX, 7, 8, 9]).unwrap();
        assert_eq!(set_tid_address(other, 18), Some(pinned[0]));
        assert_eq!(initial_task_id, 1);
    }

    #[test]
    fn rejects_unrecognized_registration_and_history() {
        for (sequence, number, address, acknowledged) in [
            (18, 218, tid_address, 18),
            (20, 218, tid_address, 18),
            (19, 158, tid_address, 18),
            (19, (1 << 32) | 218, tid_address, 18),
            (19, 218, 0, 18),
            (19, 218, tid_address + 1, 18),
            (19, 218, tid_address + 4, 18),
            (19, 218, tid_address, 17),
            (19, 218, tid_address, 19),
        ] {
            let request = invocation::new(sequence, number, [address, 0, 0, 0, 0, 0]).unwrap();
            assert_eq!(set_tid_address(request, acknowledged), None);
        }
    }
}
