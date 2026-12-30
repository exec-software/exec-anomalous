// Copyright (C) MMVIII - MMXXVI Execute Software. All rights reserved.
// SPDX-License-Identifier: MIT
#![forbid(unsafe_code)]

//! The pinned linker initializes libc globals between two read-only intervals.
//! Both reductions must apply to the same object in the original data load.
use super::linux_loader_reply::follows_mapping;

pub(super) const base: u64 = 0x6019_8000;
pub(super) const bytes: u64 = 4 * super::paging::page_size;
pub(super) type ticket = [u64; 4];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum change {
    initial,
    writable,
    sealed,
}

impl change {
    pub(super) fn at(sequence: u64) -> Option<Self> {
        match sequence {
            18 => Some(Self::initial),
            19 => Some(Self::writable),
            20 => Some(Self::sealed),
            _ => None,
        }
    }

    pub(super) fn readonly(self) -> bool {
        self != Self::writable
    }

    pub(super) fn request(self) -> [u64; 3] {
        [base, bytes, if self.readonly() { 1 } else { 3 }]
    }

    // The BSS naming reply intervenes between RELRO and the first change.
    // Keep the writable ticket too, so an empty reduction cannot start over.
    pub(super) fn admits(
        self,
        relro: ticket,
        previous: Option<(Self, ticket)>,
        next: ticket,
    ) -> bool {
        match (self, previous) {
            (Self::initial, None) => follows_mapping(relro, next, 2),
            (Self::writable, Some((Self::initial, last))) => {
                follows_mapping(relro, last, 2) && follows_mapping(last, next, 1)
            }
            (Self::sealed, Some((Self::writable, last))) => {
                follows_mapping(relro, last, 3) && follows_mapping(last, next, 1)
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_change_needs_its_own_consecutive_ticket_after_the_name() {
        let relro = [14, 0, 31, 32];
        let mut previous = None;
        for (sequence, expected, mode) in [
            (18, change::initial, 1),
            (19, change::writable, 3),
            (20, change::sealed, 1),
        ] {
            let ticket = [14, 0, 2 * sequence - 1, 2 * sequence];
            assert_eq!(change::at(sequence), Some(expected));
            assert_eq!(expected.request(), [0x6019_8000, 16384, mode]);
            for candidate in [change::initial, change::writable, change::sealed] {
                assert_eq!(
                    candidate.admits(relro, previous, ticket),
                    candidate == expected
                );
            }
            for i in 0..4 {
                let mut other = ticket;
                other[i] += 1;
                assert!(!expected.admits(relro, previous, other));
                let mut other = relro;
                other[i] += 1;
                assert!(!expected.admits(other, previous, ticket));
                if let Some((stage, mut stale)) = previous {
                    stale[i] += 1;
                    assert!(!expected.admits(relro, Some((stage, stale)), ticket));
                }
            }
            previous = Some((expected, ticket));
            assert!(!expected.admits(relro, previous, ticket));
        }
        assert_eq!(change::at(17), None);
        assert_eq!(change::at(21), None);
        assert!(!change::initial.admits(relro, previous, [14, 0, 41, 42]));
    }
}
