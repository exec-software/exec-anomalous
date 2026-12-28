#![forbid(unsafe_code)]

//! Registration evidence for the fixed single-caller launch. A sample never
//! authorizes an access. Each transition needs a fresh suspended-caller read.

use crate::arch::x86_64::{
    linux_loader_reply::follows_mapping,
    mapping_plan::user_address_limit,
    paging::{page_permissions, page_size},
};
use crate::identity::task_identity;
use crate::memory::physical::physical_range;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct location {
    address: u64,
    region: [u64; 2],
    physical: u64,
}

impl location {
    pub(super) fn checked(
        address: u64,
        [start, end]: [u64; 2],
        permissions: page_permissions,
        data: physical_range,
    ) -> Option<Self> {
        if !permissions.user
            || !permissions.writable
            || permissions.executable
            || start == 0
            || end > user_address_limit
            || !start.is_multiple_of(page_size)
            || !end.is_multiple_of(page_size)
            || !address.is_multiple_of(4)
            || address < start
            || address.checked_add(4)? > end
            || data.base == 0
            || !data.base.is_multiple_of(page_size)
            || data.length != end.checked_sub(start)?
        {
            return None;
        }
        let physical = data.base.checked_add(address - start)?;
        (physical.checked_add(4)? <= data.end()?).then_some(Self {
            address,
            region: [start, end],
            physical,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct sample {
    pub(super) caller: task_identity,
    pub(super) veil: task_identity,
    pub(super) incarnation: u64,
    pub(super) root: u64,
    pub(super) fs: u64,
    pub(super) location: location,
    pub(super) word: u32,
    pub(super) correlation: [u64; 4],
}

// No live physical address, task or scheduler ticket survives retirement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct receipt {
    pub(super) address: u64,
    pub(super) region: [u64; 2],
    pub(super) before: u32,
    pub(super) at_commit: u32,
    pub(super) retired: u32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum registration {
    #[default]
    empty,
    staged(sample),
    active {
        original: sample,
        latest: [u64; 4],
        at_commit: u32,
    },
    retired(receipt),
}

impl registration {
    pub(super) fn stage(&mut self, observed: sample, request_address: u64, result: u64) -> bool {
        if *self != Self::empty
            || observed.location.address != request_address
            || observed.word == 0
            || u64::from(observed.word) != result
        {
            return false;
        }
        *self = Self::staged(observed);
        true
    }

    pub(super) fn prepare(&self, current: sample, result: u64) -> Option<Self> {
        let Self::staged(original) = *self else {
            return None;
        };
        (original == current && result == u64::from(current.word)).then_some(Self::active {
            original,
            latest: current.correlation,
            at_commit: current.word,
        })
    }

    pub(super) fn successor(&self, current: sample, retire: bool) -> Option<Self> {
        let Self::active {
            original,
            latest,
            at_commit,
        } = *self
        else {
            return None;
        };
        if !follows_mapping(latest, current.correlation, 1)
            || current
                != (sample {
                    correlation: current.correlation,
                    ..original
                })
        {
            return None;
        }
        if retire {
            Some(Self::retired(receipt {
                address: original.location.address,
                region: original.location.region,
                before: original.word,
                at_commit,
                retired: current.word,
            }))
        } else {
            Some(Self::active {
                original,
                latest: current.correlation,
                at_commit,
            })
        }
    }
}

#[cfg(test)]
#[path = "android_exit_word_tests.rs"]
mod tests;
