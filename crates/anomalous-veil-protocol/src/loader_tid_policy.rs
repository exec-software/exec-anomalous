//! Userspace policy for the pinned Linux and Android one-task namespaces.

use crate::invocation;

pub const initial_task_id: u64 = 1;
const tid_sequence: u64 = 19;
const acknowledged_fs_sequence: u64 = 18;
const tid_address: u64 = 0x1_4000_1450;

/// Local to one fresh Android observer. The initial thread is the process
/// leader. Neither number identifies a kernel task or authorizes a reply.
pub struct android_initial_thread {
    id: u64,
}

impl android_initial_thread {
    /// Bind the ID only after the observer receives the FS acknowledgement
    /// and the next invocation. Both identity calls have no arguments.
    pub fn at_getpid(request: invocation, acknowledged: u64) -> Option<Self> {
        (acknowledged == 1 && request.sequence() == 2 && request.number() == 39).then_some(Self {
            id: initial_task_id,
        })
    }

    pub fn pid(&self) -> u64 {
        self.id
    }

    /// Consume the same binding after the delayed getpid acknowledgement.
    pub fn gettid(self, request: invocation, acknowledged: u64) -> Option<u64> {
        (acknowledged == 2 && request.sequence() == 3 && request.number() == 186).then_some(self.id)
    }
}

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
    fn android_leader_reuses_its_pid_for_gettid_regardless_of_unused_registers() {
        for args in [
            [0; 6],
            [u64::MAX; 6],
            [0x1002, 0x7fff_0000_fe28, 0, 0, 0, 0],
        ] {
            let process = invocation::new(2, 39, args).unwrap();
            let thread = invocation::new(3, 186, args).unwrap();
            let leader = android_initial_thread::at_getpid(process, 1).unwrap();
            let pid = leader.pid();
            assert_eq!(pid, 1);
            assert_eq!(leader.gettid(thread, 2), Some(pid));
        }
    }

    #[test]
    fn android_identity_requires_the_exact_call_and_acknowledged_predecessor() {
        let process = invocation::new(2, 39, [0; 6]).unwrap();
        for (sequence, number, other, ack) in [(2, 39, 186, 1), (3, 186, 39, 2)] {
            for (seq, nr, prior) in [
                (sequence - 1, number, ack),
                (sequence + 1, number, ack),
                (sequence | (1 << 32), number, ack),
                (sequence, other, ack),
                (sequence, number | (1 << 32), ack),
                (sequence, number, ack - 1),
                (sequence, number, ack + 1),
                (sequence, number, ack | (1 << 32)),
            ] {
                let query = invocation::new(seq, nr, [0; 6]).unwrap();
                if sequence == 2 {
                    assert!(android_initial_thread::at_getpid(query, prior).is_none());
                } else {
                    let leader = android_initial_thread::at_getpid(process, 1).unwrap();
                    assert_eq!(leader.gettid(query, prior), None);
                }
            }
        }
    }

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
