extern crate std;

use super::*;
use crate::arch::x86_64::physical_access::{
    accessed, no_execute, page_size, planned_physical_window, present, proof_window_base, writable,
};
use core::cell::Cell;
use std::vec::Vec;

const physical_base: u64 = 0x200000;
const initial_root: u64 = 0x20000;
const other_root: u64 = 0x1000000;

// This backing supplies failed/successful control observations, not a model of
// privileged instructions. Production still calls the unchanged is_current.
pub(super) struct backing {
    pub(super) root: Cell<u64>,
    controls_valid: Cell<bool>,
    alias: Cell<u64>,
    checks: Cell<usize>,
    reads: Cell<usize>,
    refuse: Cell<Option<u64>>,
    words: Vec<Cell<u64>>,
}

impl backing {
    fn new(alias: u64) -> Self {
        Self {
            root: Cell::new(initial_root),
            controls_valid: Cell::new(true),
            alias: Cell::new(alias),
            checks: Cell::new(0),
            reads: Cell::new(0),
            refuse: Cell::new(None),
            words: (0..1024).map(|index| Cell::new(index as u64)).collect(),
        }
    }

    pub(super) fn current<const task_count: usize>(
        &self,
        owner: &bootstrap_physical_access_group<task_count>,
    ) -> Option<u64> {
        self.checks.set(self.checks.get() + 1);
        let root = self.root.get();
        (self.controls_valid.get()
            && owner.accepts_root(root)
            && self.alias.get() & !accessed == owner.entry)
            .then_some(root)
    }

    pub(super) fn read(&self, physical: u64) -> Option<u64> {
        self.reads.set(self.reads.get() + 1);
        if self.refuse.get() == Some(physical) {
            return None;
        }
        let index = usize::try_from(physical.checked_sub(physical_base)? / 8).ok()?;
        let word = self.words.get(index)?;
        // SAFETY: This test owns the complete aligned Cell storage. Shared test
        // access only mutates through Cell between calls; no pointer escapes.
        Some(unsafe { ptr::read_volatile(word.as_ptr()) })
    }
}

fn owner() -> bootstrap_physical_access_group<3> {
    let mut owner = bootstrap_physical_access_group::new();
    owner.root = initial_root;
    owner.entry = (initial_root + page_size) | present | writable | no_execute;
    owner.borrowers[0] = other_root;
    owner.window = Some(
        planned_physical_window::new(
            physical_range::new(physical_base, 2 * page_size),
            proof_window_base,
        )
        .unwrap(),
    );
    owner
}

fn begin<'a>(
    owner: &'a bootstrap_physical_access_group<3>,
    memory: &'a backing,
) -> Option<return_table_observation<'a, 3>> {
    return_table_observation::begin(observation_access::backing { owner, memory })
}

#[test]
fn entry_refusal_exposes_no_word_and_missing_window_skips_control_access() {
    let mut owner = owner();
    let memory = backing::new(owner.entry);
    memory.controls_valid.set(false);
    assert!(begin(&owner, &memory).is_none());
    memory.controls_valid.set(true);
    memory.alias.set(owner.entry ^ writable);
    assert!(begin(&owner, &memory).is_none());
    memory.alias.set(owner.entry);
    for root in [0, 1, 0x400000, u64::MAX] {
        memory.root.set(root);
        assert!(begin(&owner, &memory).is_none());
    }
    assert_eq!(memory.checks.get(), 6);
    assert_eq!(memory.reads.get(), 0);
    owner.window = None;
    assert!(begin(&owner, &memory).is_none());
    assert_eq!(memory.checks.get(), 6);
}

#[test]
fn finish_checks_exact_entry_root_even_when_another_root_is_registered() {
    let owner = owner();
    for changed_root in [0, other_root, 0x400000] {
        let memory = backing::new(owner.entry);
        let observation = begin(&owner, &memory).unwrap();
        memory.root.set(changed_root);
        assert_eq!(observation.active_root(), changed_root);
        assert!(!observation.finish(true));
        assert_eq!(memory.checks.get(), 2);
        assert_eq!(memory.reads.get(), 0);
    }
}

#[test]
fn failed_endpoint_observation_cannot_accept_a_successful_tree() {
    let owner = owner();
    for corrupt_alias in [false, true] {
        let memory = backing::new(owner.entry);
        let mut observation = begin(&owner, &memory).unwrap();
        // SAFETY: The fixture owns this complete word for the observation.
        assert_eq!(unsafe { observation.read_word(physical_base) }, Some(0));
        if corrupt_alias {
            memory.alias.set(owner.entry | (1 << 6));
        } else {
            memory.controls_valid.set(false);
        }
        assert!(!observation.finish(true));
        assert_eq!(memory.checks.get(), 2);
        assert_eq!(memory.reads.get(), 1);
    }
}

#[test]
fn full_word_observation_keeps_each_read_and_only_two_control_checks() {
    let owner = owner();
    let memory = backing::new(owner.entry | accessed);
    let mut observation = begin(&owner, &memory).unwrap();
    for index in 0..1024 {
        // SAFETY: Each address is a distinct complete word in retained backing.
        assert_eq!(
            unsafe { observation.read_word(physical_base + index * 8) },
            Some(index)
        );
    }
    assert_eq!(memory.reads.get(), 1024);
    assert_eq!(memory.checks.get(), 1);
    assert!(observation.finish(true));
    assert_eq!(memory.checks.get(), 2);
}

#[test]
fn reads_are_fresh_and_invalid_word_geometry_never_reaches_backing() {
    let owner = owner();
    let memory = backing::new(owner.entry);
    let mut observation = begin(&owner, &memory).unwrap();
    for physical in [
        physical_base - 8,
        physical_base + 1,
        physical_base + 2 * page_size - 7,
        physical_base + 2 * page_size,
        u64::MAX - 7,
        u64::MAX,
    ] {
        // SAFETY: Each invalid extent must reject before dereferencing anything.
        assert_eq!(unsafe { observation.read_word(physical) }, None);
    }
    assert_eq!(memory.reads.get(), 0);
    for index in [0, 1, 511, 512, 1023] {
        let physical = physical_base + index as u64 * 8;
        // SAFETY: Both observations use the same complete live owned word.
        assert_eq!(
            unsafe { observation.read_word(physical) },
            Some(index as u64)
        );
        memory.words[index].set(0x1234_5678_9abc_def0);
        assert_eq!(
            unsafe { observation.read_word(physical) },
            Some(0x1234_5678_9abc_def0)
        );
    }
    assert_eq!(memory.reads.get(), 10);
    assert!(observation.finish(true));
    assert_eq!(memory.checks.get(), 2);
}

#[test]
fn partial_read_failure_and_tree_mismatch_still_finish_without_acceptance() {
    let owner = owner();
    for fail_read in [false, true] {
        for index in [0, 511, 512, 1023] {
            let memory = backing::new(owner.entry);
            if fail_read {
                memory.refuse.set(Some(physical_base + index * 8));
            } else {
                memory.words[index as usize].set(u64::MAX);
            }
            let mut observation = begin(&owner, &memory).unwrap();
            let valid = (0..1024).all(|word| {
                // SAFETY: The complete two-table fixture remains live. This
                // test loop is the observer, not a production callback API.
                (unsafe { observation.read_word(physical_base + word * 8) }) == Some(word)
            });
            assert!(!valid);
            assert!(!observation.finish(valid));
            assert_eq!(memory.reads.get(), index as usize + 1);
            assert_eq!(memory.checks.get(), 2);
        }
    }
}
