//! Install one queue in a virtio device: tell it where the three structures
//! sit and enable it.
//!
//! Everything before this point was readable or restorable. The probe decoded
//! configuration space, measured regions, agreed a feature set and read a
//! queue size, and it put back every register it disturbed. Installing a queue
//! is the first step that hands the device an address in this kernel's memory
//! and then tells it the address is live. After the queue is enabled and bus
//! mastering is granted, the device may write there without being asked again.
//!
//! So the addresses being right stops being a correctness property and becomes
//! a safety one, and this module is written for that: it refuses rather than
//! guesses, it reads every address back before enabling anything, and it
//! leaves the queue disabled unless the device confirms the enable. The grant
//! of bus mastering is deliberately not here — it belongs to the caller, after
//! this returns, so that the order is visible at the call site.

use super::device_memory::device_window;
use super::virtqueue::{layout, queue_layout};

/// The registers installing a queue needs, as a port rather than a window.
///
/// A device may accept a write and keep something else, or ignore it and keep
/// what it had. Over host memory every write reads back, so a window alone
/// cannot express that device and the refusals below could not be tested. The
/// handshake in virtio_device draws the same line for the same reason.
pub(super) trait queue_registers {
    fn length(&self) -> u32;
    fn read16(&self, offset: u32) -> Option<u16>;
    fn write16(&self, offset: u32, value: u16) -> bool;
    fn read64(&self, offset: u32) -> Option<u64>;
    fn write64(&self, offset: u32, value: u64) -> bool;
}

impl queue_registers for device_window {
    fn length(&self) -> u32 {
        device_window::length(self)
    }

    fn read16(&self, offset: u32) -> Option<u16> {
        device_window::read16(self, offset)
    }

    fn write16(&self, offset: u32, value: u16) -> bool {
        device_window::write16(self, offset, value)
    }

    fn read64(&self, offset: u32) -> Option<u64> {
        device_window::read64(self, offset)
    }

    fn write64(&self, offset: u32, value: u64) -> bool {
        device_window::write64(self, offset, value)
    }
}

/// Offsets within the common configuration structure, from the specification.
const queue_select: u32 = 0x16;
const queue_size: u32 = 0x18;
const queue_enable: u32 = 0x1c;
const queue_desc: u32 = 0x20;
const queue_driver: u32 = 0x28;
const queue_device: u32 = 0x30;

/// The registers this module touches end with the eight bytes of queue_device,
/// so a common configuration region shorter than this cannot install a queue.
pub(super) const install_bytes: u32 = queue_device + 8;

/// What the device said no to, named so a refusal can be reported rather than
/// guessed at from a silent failure.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum install_error {
    region_too_short,
    select_refused,
    size_unreadable,
    size_disagrees,
    layout_absent,
    queue_does_not_fit,
    address_at_zero,
    address_refused,
    address_disagrees,
    enable_refused,
    not_enabled,
}

/// The three addresses the device was given, and the layout they came from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct installed {
    pub(super) laid: queue_layout,
    pub(super) descriptor_address: u64,
    pub(super) available_address: u64,
    pub(super) used_address: u64,
}

/// Place one queue's structures in the region at `base` and enable it.
///
/// `expected_size` is what the probe already read from this device. Reading it
/// again and requiring agreement is not redundant: the region may have been
/// re-measured, another queue may have been selected in between, and a device
/// that answers a different size now is one whose state is not what the caller
/// believes. The region must be at least `total_length` and aligned for all
/// three structures, which `fits` decides.
pub(super) fn install(
    index: u16,
    expected_size: u16,
    base: u64,
    length: u32,
    window: &impl queue_registers,
) -> Result<installed, install_error> {
    if window.length() < install_bytes {
        return Err(install_error::region_too_short);
    }
    if !window.write16(queue_select, index) {
        return Err(install_error::select_refused);
    }
    let Some(size) = window.read16(queue_size) else {
        return Err(install_error::size_unreadable);
    };
    if size != expected_size {
        return Err(install_error::size_disagrees);
    }
    let Some(laid) = layout(size) else {
        return Err(install_error::layout_absent);
    };
    if !laid.fits(base, length) {
        return Err(install_error::queue_does_not_fit);
    }

    // Offsets are relative to the region, and fits has already proved each one
    // can be added to the base and lands on its alignment.
    let descriptor_address = base + laid.descriptor_offset as u64;
    let available_address = base + laid.available_offset as u64;
    let used_address = base + laid.used_offset as u64;

    // A zero address is how this device reports "no queue here", so handing it
    // one would be indistinguishable from handing it nothing. A frame
    // allocator should never return the zero frame, and if it ever does the
    // device must not be told about it.
    for address in [descriptor_address, available_address, used_address] {
        if address == 0 {
            return Err(install_error::address_at_zero);
        }
    }

    for (register, address) in [
        (queue_desc, descriptor_address),
        (queue_driver, available_address),
        (queue_device, used_address),
    ] {
        if !window.write64(register, address) {
            return Err(install_error::address_refused);
        }
        // Read every address back before anything is enabled. A device that
        // did not take an address will be writing somewhere else entirely once
        // it is allowed to write at all, and that is the one failure this
        // module exists to prevent.
        if window.read64(register) != Some(address) {
            return Err(install_error::address_disagrees);
        }
    }

    if !window.write16(queue_enable, 1) {
        return Err(install_error::enable_refused);
    }
    // The enable is also read back. Until the device agrees the queue is live,
    // the caller must not grant bus mastering.
    if window.read16(queue_enable) != Some(1) {
        return Err(install_error::not_enabled);
    }

    Ok(installed {
        laid,
        descriptor_address,
        available_address,
        used_address,
    })
}

