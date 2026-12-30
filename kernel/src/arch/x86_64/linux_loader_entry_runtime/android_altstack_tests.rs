use super::*;
use crate::identity::{circle_id, task_id};

const address: u64 = 0x7fff_0000_e930;
const span: [u64; 2] = [0x1_8000_4000, 32768];
const guard: [u64; 4] = [10, 0, 25, 26];
const ticket: [u64; 4] = [10, 0, 27, 28];
const next: [u64; 4] = [10, 0, 29, 30];

fn task(index: usize, generation: u64) -> task_identity {
    task_identity::new(
        task_id::try_from_parts(index, generation).unwrap(),
        circle_id::try_from_parts(index, 1).unwrap(),
    )
}

fn thread() -> owner {
    owner {
        caller: task(0, 1),
        veil: task(2, 1),
        incarnation: 10,
        root: 0x30_0000,
        fs: 0x7fff_0000_fe28,
        span,
    }
}

fn descriptor() -> [u8; width] {
    let mut bytes = [0; width];
    bytes[..8].copy_from_slice(&span[0].to_le_bytes());
    bytes[16..].copy_from_slice(&span[1].to_le_bytes());
    bytes
}

#[test]
fn source_must_follow_the_return_address_inside_the_original_stack() {
    let rsp = address - 8;
    let end = address + width as u64;
    assert!(source([rsp, end], rsp, address));
    assert!(!source([rsp, end - 1], rsp, address));
    assert!(!source([rsp + 1, end], rsp, address));
    assert!(!source([rsp, end], rsp - 1, address));
    assert!(!source([rsp, end], rsp, rsp));
    assert!(!source([rsp, end + 1], rsp + 1, address + 1));
    assert!(!source([end, rsp], rsp, address));
    assert!(!source([rsp, u64::MAX], u64::MAX - 7, 0));
}

#[test]
fn live_span_and_zero_flags_are_required_at_delivery_and_commit() {
    let t = thread();
    let start = registration::empty;
    let observed = start.deliver(t, guard, ticket, &descriptor()).unwrap();
    let refused = observed.refuse(t, ticket, 1).unwrap();
    for bit in 0..width * 8 {
        let mut changed = descriptor();
        changed[bit / 8] ^= 1 << (bit % 8);
        let padding = (12..16).contains(&(bit / 8));
        assert_eq!(start.deliver(t, guard, ticket, &changed).is_some(), padding);
        assert_eq!(refused.prepare(t, ticket, &changed, 0).is_some(), padding);
    }
}

#[test]
fn registration_is_single_use_and_retires_without_thread_or_ticket() {
    let t = thread();
    let start = registration::empty;
    let delivered = start.deliver(t, guard, ticket, &descriptor()).unwrap();
    let refused = delivered.refuse(t, ticket, 1).unwrap();
    let active = refused.prepare(t, ticket, &descriptor(), 0).unwrap();
    let retired = active.retire(t, next, span).unwrap();
    assert_eq!(retired, registration::retired(span));
    for state in [start, delivered, refused, active, retired] {
        assert_eq!(
            state.deliver(t, guard, ticket, &descriptor()).is_some(),
            state == start
        );
        assert_eq!(state.refuse(t, ticket, 1).is_some(), state == delivered);
        assert_eq!(
            state.prepare(t, ticket, &descriptor(), 0).is_some(),
            state == refused
        );
        assert_eq!(state.retire(t, next, span).is_some(), state == active);
    }
    assert!(delivered.refuse(t, ticket, 0).is_none());
    assert!(refused.prepare(t, ticket, &descriptor(), 1).is_none());
    assert!(active.retire(t, next, [span[0] - 16384, 49152]).is_none());
}

#[test]
fn a_different_owner_range_or_call_cannot_consume_the_binding() {
    let t = thread();
    let delivered = registration::empty
        .deliver(t, guard, ticket, &descriptor())
        .unwrap();
    let refused = delivered.refuse(t, ticket, 1).unwrap();
    let active = refused.prepare(t, ticket, &descriptor(), 0).unwrap();
    let named = active.advance(t, next, span).unwrap();
    let held = [10, 0, 31, 32];
    assert_eq!(
        named.retire(t, held, span),
        Some(registration::retired(span))
    );
    assert!(named.retire(t, next, span).is_none());
    assert!(named.retire(t, held, [span[0] - 16384, 49152]).is_none());
    assert!(named.retire(t, [10, 0, 33, 34], span).is_none());
    for other in [
        owner {
            caller: task(0, 2),
            ..t
        },
        owner {
            veil: task(2, 2),
            ..t
        },
        owner {
            incarnation: 11,
            ..t
        },
        owner {
            root: t.root + 4096,
            ..t
        },
        owner { fs: t.fs + 8, ..t },
        owner {
            span: [span[0] - 4096, span[1]],
            ..t
        },
        owner {
            span: [span[0], span[1] - 1],
            ..t
        },
    ] {
        assert!(delivered.refuse(other, ticket, 1).is_none());
        assert!(refused.prepare(other, ticket, &descriptor(), 0).is_none());
        assert!(active.retire(other, next, span).is_none());
        assert!(active.advance(other, next, span).is_none());
        assert!(named.retire(other, held, span).is_none());
    }
    for i in 0..4 {
        let mut different = ticket;
        different[i] += 1;
        assert!(
            registration::empty
                .deliver(t, guard, different, &descriptor())
                .is_none()
        );
        assert!(delivered.refuse(t, different, 1).is_none());
        assert!(refused.prepare(t, different, &descriptor(), 0).is_none());
        let mut stale = next;
        stale[i] ^= 2;
        assert!(active.retire(t, stale, span).is_none());
    }
    for other in [guard, ticket, [10, 0, 31, 32]] {
        assert!(active.retire(t, other, span).is_none());
    }
}
