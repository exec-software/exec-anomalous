use super::*;
use crate::identity::{circle_id, task_id};

const word_address: u64 = 0x6019_d098;
const bounds: [u64; 2] = [0x6018_c000, 0x601a_9000];
const backing: physical_range = physical_range::new(0x40_0000, bounds[1] - bounds[0]);
const writable: page_permissions = page_permissions {
    user: true,
    writable: true,
    executable: false,
};

fn owner(slot: usize, generation: u64) -> task_identity {
    task_identity::new(
        task_id::try_from_parts(slot, generation).unwrap(),
        circle_id::try_from_parts(slot, 1).unwrap(),
    )
}

fn observed() -> sample {
    sample {
        caller: owner(0, 1),
        veil: owner(2, 1),
        incarnation: 5,
        root: 0x30_0000,
        fs: 0x7fff_0000_fe28,
        location: location::checked(word_address, bounds, writable, backing).unwrap(),
        word: 1,
        correlation: [5, 0, 9, 10],
    }
}

fn next(current: sample) -> sample {
    let [scheduler, service, _, last] = current.correlation;
    sample {
        correlation: [scheduler, service, last + 1, last + 2],
        ..current
    }
}

fn staged(current: sample) -> registration {
    let mut state = registration::default();
    assert!(state.stage(current, word_address, 1));
    state
}

#[test]
fn location_requires_one_complete_aligned_word_in_the_owned_extent() {
    let [start, end] = bounds;
    for address in [start, word_address, end - 4] {
        let place = location::checked(address, bounds, writable, backing).unwrap();
        assert_eq!(place.address, address);
        assert_eq!(place.region, bounds);
        assert_eq!(place.physical, backing.base + (address - start));
    }
    for address in [
        0,
        start - 4,
        start + 1,
        start + 2,
        start + 3,
        end - 2,
        end,
        u64::MAX - 3,
    ] {
        assert!(location::checked(address, bounds, writable, backing).is_none());
    }
    let top = user_address_limit;
    for (address, [lo, hi]) in [
        (word_address, [start, start]),
        (word_address, [end, start]),
        (word_address, [start + 1, end]),
        (word_address, [start, end - 1]),
        (4, [0, page_size]),
        (top, [top, top + page_size]),
    ] {
        let data = physical_range::new(backing.base, hi.saturating_sub(lo));
        assert!(location::checked(address, [lo, hi], writable, data).is_none());
    }
    let data = physical_range::new(backing.base, page_size);
    assert!(location::checked(top - 4, [top - page_size, top], writable, data).is_some());
}

#[test]
fn location_requires_user_writable_nonexecutable_data() {
    for bits in 0..8 {
        let permissions = page_permissions {
            user: bits & 1 != 0,
            writable: bits & 2 != 0,
            executable: bits & 4 != 0,
        };
        assert_eq!(
            location::checked(word_address, bounds, permissions, backing).is_some(),
            permissions == writable,
        );
    }
    for data in [
        physical_range::new(0, backing.length),
        physical_range::new(backing.base, 0),
        physical_range::new(backing.base, backing.length - page_size),
        physical_range::new(backing.base, backing.length + page_size),
        physical_range::new(backing.base + 1, backing.length),
        physical_range::new(u64::MAX - (page_size - 1), backing.length),
    ] {
        assert!(location::checked(word_address, bounds, writable, data).is_none());
    }
}

#[test]
fn rejected_stages_and_completions_preserve_the_only_pending_proposal() {
    let current = observed();
    let mut state = registration::default();
    assert!(!state.stage(sample { word: 0, ..current }, word_address, 0));
    assert!(state.prepare(current, 1).is_none());
    assert!(state.successor(next(current), true).is_none());
    for (address, result) in [
        (0x1_0000_0000, 1),
        (word_address + 4, 1),
        (word_address, 2),
        (word_address, (1 << 32) | 1),
    ] {
        assert!(!state.stage(current, address, result));
        assert!(matches!(state, registration::empty));
    }
    assert!(state.stage(current, word_address, 1));
    assert!(!state.stage(current, word_address, 1));
    assert!(state.successor(next(current), true).is_none());
    for wrong in [0, 2, (1 << 32) | 1] {
        assert!(state.prepare(current, wrong).is_none());
    }
    assert!(matches!(state, registration::staged(saved) if saved == current));
    let mut active = state.prepare(current, 1).unwrap();
    assert!(matches!(active, registration::active { .. }));
    assert!(!active.stage(current, word_address, 1));
    assert!(active.prepare(current, 1).is_none());
}

