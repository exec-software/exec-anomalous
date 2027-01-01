//! A register image plus independent lease, resource and seal state. No I/O.
use super::super::{bridge, fixture::*, proposal};
use super::*;

const ctrl: usize = 0x148 / 4;

pub(in super::super) struct registers {
    words: [u32; ctrl + 3],
    live: ownership,
    pending: Option<authorization>,
    count: usize,
    lose: usize,
    ignore: usize,
    contradict: usize,
    fail_drain_after: usize,
    retire_after: usize,
    unstable: bool,
}

impl registers {
    fn new(lease: authorization) -> Self {
        let mut words = [0; ctrl + 3];
        words[0] = function.identity;
        words[1] = 0xa510_0402; // Include write-one-to-clear status bits.
        words[2] = function.class_revision;
        words[3] = u32::from(function.header) << 16;
        words[4] = lease.request.original.base as u32 | bar_flags;
        words[5] = (lease.request.original.base >> 32) as u32;
        words[6] = 0x9000_000c;
        words[8] = 0x1001;
        words[9] = 0xa030_0000;
        words[11] = function.subsystem;
        words[13] = 0x40;
        words[16] = 0x0002_0010;
        words[64] = 0x1401_0001;
        words[ctrl - 2] = 0x0001_0015;
        words[ctrl - 1] = function.sizes << 4;
        words[ctrl] = 0x0840;
        words[ctrl + 1] = 0x1fe << 4;
        words[ctrl + 2] = 0x802; // Independently resizable 256 MiB BAR2.
        Self {
            words,
            live: ownership {
                lease,
                guards: required,
                assigned: lease.request.original,
                sealed: None,
            },
            pending: Some(lease),
            count: 0,
            lose: usize::MAX,
            ignore: usize::MAX,
            contradict: usize::MAX,
            fail_drain_after: usize::MAX,
            retire_after: usize::MAX,
            unstable: false,
        }
    }
}

impl endpoint for registers {
    fn take(&mut self) -> Option<authorization> {
        self.pending.take()
    }
    fn drain(&mut self) -> Option<ownership> {
        if self.count == self.retire_after {
            self.live.lease.request.function.generation += 1;
        }
        (self.count != self.fail_drain_after).then_some(self.live)
    }
    fn read(&mut self, requester: u16, offset: u16) -> Option<u32> {
        if requester != function.requester || offset & 3 != 0 {
            return None;
        }
        let index = usize::from(offset / 4);
        let word = *self.words.get(index)?;
        if self.unstable && index == ctrl {
            self.words[index] ^= 1 << 8;
        }
        Some(word)
    }
    fn compare(&mut self, state: snapshot, change: effect) -> bool {
        if state.owner.sealed.is_some()
            || self.count >= 16
            || inspect(self, state.owner.lease) != Some(state)
        {
            return false;
        }
        let expected = state.live;
        self.count += 1;
        if self.ignore == self.count {
            return true;
        }
        if !matches!(change, effect::command(_) | effect::seal(_))
            && expected.command != memory_disabled
        {
            return false;
        }
        match change {
            effect::command(v) if expected.command ^ v == 2 => {
                self.words[1] = self.words[1] & 0xffff_0000 | u32::from(v);
            }
            effect::bar_low(v) if v & 15 == bar_flags => self.words[4] = v,
            effect::bar_high(v) => self.words[5] = v,
            effect::size {
                control,
                before,
                after,
            } if control == state.map.control && (before ^ after) & !size_mask == 0 => {
                let Some(word) = self.words.get_mut(usize::from(control / 4)) else {
                    return false;
                };
                if *word != before {
                    return false;
                }
                *word = after;
            }
            effect::assign(region)
                if expected.hardware_base == region.base
                    && region.encoding(function.sizes) == Some(expected.programmed) =>
            {
                self.live.assigned = region;
            }
            effect::seal(region)
                if expected.command == memory_enabled && expected.assigned == region =>
            {
                self.live.sealed = Some(region);
            }
            _ => return false,
        }
        if self.count == self.contradict {
            self.words[5] ^= 1;
        }
        self.lose != self.count
    }
}

