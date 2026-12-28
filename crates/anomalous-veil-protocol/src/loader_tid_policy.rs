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

/// Bionic registers the main thread's own TID word after the temporary TLS
/// mapping. Only RDI is an argument. The native owner checks the live extent.
pub fn android_set_tid_address(request: invocation, acknowledged: u64) -> Option<u64> {
    let address = request.arguments()[0];
    (acknowledged == 4
        && request.sequence() == 5
        && request.number() == 218
        && address == 0x6019_d098)
        .then_some(address)
}

/// A second gettid follows the delayed registration acknowledgement. Reuse
/// this observer's earlier gettid result, independent of unused registers.
pub fn android_registered_gettid(
    request: invocation,
    acknowledged: u64,
    previous_tid: u64,
) -> Option<u64> {
    (acknowledged == 5
        && request.sequence() == 6
        && request.number() == 186
        && previous_tid == initial_task_id)
        .then_some(previous_tid)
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
    fn android_registers_the_linker_word_and_reuses_the_acknowledged_tid() {
        let leader =
            android_initial_thread::at_getpid(invocation::new(2, 39, [0; 6]).unwrap(), 1).unwrap();
        let tid = leader
            .gettid(invocation::new(3, 186, [0; 6]).unwrap(), 2)
            .unwrap();
        for unused in [0, u64::MAX] {
            let mut args = [unused; 6];
            args[0] = 0x6019_d098;
            let registration = invocation::new(5, 218, args).unwrap();
            assert_eq!(android_set_tid_address(registration, 4), Some(args[0]));
            assert_eq!(set_tid_address(registration, 4), None);
            let next = invocation::new(6, 186, [unused; 6]).unwrap();
            assert_eq!(android_registered_gettid(next, 5, tid), Some(tid));
            for wrong in [0, 2, tid | (1 << 32)] {
                assert_eq!(android_registered_gettid(next, 5, wrong), None);
            }
        }
    }

    #[test]
    fn android_rejects_a_different_word_or_registration_history() {
        let word = 0x6019_d098;
        for address in [
            0,
            word + 1,
            word + 4,
            word | (1 << 32),
            0x1_0000_0000,
            tid_address,
        ] {
            let request = invocation::new(5, 218, [address, 0, 0, 0, 0, 0]).unwrap();
            assert_eq!(android_set_tid_address(request, 4), None);
        }
        for (sequence, number, ack) in [(5, 218, 4), (6, 186, 5)] {
            for (seq, nr, prior) in [
                (sequence - 1, number, ack),
                (sequence + 1, number, ack),
                (sequence | (1 << 32), number, ack),
                (sequence, 39, ack),
                (sequence, number | (1 << 32), ack),
                (sequence, number, ack - 1),
                (sequence, number, ack + 1),
                (sequence, number, ack | (1 << 32)),
            ] {
                let request = invocation::new(seq, nr, [word, 0, 0, 0, 0, 0]).unwrap();
                assert_eq!(android_set_tid_address(request, prior), None);
                assert_eq!(
                    android_registered_gettid(request, prior, initial_task_id),
                    None
                );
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
