//! In-memory device for the isolated proof. No port, MMIO or DMA access.
use super::*;

pub(super) const original: span = span {
    base: 0x20_0000_0000,
    bytes: 256 * mib,
};
pub(super) const target: span = span {
    base: 0x30_0000_0000,
    bytes: 0x10_0000_0000,
};
pub(super) const window: span = span {
    base: original.base,
    bytes: 0x20_0000_0000,
};
pub(super) const function: binding = binding {
    requester: 0xc100,
    parent_id: 17,
    identity: 0x1586_1002,
    class_revision: 0x0380_00d1,
    header: 0x80,
    subsystem: 0x8d01_103c,
    sizes: 0x1ff00,
    incarnation: 37,
    generation: 207,
};
pub(super) const request: proposal = proposal {
    function,
    original,
    target,
    required_bytes: 0x9_0000_0000,
    approval: 91,
};
pub(super) const grant: authorization = authorization {
    request,
    parent: window,
};
pub(super) const initial: observation = observation {
    function,
    guards: required,
    prefetch64: true,
    command: memory_enabled,
    programmed: 8,
    hardware_base: original.base,
    assigned: original,
};

pub(super) struct bus {
    pub live: observation,
    pub pending: Option<authorization>,
    pub current: Option<authorization>,
    pub lost: Option<action>,
    pub partial: bool,
    pub effects: u8,
}

impl bus {
    pub fn new(lost: Option<action>) -> Self {
        Self {
            live: initial,
            pending: Some(grant),
            current: None,
            lost,
            partial: false,
            effects: 0,
        }
    }
}

impl device_owner for bus {
    fn take_approval(&mut self) -> Option<authorization> {
        self.current = self.pending.take();
        self.current
    }
    fn sample(&mut self, lease: authorization) -> Option<observation> {
        (self.current == Some(lease)).then_some(self.live)
    }
    fn compare_and_apply(
        &mut self,
        expected: observation,
        operation: action,
        lease: authorization,
    ) -> bool {
        if self.sample(lease) != Some(expected) {
            return false;
        }
        self.effects += 1;
        match operation {
            action::disable_original | action::disable_target => {
                self.live.command = memory_disabled
            }
            action::enable_original | action::enable_target => self.live.command = memory_enabled,
            action::apply_target => {
                self.live.programmed = 16;
                if !self.partial {
                    self.live.hardware_base = lease.request.target.base;
                    self.live.assigned = lease.request.target;
                }
            }
            action::restore_original => {
                self.live = observation {
                    command: memory_disabled,
                    ..initial
                }
            }
            action::seal_original | action::seal_target => {}
        }
        self.lost != Some(operation)
    }
}

/// A retained claim must stop a fresh, independently authorized request
/// before the device consumes its approval, even if live state has moved.
pub(super) fn blocks_fresh(ledger: &mut bridge<'_>, device: &mut bus) -> bool {
    let fresh = proposal {
        approval: 92,
        ..request
    };
    let pending = Some(authorization {
        request: fresh,
        ..grant
    });
    device.pending = pending;
    !ledger.begin(device, fresh) && device.pending == pending
}