impl adapter<registers> {
    pub(in super::super) fn new(lease: authorization, failure: fault) -> Self {
        let mut image = registers::new(lease);
        match failure {
            fault::none => {}
            fault::lost_size => image.lose = 3,
            fault::missing_drain => image.fail_drain_after = 2,
        }
        Self::from_endpoint(image)
    }
    pub(in super::super) fn effects(&self) -> u8 {
        self.bus.count as u8
    }
    pub(in super::super) fn blocks_fresh(&self, ledger: &mut bridge<'_>) -> bool {
        let Some(approval) = self.bus.live.lease.request.approval.checked_add(1) else {
            return false;
        };
        let lease = authorization {
            request: proposal {
                approval,
                ..self.bus.live.lease.request
            },
            ..self.bus.live.lease
        };
        let mut fresh = Self::new(lease, fault::none);
        !ledger.begin(&mut fresh, lease.request) && fresh.bus.pending == Some(lease)
    }
}

#[cfg(test)]
mod checks {
    use super::super::super::outcome;
    use super::*;
    const committed: i32 = 0x52420001;
    const restored: i32 = 0x52420002;

    struct session {
        ledger: bridge<'static>,
        device: simulated,
    }

    impl session {
        fn new(lease: authorization) -> Self {
            Self {
                ledger: bridge::new(lease.parent, function, lease.request.original, &[]).unwrap(),
                device: simulated::new(lease, fault::none),
            }
        }
        fn begin(&mut self) -> bool {
            let p = self.device.bus.live.lease.request;
            self.ledger.begin(&mut self.device, p)
        }
        fn step(&mut self, id: i64) -> bool {
            self.ledger
                .step(&mut self.device, id, function.generation, request.approval)
        }
        fn steps(&mut self, ids: &[i64]) {
            for &id in ids {
                assert!(self.step(id), "action {id}");
            }
        }
        fn finish(&mut self, receipt: i32) -> outcome {
            self.ledger.finish(&mut self.device, receipt)
        }
    }

    #[test]
    fn typed_changes_preserve_status_sibling_descriptors_and_all_unowned_bits() {
        let mut s = session::new(grant);
        let mut expected = s.device.bus.words;
        expected[5] = 0x30;
        expected[ctrl] = 0x1040;
        assert!(s.begin());
        assert!(s.device.take_approval().is_none());
        s.steps(&[0, 1, 0, 2, 0, 3, 0, 7]);
        assert!(!s.ledger.available(original));
        assert_eq!(s.finish(committed), outcome::committed);
        assert_eq!(s.device.bus.words, expected);
        assert_eq!(s.device.bus.live.sealed, Some(target));
        assert_eq!(s.device.effects(), 6);
        assert!(s.ledger.available(original));
    }

    #[test]
    fn lost_size_and_assignment_results_are_reconciled_before_restoration() {
        for lost in 2..=4 {
            let mut s = session::new(grant);
            let before = s.device.bus.words;
            if lost == 3 {
                s.device = simulated::new(grant, fault::lost_size);
            } else {
                s.device.bus.lose = lost;
            }
            assert!(s.begin());
            s.steps(&[0, 1, 0]);
            assert!(!s.step(2));
            assert_eq!(s.device.bus.count, lost);
            s.steps(&[0, 5, 0, 6, 0, 8]);
            assert_eq!(s.finish(restored), outcome::restored);
            assert_eq!(s.device.bus.words, before);
            assert_eq!(s.device.bus.live.sealed, Some(original));
            assert!(s.ledger.available(target));
            if lost == 3 {
                assert_eq!(s.device.effects(), 7);
            }
        }
    }

    #[test]
    fn restored_geometry_needs_both_the_matching_receipt_and_a_live_seal() {
        for fault_case in 0..7 {
            let mut s = session::new(grant);
            s.device = simulated::new(grant, fault::lost_size);
            assert!(s.begin());
            s.steps(&[0, 1, 0]);
            assert!(!s.step(2));
            s.steps(&[0, 5, 0, 6, 0, 8]);
            let sealed = s.device.bus.live;
            assert_eq!(sealed.sealed, Some(original));
            assert_eq!(sealed.assigned, original);
            assert!(!s.ledger.available(target));

            let mut receipt = restored;
            match fault_case {
                0 => receipt = committed,
                1 => receipt = 0,
                2 => s.device.bus.live.sealed = None,
                3 => s.device.bus.live.sealed = Some(target),
                4 => s.device.bus.live.lease.request.function.generation += 1,
                5 => s.device.bus.live.assigned = target,
                _ => s.device.bus.live.guards ^= 1,
            }
            assert_eq!(s.finish(receipt), outcome::quarantined);
            // Neither a subsequent good sample nor a replay can reconcile
            // the lost result. A new approval must remain unconsumed.
            s.device.bus.live = sealed;
            assert_eq!(s.finish(restored), outcome::quarantined);
            assert!(!s.ledger.available(original));
            assert!(!s.ledger.available(target));
            assert!(s.device.blocks_fresh(&mut s.ledger));
            assert_eq!(s.device.effects(), 7);
        }
    }

