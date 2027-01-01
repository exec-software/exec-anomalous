use super::{fixture::*, *};

fn ready() -> (bridge<'static>, bus) {
    let mut ledger = bridge::new(window, function, original, &[]).unwrap();
    let mut device = bus::new(None);
    assert!(ledger.begin(&mut device, request));
    assert!(!ledger.available(original));
    assert!(!ledger.available(target));
    (ledger, device)
}
fn advance(ledger: &mut bridge<'_>, device: &mut bus, ids: &[i64]) {
    for &id in ids {
        assert!(ledger.step(device, id, 207, 91), "step {id}");
    }
}

#[test]
fn only_the_reference_display_and_a_coherent_parent_map_qualify() {
    for wrong in [
        binding {
            identity: 0x1111_1234,
            ..function
        },
        binding {
            class_revision: 0x0380_00d2,
            ..function
        },
        binding {
            subsystem: 0,
            ..function
        },
        binding {
            header: 1,
            ..function
        },
        binding {
            parent_id: 0,
            ..function
        },
        binding {
            generation: 0,
            ..function
        },
        binding {
            incarnation: 0,
            ..function
        },
        binding {
            sizes: 1 << 16,
            ..function
        },
        binding {
            sizes: 0x1001_ff00,
            ..function
        },
    ] {
        assert!(bridge::new(window, wrong, original, &[]).is_none());
    }
    for invalid in [
        original,
        span { base: 0, bytes: 1 },
        span {
            base: target.base,
            bytes: 0,
        },
        span {
            base: u64::MAX,
            bytes: 2,
        },
        span {
            base: physical_limit,
            bytes: mib,
        },
    ] {
        assert!(bridge::new(window, function, original, &[invalid]).is_none());
    }
    assert!(bridge::new(window, function, original, &[target, target]).is_none());
    assert!(bridge::new(window, function, original, &[target; 257]).is_none());
    let occupied = [span {
        base: target.base + target.bytes - 1,
        bytes: 1,
    }];
    let mut ledger = bridge::new(window, function, original, &occupied).unwrap();
    let mut device = bus::new(None);
    assert!(!ledger.begin(&mut device, request));
    assert_eq!(device.effects, 0);
    assert!(!ledger.available(target));
}

#[test]
fn geometry_must_be_authorized_and_the_smallest_supported_growth() {
    for invalid in [
        proposal {
            required_bytes: original.bytes,
            ..request
        },
        proposal {
            required_bytes: target.bytes + 1,
            ..request
        },
        proposal {
            required_bytes: original.bytes + 1,
            ..request
        },
        proposal {
            target: span {
                base: target.base + mib,
                ..target
            },
            ..request
        },
        proposal {
            target: span {
                base: 0x40_0000_0000,
                ..target
            },
            ..request
        },
        proposal {
            original: target,
            ..request
        },
        proposal {
            approval: 0,
            ..request
        },
    ] {
        let mut ledger = bridge::new(window, function, original, &[]).unwrap();
        let mut device = bus::new(None);
        device.pending = Some(authorization {
            request: invalid,
            ..grant
        });
        assert!(!ledger.begin(&mut device, invalid));
        assert_eq!(device.effects, 0);
    }
    // Growth at the current base is legal if the entire larger span is free.
    let grow = proposal {
        target: span {
            base: original.base,
            ..target
        },
        ..request
    };
    let mut ledger = bridge::new(window, function, original, &[]).unwrap();
    let mut device = bus::new(None);
    assert!(!ledger.begin(&mut device, grow)); // exact approval was for relocation
    device.pending = Some(authorization {
        request: grow,
        ..grant
    });
    assert!(!ledger.begin(&mut device, grow)); // already burned
    let again = proposal {
        approval: 92,
        ..grow
    };
    device.pending = Some(authorization {
        request: again,
        ..grant
    });
    assert!(ledger.begin(&mut device, again));
    assert!(!ledger.available(grow.target));
    assert_eq!(ledger.finish(&mut device, 0x52420003), outcome::refused);
    assert!(ledger.available(target));
}

#[test]
fn device_guards_are_independent_from_bridge_pins() {
    for bit in 0..13 {
        let mut ledger = bridge::new(window, function, original, &[]).unwrap();
        let mut device = bus::new(None);
        device.live.guards ^= 1 << bit;
        assert!(!ledger.begin(&mut device, request));
        assert!(ledger.available(target));
    }
    for changed in [
        observation {
            command: 0x406,
            ..initial
        },
        observation {
            prefetch64: false,
            ..initial
        },
        observation {
            hardware_base: target.base,
            ..initial
        },
        observation {
            programmed: 16,
            ..initial
        },
        observation {
            assigned: target,
            ..initial
        },
        observation {
            function: binding {
                requester: 12,
                ..function
            },
            ..initial
        },
    ] {
        let mut ledger = bridge::new(window, function, original, &[]).unwrap();
        let mut device = bus::new(None);
        device.live = changed;
        assert!(!ledger.begin(&mut device, request));
    }
}

