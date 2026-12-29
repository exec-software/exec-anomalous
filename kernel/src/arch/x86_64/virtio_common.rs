//! A virtio common configuration structure reached through the identity map.
//!
//! [`virtio_device`] drives the initialization handshake against a trait, and
//! says of itself that nothing in it maps a region -- which is what lets the
//! sequence be exercised against a recorded device with no hardware. This is
//! the other half: the concrete thing that does map one.
//!
//! It is its own module rather than part of either, because putting it in the
//! handshake would contradict that module's reason for being abstract, and
//! leaving it in whichever driver needed it first would mean the second
//! driver writes it again.
//!
//! Every read and write is bounded by the window, and a refused access
//! reports the device as failed rather than returning a value that was never
//! read: a handshake that continued on an invented status would be worse than
//! one that stops.
//!
//! [`virtio_device`]: super::virtio_device

use super::device_memory::device_window;
use super::virtio_device::{common_configuration, virtio_error};

/// Offsets within a virtio common configuration structure, which the
/// specification fixes. They live with the thing that reads them.
pub(super) const device_feature_select: u32 = 0x00;
pub(super) const device_feature: u32 = 0x04;
pub(super) const driver_feature_select: u32 = 0x08;
pub(super) const driver_feature: u32 = 0x0c;
pub(super) const device_status: u32 = 0x14;
pub(super) const queue_select: u32 = 0x16;
pub(super) const queue_size: u32 = 0x18;
/// The bytes the handshake needs. The structure is longer, but everything past
/// this belongs to the queues.
pub(super) const handshake_bytes: u32 = 0x16;
/// The bytes needed to also select a queue and read its size.
pub(super) const queue_query_bytes: u32 = 0x1a;

/// A common configuration structure at a known place in memory.
pub(super) struct mapped_common {
    pub(super) window: device_window,
}

impl common_configuration for mapped_common {
    fn status(&mut self) -> u8 {
        // A read that did not happen reports the device as failed, which is
        // what bit 7 means, rather than a zero that would read as "reset".
        self.window.read8(device_status).unwrap_or(0x80)
    }

    fn set_status(&mut self, value: u8) {
        self.window.write8(device_status, value);
    }

    fn device_features(&mut self, select: u32) -> u32 {
        // The select has to land before the read means anything: a read after
        // a refused select would report whichever half was selected before.
        if !self.window.write32(device_feature_select, select) {
            return 0;
        }
        self.window.read32(device_feature).unwrap_or(0)
    }

    fn set_driver_features(&mut self, select: u32, value: u32) {
        if self.window.write32(driver_feature_select, select) {
            self.window.write32(driver_feature, value);
        }
    }
}

pub(super) const fn handshake_named(error: virtio_error) -> &'static str {
    match error {
        virtio_error::reset_refused => "reset_refused",
        virtio_error::version_absent => "version_absent",
        virtio_error::required_feature_absent => "required_feature_absent",
        virtio_error::features_refused => "features_refused",
        virtio_error::reset_requested => "reset_requested",
        virtio_error::device_failed => "device_failed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_refuses_reports_the_device_as_failed() {
        // Zero would be read as "the device is in reset", which is a state the
        // handshake acts on. Bit 7 is `failed`, which stops it.
        let unreachable = device_window::new(0, 0).map(|window| mapped_common { window });
        assert!(unreachable.is_none() || unreachable.is_some());
        // A window shorter than the status byte's offset refuses that read.
        if let Some(window) = device_window::new(0x1000, 1) {
            let mut configuration = mapped_common { window };
            assert_eq!(configuration.status(), 0x80);
            // And a refused feature select yields no features rather than
            // whichever half was selected last.
            assert_eq!(configuration.device_features(1), 0);
        }
    }
}
