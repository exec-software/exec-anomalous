use super::*;
use crate::arch::x86_64::acpi::interrupt_override;
use core::cell::{Cell, RefCell};

#[derive(Default)]
struct controller {
    slot: Cell<u32>,
    words: RefCell<[u32; 32]>,
    fail: Cell<Option<u32>>,
    writes: Cell<u32>,
}

impl controller {
    fn build() -> Self {
        let io = Self::default();
        io.slot.set(9);
        io.words.borrow_mut()[1] = 0x17_0020;
        io.words.borrow_mut()[0x14] = masked;
        io
    }
}

impl registers for controller {
    fn read(&self, offset: usize) -> u32 {
        match offset {
            selector => self.slot.get(),
            window => self.words.borrow()[self.slot.get() as usize],
            _ => panic!("unexpected IO offset"),
        }
    }
    fn write(&self, offset: usize, value: u32) {
        if offset == selector {
            self.slot.set(value);
            return;
        }
        assert_eq!(offset, window);
        let n = self.slot.get();
        self.writes.set(self.writes.get() + 1);
        if self.fail.get() != Some(n) {
            self.words.borrow_mut()[n as usize] = value;
        }
    }
}

struct bsp;
impl registers for bsp {
    fn read(&self, offset: usize) -> u32 {
        match offset {
            local_id => 3 << 24,
            local_version => 0x50014,
            _ => panic!("unexpected LAPIC offset"),
        }
    }
    fn write(&self, _: usize, _: u32) {
        panic!("discovery wrote the LAPIC")
    }
}

fn firmware() -> interrupt_topology {
    let mut t = interrupt_topology::empty();
    t.ioapic_count = 1;
    t.overrides[0] = interrupt_override {
        source: 0,
        interrupt: 2,
        flags: 0,
    };
    t.override_count = 1;
    t
}

#[test]
fn hardware_version_and_isa_defaults_come_from_separate_sources() {
    let io = controller::build();
    let d = selected(&io, || describe(&firmware(), &bsp, &io)).unwrap();
    assert_eq!(
        d.controller,
        identity {
            id: 0,
            local_id: 3,
            local_version: 0x50014,
            version: 32,
            pins: 24
        }
    );
    assert_eq!(
        (d.timer.gsi, d.timer.pin, d.timer.word()),
        (2, 2, masked | 32)
    );
    assert_eq!((d.keyboard.gsi, d.keyboard.word()), (1, masked | 33));
    assert_eq!((io.slot.get(), io.writes.get()), (9, 0));
}

#[test]
fn selection_is_restored_on_failed_identity() {
    let io = controller::build();
    for invalid in [1 << 24, u32::MAX, 0x0000_0001] {
        io.words.borrow_mut()[0] = invalid;
        assert_eq!(
            selected(&io, || describe(&firmware(), &bsp, &io)),
            Err("identity_mismatch")
        );
        assert_eq!(io.slot.get(), 9);
    }
}

#[test]
fn reported_pin_count_controls_the_selector_range() {
    let io = controller::build();
    for invalid in [0, 0x780020, 0x10020, u32::MAX] {
        io.words.borrow_mut()[1] = invalid;
        assert!(describe(&firmware(), &bsp, &io).is_err());
    }
    let mut t = firmware();
    t.ioapics[0].interrupt_base = 24;
    t.overrides[0].interrupt = 27;
    assert_eq!(legacy(&t, 0, 32, 4).unwrap().pin, 3);
    assert!(legacy(&t, 0, 32, 3).is_err());
    assert!(legacy(&t, 1, 33, 4).is_err());
}

#[test]
fn polarity_and_trigger_are_not_single_bit_flags() {
    let mut t = firmware();
    for flags in 0..32 {
        t.overrides[0].flags = flags;
        let r = legacy(&t, 0, 32, 24);
        if flags >= 16 || flags & 3 == 2 || flags & 12 == 8 {
            assert_eq!(r, Err("reserved_flags"));
            continue;
        }
        let r = r.unwrap();
        assert_eq!(r.word() & (1 << 13) != 0, flags & 3 == 3);
        assert_eq!(r.word() & (1 << 15) != 0, flags & 12 == 12);
    }
}

#[test]
fn partial_or_ambiguous_topologies_never_invent_a_vector() {
    let mut t = firmware();
    let io = controller::build();
    for vector in [0, 31, 255, 256] {
        assert!(legacy(&t, 0, vector, 24).is_err());
    }
    t.truncated = true;
    assert!(describe(&t, &bsp, &io).is_err());
    t.truncated = false;
    t.overrides[0].interrupt = 1;
    assert_eq!(describe(&t, &bsp, &io), Err("pin_alias"));
    t.override_count = 2;
    assert_eq!(describe(&t, &bsp, &io), Err("unsupported_topology"));
    t.override_count = 255;
    assert_eq!(describe(&t, &bsp, &io), Err("overrides"));
}

#[test]
fn stage_only_acquires_inert_pins_and_retires_both_halves() {
    let io = controller::build();
    let r = legacy(&firmware(), 0, 37, 24).unwrap();
    assert_eq!(r.index(), 0x14);
    stage(&io, r, 3).unwrap();
    assert_eq!(&io.words.borrow()[0x14..=0x15], &[masked | 37, 3 << 24]);
    assert_eq!(stage(&io, r, 3), Err("pin_busy"));
    assert_eq!(io.writes.get(), 2);
    restore(&io, r).unwrap();
    assert_eq!(&io.words.borrow()[0x14..=0x15], &[masked, 0]);
}

#[test]
fn partial_programming_is_rolled_back() {
    for index in [0x14, 0x15] {
        let io = controller::build();
        io.fail.set(Some(index));
        let r = legacy(&firmware(), 0, 37, 24).unwrap();
        assert_eq!(stage(&io, r, 3), Err("route_readback"));
        assert_eq!(&io.words.borrow()[0x14..=0x15], &[masked, 0]);
    }
}

#[test]
fn failed_mask_readback_prevents_destination_reuse() {
    let io = controller::build();
    let r = legacy(&firmware(), 0, 37, 24).unwrap();
    stage(&io, r, 3).unwrap();
    io.words.borrow_mut()[0x14] = 37;
    io.fail.set(Some(0x14));
    assert_eq!(restore(&io, r), Err("route_restore"));
    assert_eq!(io.words.borrow()[0x15], 3 << 24);
}