#[test]
fn immutable_words_and_single_use_readback_match_the_ny_contract() {
    let (mut ledger, mut device) = ready();
    let words = [
        0x15861002,
        0x0402,
        0x038000d1,
        0x00800000,
        0x8d01103c,
        1,
        0,
        0x1ff00,
        8,
        0x10000000,
        1,
        0x900000000,
        0x1000000000,
        0x3000000000,
        0x2000000000,
        0x2000000000,
        0x2000000000,
        0x2000000000,
        37,
        207,
        0xfff,
        91,
    ];
    for (i, word) in words.into_iter().enumerate() {
        assert_eq!(ledger.word(0, i as i64), Some(word));
    }
    assert_eq!(ledger.word(1, 1), None);
    for (source, index) in [(0, -1), (0, 22), (2, 0)] {
        assert_eq!(ledger.word(source, index), None);
    }
    advance(&mut ledger, &mut device, &[0, 1, 0, 2]);
    assert_eq!(ledger.word(1, 1), None);
    advance(&mut ledger, &mut device, &[0]);
    assert_eq!(ledger.word(0, 8), Some(8));
    assert_eq!(ledger.word(1, 8), Some(16));
    assert_eq!(ledger.word(1, 1), Some(0x400));
    advance(&mut ledger, &mut device, &[3, 0, 7]);
    assert_eq!(ledger.finish(&mut device, 0x52420001), outcome::committed);
    assert!(ledger.available(original));
    assert!(!ledger.available(target));
    assert_eq!(ledger.finish(&mut device, 0x52420001), outcome::refused);
    assert!(!ledger.begin(&mut device, request));
}

#[test]
fn stale_or_missing_observations_never_authorize_an_effect() {
    for (id, generation, approval) in [
        (1, 206, 91),
        (1, 207, 90),
        (0, 207, 91),
        (3, 207, 91),
        (9, 207, 91),
    ] {
        let (mut ledger, mut device) = ready();
        advance(&mut ledger, &mut device, &[0]);
        assert!(!ledger.step(&mut device, id, generation, approval));
        assert_eq!(ledger.word(1, 8), None);
        assert_eq!(device.effects, 0);
        assert_eq!(ledger.finish(&mut device, 0x52420003), outcome::quarantined);
    }
    let (mut ledger, mut device) = ready();
    assert!(!ledger.step(&mut device, 1, 207, 91));
    assert_eq!(device.effects, 0);
    for revoked in [true, false] {
        let (mut ledger, mut device) = ready();
        advance(&mut ledger, &mut device, &[0]);
        if revoked {
            device.current = None;
        } else {
            device.live.function.generation += 1;
        }
        assert!(!ledger.step(&mut device, 1, 207, 91));
        assert_eq!(device.effects, 0);
    }
}

#[test]
fn lost_forward_result_never_permits_a_later_commit() {
    for (mutations, lost, forward) in [
        (&[0][..], action::disable_original, 2),
        (&[0, 1, 0], action::apply_target, 3),
        (&[0, 1, 0, 2, 0], action::enable_target, 7),
    ] {
        let (mut ledger, mut device) = ready();
        advance(&mut ledger, &mut device, mutations);
        device.lost = Some(lost);
        assert!(!ledger.step(&mut device, mutations.len() as i64 / 2 + 1, 207, 91));
        advance(&mut ledger, &mut device, &[0]);
        assert!(!ledger.step(&mut device, forward, 207, 91));
        assert_eq!(ledger.finish(&mut device, 0x52420001), outcome::quarantined);
        assert!(!ledger.available(original));
        assert!(!ledger.available(target));
    }
}

#[test]
fn only_apply_can_recover_partial_geometry() {
    let (mut ledger, mut device) = ready();
    device.partial = true;
    advance(&mut ledger, &mut device, &[0, 1, 0, 2, 0, 5, 0, 6, 0, 8]);
    assert_eq!(ledger.finish(&mut device, 0x52420002), outcome::restored);
    assert_eq!(device.live, initial);
    assert!(ledger.available(target));
    for disable in [false, true] {
        let (mut ledger, mut device) = ready();
        advance(&mut ledger, &mut device, &[0, 1, 0, 2, 0, 3]);
        if disable {
            advance(&mut ledger, &mut device, &[0, 4]);
        }
        device.live.command = memory_disabled;
        device.live.assigned = original;
        assert!(!ledger.step(&mut device, 0, 207, 91));
        assert!(!ledger.step(&mut device, 5, 207, 91));
        assert_eq!(ledger.finish(&mut device, 0x52420002), outcome::quarantined);
    }
}

#[test]
fn an_unverified_terminal_result_retains_both_endpoints() {
    for fault in 0..5 {
        let (mut ledger, mut device) = ready();
        advance(&mut ledger, &mut device, &[0, 1, 0, 2, 0, 3, 0]);
        if fault == 0 {
            device.lost = Some(action::seal_target);
        }
        assert_eq!(ledger.step(&mut device, 7, 207, 91), fault != 0);
        if fault == 1 {
            device.live.function.incarnation += 1;
        }
        if fault == 2 {
            device.current = None;
        }
        let result = match fault {
            3 => 0x52420002,
            4 => 0,
            _ => 0x52420001,
        };
        assert_eq!(ledger.finish(&mut device, result), outcome::quarantined);
        assert_eq!(ledger.finish(&mut device, 0x52420001), outcome::quarantined);
        assert!(!ledger.available(original));
        assert!(!ledger.available(target));
        assert!(blocks_fresh(&mut ledger, &mut device));
    }
}