/// How a refusal is named in the record the kernel writes.
pub(super) const fn install_named(error: install_error) -> &'static str {
    match error {
        install_error::region_too_short => "region_too_short",
        install_error::select_refused => "select_refused",
        install_error::size_unreadable => "size_unreadable",
        install_error::size_disagrees => "size_disagrees",
        install_error::layout_absent => "layout_absent",
        install_error::queue_does_not_fit => "queue_does_not_fit",
        install_error::address_at_zero => "address_at_zero",
        install_error::address_refused => "address_refused",
        install_error::address_disagrees => "address_disagrees",
        install_error::enable_refused => "enable_refused",
        install_error::not_enabled => "not_enabled",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::Cell;

    /// A device whose registers misbehave in each of the ways a real one can:
    /// refuse a write, keep a value other than the one written, or report a
    /// queue that is not the one the caller was told about. The writes take
    /// `&self`, as a real window's do, so the state is in cells.
    struct fake {
        bytes: u32,
        size: Cell<u16>,
        enabled: Cell<u16>,
        selected: Cell<u16>,
        addresses: [Cell<u64>; 3],
        refuse_select: bool,
        refuse_address: bool,
        refuse_enable: bool,
        hide_size: bool,
        /// Keep only the low half, as a device that latched 32 bits would.
        truncate_addresses: bool,
        /// Take the enable and stay disabled.
        ignore_enable: bool,
        /// Answer a different size the second time it is asked.
        size_changes_to: Option<u16>,
    }

    impl fake {
        fn working(size: u16) -> Self {
            Self {
                bytes: install_bytes,
                size: Cell::new(size),
                enabled: Cell::new(0),
                selected: Cell::new(u16::MAX),
                addresses: [Cell::new(0), Cell::new(0), Cell::new(0)],
                refuse_select: false,
                refuse_address: false,
                refuse_enable: false,
                hide_size: false,
                truncate_addresses: false,
                ignore_enable: false,
                size_changes_to: None,
            }
        }

        fn slot(offset: u32) -> Option<usize> {
            match offset {
                queue_desc => Some(0),
                queue_driver => Some(1),
                queue_device => Some(2),
                _ => None,
            }
        }
    }

    impl queue_registers for fake {
        fn length(&self) -> u32 {
            self.bytes
        }

        fn read16(&self, offset: u32) -> Option<u16> {
            match offset {
                queue_size if self.hide_size => None,
                queue_size => {
                    let now = self.size.get();
                    if let Some(next) = self.size_changes_to {
                        self.size.set(next);
                    }
                    Some(now)
                }
                queue_enable => Some(self.enabled.get()),
                queue_select => Some(self.selected.get()),
                _ => None,
            }
        }

        fn write16(&self, offset: u32, value: u16) -> bool {
            match offset {
                queue_select if self.refuse_select => false,
                queue_select => {
                    self.selected.set(value);
                    true
                }
                queue_enable if self.refuse_enable => false,
                queue_enable => {
                    if !self.ignore_enable {
                        self.enabled.set(value);
                    }
                    true
                }
                _ => false,
            }
        }

        fn read64(&self, offset: u32) -> Option<u64> {
            Self::slot(offset).map(|index| self.addresses[index].get())
        }

        fn write64(&self, offset: u32, value: u64) -> bool {
            match Self::slot(offset) {
                Some(_) if self.refuse_address => false,
                Some(index) => {
                    let kept = if self.truncate_addresses {
                        value & 0xffff_ffff
                    } else {
                        value
                    };
                    self.addresses[index].set(kept);
                    true
                }
                None => false,
            }
        }
    }

    /// A frame-aligned base inside the identity map, as the allocator returns.
    const base: u64 = 0x0010_0000;
    const length: u32 = 0x2000;

    #[test]
    fn a_working_device_takes_all_three_addresses_and_enables_the_queue() {
        let device = fake::working(256);
        let installed = install(0, 256, base, length, &device).expect("install");
        // The offsets are the ones virtqueue works out, not ones repeated here.
        let laid = layout(256).unwrap();
        assert_eq!(installed.laid, laid);
        assert_eq!(
            installed.descriptor_address,
            base + laid.descriptor_offset as u64
        );
        assert_eq!(
            installed.available_address,
            base + laid.available_offset as u64
        );
        assert_eq!(installed.used_address, base + laid.used_offset as u64);
        // The device holds what it was given, and the queue is live.
        assert_eq!(
            device.read64(queue_desc),
            Some(installed.descriptor_address)
        );
        assert_eq!(
            device.read64(queue_driver),
            Some(installed.available_address)
        );
        assert_eq!(device.read64(queue_device), Some(installed.used_address));
        assert_eq!(device.enabled.get(), 1);
        assert_eq!(device.selected.get(), 0);
    }

    #[test]
    fn a_device_that_keeps_a_different_address_is_refused_before_anything_is_enabled() {
        let mut device = fake::working(256);
        device.truncate_addresses = true;
        // A base above 4 GiB would be truncated; the identity map forbids one,
        // but the device is the thing being tested, not the allocator.
        let high = 0x1_0000_0000;
        assert_eq!(
            install(0, 256, high, length, &device),
            Err(install_error::address_disagrees)
        );
        // The queue must still be disabled: this is the whole point.
        assert_eq!(device.enabled.get(), 0);
    }

    #[test]
    fn a_device_that_takes_the_enable_and_stays_disabled_is_refused() {
        let mut device = fake::working(256);
        device.ignore_enable = true;
        assert_eq!(
            install(0, 256, base, length, &device),
            Err(install_error::not_enabled)
        );
    }

    #[test]
    fn every_refusal_is_reachable_and_named() {
        let short = fake {
            bytes: install_bytes - 1,
            ..fake::working(256)
        };
        assert_eq!(
            install(0, 256, base, length, &short),
            Err(install_error::region_too_short)
        );

        let refusing = fake {
            refuse_select: true,
            ..fake::working(256)
        };
        assert_eq!(
            install(0, 256, base, length, &refusing),
            Err(install_error::select_refused)
        );

        let silent = fake {
            hide_size: true,
            ..fake::working(256)
        };
        assert_eq!(
            install(0, 256, base, length, &silent),
            Err(install_error::size_unreadable)
        );

        // The device reports a size other than the one the probe read.
        let device = fake::working(128);
        assert_eq!(
            install(0, 256, base, length, &device),
            Err(install_error::size_disagrees)
        );

        // A size that is not a power of two has no layout.
        let odd = fake::working(300);
        assert_eq!(
            install(0, 300, base, length, &odd),
            Err(install_error::layout_absent)
        );

        // A region shorter than the queue needs.
        let device = fake::working(256);
        assert_eq!(
            install(0, 256, base, 16, &device),
            Err(install_error::queue_does_not_fit)
        );

        // An unaligned base, which fits also decides.
        assert_eq!(
            install(0, 256, base + 1, length, &device),
            Err(install_error::queue_does_not_fit)
        );

        let rejecting = fake {
            refuse_address: true,
            ..fake::working(256)
        };
        assert_eq!(
            install(0, 256, base, length, &rejecting),
            Err(install_error::address_refused)
        );

        let unenableable = fake {
            refuse_enable: true,
            ..fake::working(256)
        };
        assert_eq!(
            install(0, 256, base, length, &unenableable),
            Err(install_error::enable_refused)
        );

        // Each refusal has a distinct name in the record.
        let named = [
            install_error::region_too_short,
            install_error::select_refused,
            install_error::size_unreadable,
            install_error::size_disagrees,
            install_error::layout_absent,
            install_error::queue_does_not_fit,
            install_error::address_at_zero,
            install_error::address_refused,
            install_error::address_disagrees,
            install_error::enable_refused,
            install_error::not_enabled,
        ];
        for (index, error) in named.iter().enumerate() {
            assert!(!install_named(*error).is_empty());
            for other in &named[index + 1..] {
                assert_ne!(install_named(*error), install_named(*other));
            }
        }
    }

    #[test]
    fn a_queue_at_address_zero_is_refused_because_zero_means_no_queue() {
        let device = fake::working(256);
        // The allocator must never hand back the zero frame; if it ever does,
        // the device is not told, because zero is how it reports no queue.
        assert_eq!(
            install(0, 256, 0, length, &device),
            Err(install_error::address_at_zero)
        );
        assert_eq!(device.enabled.get(), 0);
    }

    #[test]
    fn a_device_whose_size_changes_under_the_caller_is_refused() {
        // The size is read once and compared with what the probe saw, so a
        // device that answers differently now is one whose state has moved.
        let device = fake {
            size_changes_to: Some(64),
            ..fake::working(256)
        };
        assert!(install(0, 256, base, length, &device).is_ok());
        // The next install sees the changed size and refuses.
        assert_eq!(
            install(0, 256, base, length, &device),
            Err(install_error::size_disagrees)
        );
    }
}