#[test]
fn each_recheck_binds_the_same_generation_root_fs_word_and_backing() {
    let current = observed();
    let pending = staged(current);
    let active = pending.prepare(current, 1).unwrap();
    let reject = |change: fn(&mut sample)| {
        let mut changed = current;
        change(&mut changed);
        // Even a matching new result cannot authorize a changed word.
        assert!(pending.prepare(changed, u64::from(changed.word)).is_none());
        for retire in [false, true] {
            assert!(active.successor(next(changed), retire).is_none());
        }
    };
    reject(|s| s.caller = owner(0, 2));
    reject(|s| s.veil = owner(2, 2));
    reject(|s| s.caller = task_identity::new(s.caller.task(), s.veil.circle()));
    reject(|s| s.veil = task_identity::new(s.veil.task(), s.caller.circle()));
    reject(|s| s.incarnation += 1);
    reject(|s| s.root += page_size);
    reject(|s| s.fs += 8);
    reject(|s| s.location.address += 4);
    reject(|s| s.location.region[0] += page_size);
    reject(|s| s.location.region[1] -= page_size);
    reject(|s| s.location.physical += page_size);
    reject(|s| s.word += 1);
    for i in 0..4 {
        let mut changed = current;
        changed.correlation[i] ^= 1;
        assert!(pending.prepare(changed, 1).is_none());
    }
    assert!(pending.prepare(current, 1).is_some());
    assert!(active.successor(next(current), true).is_some());
}

#[test]
fn successor_requires_the_exact_next_ticket_pair_each_time() {
    let current = observed();
    let active = staged(current).prepare(current, 1).unwrap();
    let first = next(current);
    let second = next(first);
    for pair in [
        [4, 0, 11, 12],
        [5, 1, 11, 12],
        current.correlation,
        [5, 0, 10, 11],
        [5, 0, 11, 13],
        [5, 0, 12, 11],
        second.correlation,
    ] {
        let wrong = sample {
            correlation: pair,
            ..current
        };
        for retire in [false, true] {
            assert!(active.successor(wrong, retire).is_none());
        }
    }
    let advanced = active.successor(first, false).unwrap();
    assert!(advanced.successor(first, true).is_none());
    assert!(advanced.successor(next(second), true).is_none());
    assert!(advanced.successor(second, true).is_some());
}

#[test]
fn successor_rejects_malformed_and_wrapping_ticket_pairs() {
    for (previous, following) in [
        ([5, 0, 8, 10], [5, 0, 11, 12]),
        ([5, 0, u64::MAX - 1, u64::MAX], [5, 0, 0, 1]),
        ([5, 0, u64::MAX - 2, u64::MAX - 1], [5, 0, u64::MAX, 0]),
    ] {
        let current = sample {
            correlation: previous,
            ..observed()
        };
        let active = staged(current).prepare(current, 1).unwrap();
        let wrapped = sample {
            correlation: following,
            ..current
        };
        assert!(active.successor(wrapped, true).is_none());
    }
}

#[test]
fn either_held_boundary_retires_once_and_keeps_only_the_word_receipt() {
    let current = observed();
    let active = staged(current).prepare(current, 1).unwrap();
    let first = next(current);
    let advanced = active.successor(first, false).unwrap();
    for (state, terminal) in [(active, first), (advanced, next(first))] {
        let mut retired = state.successor(terminal, true).unwrap();
        let registration::retired(proof) = &retired else {
            panic!("missing retirement receipt");
        };
        assert_eq!(proof.address, word_address);
        assert_eq!(proof.region, bounds);
        assert_eq!((proof.before, proof.at_commit, proof.retired), (1, 1, 1));
        assert!(!retired.stage(current, word_address, 1));
        assert!(retired.prepare(current, 1).is_none());
        assert!(retired.successor(next(terminal), true).is_none());
    }
}
