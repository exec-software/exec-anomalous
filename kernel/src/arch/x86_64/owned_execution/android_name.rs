#![forbid(unsafe_code)]

//! A name belongs to one published allocation. It grants no copy authority.

use crate::arch::x86_64::linux_loader_reply::follows_mapping;

pub(super) const width: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct binding {
    label: [u8; width],
    ticket: [u64; 4],
}

impl binding {
    pub(super) fn prepare(
        allocation: [u64; 2],
        requested: [u64; 2],
        publication: [u64; 4],
        ticket: [u64; 4],
        label: [u8; width],
    ) -> Option<Self> {
        // Pin the complete initialized string, including the terminator.
        // Compare unrounded allocation lengths, never the page capacity.
        (requested == allocation
            && follows_mapping(publication, ticket, 1)
            && &label == b"arc4random data\0")
            .then_some(Self { label, ticket })
    }

    pub(super) fn successor(self, ticket: [u64; 4], fresh: [u8; width]) -> Option<Self> {
        (follows_mapping(self.ticket, ticket, 1) && self.label == fresh)
            .then_some(Self { ticket, ..self })
    }
}

// The stack label covers only the usable suffix of the allocation.
// Its owner supplies the live geometry from the published guard.
pub(super) const stack_width: usize = 20;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct stack_binding {
    pub(super) span: [u64; 2],
    label: [u8; stack_width],
    ticket: [u64; 4],
}

impl stack_binding {
    pub(super) fn prepare(
        span: [u64; 2],
        requested: [u64; 2],
        publication: [u64; 4],
        ticket: [u64; 4],
        label: [u8; stack_width],
    ) -> Option<Self> {
        // The intervening requests protect the prefix and register the suffix.
        (span == requested
            && follows_mapping(publication, ticket, 3)
            && &label == b"thread signal stack\0")
            .then_some(Self {
                span,
                label,
                ticket,
            })
    }

    pub(super) fn successor(
        self,
        span: [u64; 2],
        ticket: [u64; 4],
        fresh: [u8; stack_width],
    ) -> Option<Self> {
        (self.span == span && follows_mapping(self.ticket, ticket, 1) && self.label == fresh)
            .then_some(Self { ticket, ..self })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const allocation: [u64; 2] = [0x1_4000_0000, 1104];
    const publication: [u64; 4] = [10, 0, 17, 18];
    const naming: [u64; 4] = [10, 0, 19, 20];
    const next: [u64; 4] = [10, 0, 21, 22];
    const label: [u8; width] = *b"arc4random data\0";

    #[test]
    fn name_needs_the_exact_allocation_and_both_adjacent_tickets() {
        let live = binding::prepare(allocation, allocation, publication, naming, label).unwrap();
        let checked = live.successor(next, label).unwrap();
        assert!(checked.successor(next, label).is_none());
        assert!(checked.successor([10, 0, 23, 24], label).is_some());
        assert!(checked.successor([10, 0, 25, 26], label).is_none());
        for other in [
            [1 << 32, 1104],
            [allocation[0], 4096],
            [allocation[0] + 1, 1104],
        ] {
            assert!(binding::prepare(allocation, other, publication, naming, label).is_none());
        }
        for index in 0..4 {
            let mut changed = naming;
            changed[index] += 1;
            assert!(
                binding::prepare(allocation, allocation, publication, changed, label).is_none()
            );
            let mut stale = next;
            stale[index] += 1;
            assert!(live.successor(stale, label).is_none());
        }
        assert!(live.successor(naming, label).is_none());
        assert!(live.successor([10, 0, 23, 24], label).is_none());
    }

    #[test]
    fn every_name_byte_is_checked_on_install_and_on_the_successor() {
        let live = binding::prepare(allocation, allocation, publication, naming, label).unwrap();
        for index in 0..width {
            let mut changed = label;
            changed[index] ^= 1;
            assert!(
                binding::prepare(allocation, allocation, publication, naming, changed).is_none()
            );
            assert!(live.successor(next, changed).is_none());
            let checked = live.successor(next, label).unwrap();
            assert!(checked.successor([10, 0, 23, 24], changed).is_none());
        }
    }

    #[test]
    fn stack_name_belongs_to_the_guarded_suffix_across_two_tickets() {
        let span = [0x1_8000_4000, 32768];
        let call = [10, 0, 23, 24];
        let held = [10, 0, 25, 26];
        let bytes = *b"thread signal stack\0";
        let install =
            |range, ticket, data| stack_binding::prepare(span, range, publication, ticket, data);
        let live = install(span, call, bytes).unwrap();
        let checked = live.successor(span, held, bytes).unwrap();
        assert!(checked.successor(span, held, bytes).is_none());
        for wrong in [
            [span[0] - 16384, 49152],
            [span[0] - 4096, span[1]],
            [span[0], span[1] - 1],
            allocation,
        ] {
            assert!(install(wrong, call, bytes).is_none());
            assert!(live.successor(wrong, held, bytes).is_none());
        }
        for i in 0..stack_width {
            let mut changed = bytes;
            changed[i] ^= 1;
            assert!(install(span, call, changed).is_none());
            assert!(live.successor(span, held, changed).is_none());
        }
        for i in 0..4 {
            let mut changed = call;
            changed[i] ^= 2;
            assert!(install(span, changed, bytes).is_none());
            let mut stale = held;
            stale[i] ^= 2;
            assert!(live.successor(span, stale, bytes).is_none());
        }
        for stale in [publication, naming, next, held] {
            assert!(install(span, stale, bytes).is_none());
        }
        assert!(live.successor(span, call, bytes).is_none());
        assert!(live.successor(span, [10, 0, 27, 28], bytes).is_none());
    }
}
