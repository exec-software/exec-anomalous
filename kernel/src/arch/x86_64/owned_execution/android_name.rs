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
}