    #[test]
    fn in_place_rollback_releases_only_the_extension_after_verified_restoration() {
        let mut lease = grant;
        lease.request.target.base = original.base;
        let extension = span {
            base: original.base + original.bytes,
            bytes: lease.request.target.bytes - original.bytes,
        };
        for receipt in [restored, committed] {
            let mut s = session::new(lease);
            let before = s.device.bus.words;
            s.device.bus.lose = 2; // No address change precedes the size write.
            assert!(s.ledger.available(extension));
            assert!(s.begin());
            assert!(!s.ledger.available(extension));
            s.steps(&[0, 1, 0]);
            assert!(!s.step(2));
            s.steps(&[0, 5, 0, 6, 0, 8]);
            assert_eq!(s.device.bus.words, before);
            assert!(!s.ledger.available(extension));
            if receipt == restored {
                assert_eq!(s.finish(receipt), outcome::restored);
                assert!(s.ledger.available(extension));
            } else {
                assert_eq!(s.finish(receipt), outcome::quarantined);
                assert!(!s.ledger.available(extension));
                assert!(s.device.blocks_fresh(&mut s.ledger));
            }
            assert!(!s.ledger.available(original));
        }
    }

    #[test]
    fn known_unchanged_register_stops_progress_even_on_an_acknowledgement() {
        let mut s = session::new(grant);
        s.device.bus.ignore = 2;
        assert!(s.begin());
        s.steps(&[0, 1, 0]);
        assert!(!s.step(2));
        assert_eq!(s.device.bus.count, 2);
        s.steps(&[0, 6, 0, 8]);
        assert_eq!(s.finish(restored), outcome::restored);
    }

    #[test]
    fn a_contradictory_readback_cannot_be_erased_by_a_later_good_sample() {
        let mut s = session::new(grant);
        s.device.bus.contradict = 2;
        assert!(s.begin());
        s.steps(&[0, 1, 0]);
        assert!(!s.step(2));
        assert_eq!(s.device.bus.words[5], 0x31);
        s.device.bus.words[5] = 0x30;
        assert!(!s.step(0));
        assert_eq!(s.device.effects(), 2);
        assert_eq!(s.finish(restored), outcome::quarantined);
        assert!(s.device.blocks_fresh(&mut s.ledger));
    }

    #[test]
    fn lost_seal_or_drain_cannot_release_either_span() {
        for fault in 0..3 {
            let mut s = session::new(grant);
            match fault {
                0 => s.device.bus.lose = 6,
                1 => s.device = simulated::new(grant, fault::missing_drain),
                _ => s.device.bus.retire_after = 2,
            }
            assert!(s.begin());
            s.steps(&[0, 1, 0]);
            if fault == 0 {
                s.steps(&[2, 0, 3, 0]);
                assert!(!s.step(7));
            } else {
                assert!(!s.step(2));
                assert_eq!(s.device.bus.count, 2);
                assert!(!s.step(0));
            }
            assert_eq!(s.finish(committed), outcome::quarantined);
            assert!(!s.ledger.available(original));
            assert!(!s.ledger.available(target));
            assert!(s.device.blocks_fresh(&mut s.ledger));
        }
    }

    #[test]
    fn relocation_writes_both_halves_but_a_torn_address_cannot_be_enabled() {
        let mut lease = grant;
        lease.request.original.base += original.bytes;
        for lose in [false, true] {
            let mut s = session::new(lease);
            if lose {
                s.device.bus.lose = 2;
            }
            assert!(s.begin());
            s.steps(&[0, 1, 0]);
            if lose {
                assert!(!s.step(2));
                assert!(!s.step(0));
                assert_eq!(s.finish(restored), outcome::quarantined);
                assert!(s.device.blocks_fresh(&mut s.ledger));
                assert_eq!(s.device.effects(), 2);
                assert_eq!(s.device.bus.words[1] as u16, memory_disabled);
            } else {
                s.steps(&[2, 0, 3, 0, 7]);
                assert_eq!(s.finish(committed), outcome::committed);
                assert_eq!(s.device.bus.words[4], bar_flags);
                assert_eq!(s.device.effects(), 7);
            }
        }
    }

    #[test]
    fn in_place_growth_finds_bar0_after_bar2_without_changing_bar2() {
        let mut lease = grant;
        lease.request.target.base = original.base;
        let mut s = session::new(lease);
        let words = &mut s.device.bus.words;
        words.swap(ctrl - 1, ctrl + 1);
        words[ctrl] = 0x842;
        words[ctrl + 2] = 0x800;
        let mut expected = *words;
        expected[ctrl + 2] = 0x1000;
        assert!(s.begin());
        s.steps(&[0, 1, 0, 2, 0, 3, 0, 7]);
        assert_eq!(s.finish(committed), outcome::committed);
        assert_eq!(s.device.bus.words, expected);
        assert_eq!(s.device.effects(), 5);
    }

    #[test]
    fn lost_enable_requires_disable_before_rollback_and_loss_during_recovery_stays_fenced() {
        for lose in [0, 6, 7, 8, 9, 10, 11] {
            let mut s = session::new(grant);
            let before = s.device.bus.words;
            s.device.bus.lose = 5;
            assert!(s.begin());
            s.steps(&[0, 1, 0, 2, 0]);
            assert!(!s.step(3));
            s.device.bus.lose = lose;
            for id in [0, 4, 0, 5, 0, 6, 0, 8] {
                if !s.step(id) {
                    break;
                }
            }
            if lose == 0 {
                assert_eq!(s.finish(restored), outcome::restored);
                assert_eq!(s.device.bus.words, before);
                assert_eq!(s.device.effects(), 11);
            } else {
                assert_eq!(s.device.bus.count, lose);
                assert_eq!(s.finish(restored), outcome::quarantined);
                assert!(s.device.blocks_fresh(&mut s.ledger));
            }
        }
    }

    #[test]
    fn malformed_capabilities_device_drift_and_sibling_overlap_never_admit() {
        for (index, bad) in [
            (0, u32::MAX),
            (1, 0x0010_0406),
            (1, 0x402),
            (2, 0x0380_00d2),
            (3, 0),
            (4, 4),
            (5, 0x10_0000),
            (11, 0),
            (13, 0x41),
            (16, 0x0002_4010), // Self-referential link on a v2 endpoint.
            (16, 0x11),
            (16, 0x0000_0010), // Unspecified PCIe version.
            (16, 0x0001_0010), // Unsupported v1 endpoint.
            (16, 0x0042_0010), // v2 root port.
            (64, 0x1001_0001),
            (64, 0x1401_0015),
            (64, 0xffc1_0001),
            (ctrl - 2, 0x0002_0015),
            (ctrl - 2, 0x14c1_0015),
            (ctrl - 1, 0xff00 << 4),
            (ctrl - 1, function.sizes << 4 | 1),
            (ctrl, 0x800),
            (ctrl, 0x841),
            (ctrl, 0x848),
            (ctrl, 0x1740),
            (ctrl + 2, 0x800),
            (ctrl + 2, 0x822),
            (6, 0x9000_0004),
            (7, 0x30), // BAR2 inside target.
        ] {
            let mut s = session::new(grant);
            s.device.bus.words[index] = bad;
            assert!(!s.begin(), "word {index} = {bad:#x}");
            assert!(s.device.bus.pending.is_none());
            assert_eq!(s.device.effects(), 0);
        }
    }

    #[test]
    fn a_new_guard_assignment_or_layout_retires_the_lease_before_the_first_write() {
        for drift in 0..8 {
            let mut s = session::new(grant);
            assert!(s.begin());
            s.steps(&[0]);
            let image = &mut s.device.bus;
            match drift {
                0 => image.live.guards ^= 1,
                1 => image.live.lease.parent.bytes /= 2,
                2 => image.live.assigned = target,
                3 => image.words[8] ^= 4,
                4 => image.words[ctrl + 1] ^= 0x10,
                5 => image.words[64] ^= 2,
                6 => image.words[16] ^= 1 << 25, // Same version and type, changed header.
                _ => image.unstable = true,
            }
            assert!(!s.step(1));
            assert_eq!(s.device.effects(), 0);
            assert_eq!(s.finish(committed), outcome::quarantined);
        }
    }

    #[test]
    fn endpoint_rechecks_the_register_image_even_for_a_command_only_change() {
        let mut image = registers::new(grant);
        let snap = inspect(&mut image, grant).unwrap();
        image.words[9] ^= 0x1000;
        assert!(!image.compare(snap, effect::command(memory_disabled)));
        assert_eq!(image.count, 0);
        assert_eq!(image.words[1] as u16, memory_enabled);
    }
}
