//! The virtio device initialization handshake.
//!
//! Before a driver may use a virtio device it must reset it, declare itself,
//! agree a feature set, and have the device confirm that set. The order is
//! fixed by the specification and each step is observable, so this drives the
//! sequence and checks what comes back rather than assuming the device
//! followed it.
//!
//! The register access is a trait so the sequence is exercised against a
//! recorded device with no hardware. Nothing here maps a region: the caller
//! supplies access to a common configuration structure that
//! [`super::virtio_pci`] located.

/// Status bits, in the order a driver sets them.
const acknowledge: u8 = 1;
const driver: u8 = 2;
pub(super) const driver_ok: u8 = 4;
const features_ok: u8 = 8;
pub(super) const needs_reset: u8 = 64;
pub(super) const failed: u8 = 128;

/// Feature bit 32 is how a device says it speaks the current specification
/// rather than the legacy layout. A device that does not offer it cannot be
/// driven through this path at all.
pub(super) const version_1: u64 = 1 << 32;

/// A device takes time to reset. The wait is bounded so a device that never
/// returns to zero fails the handshake instead of hanging the boot.
const reset_polls: u32 = 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum virtio_error {
    /// The status never read back as zero within the bounded wait.
    reset_refused,
    /// The device does not offer the current specification.
    version_absent,
    /// A feature the driver cannot work without was not offered.
    required_feature_absent,
    /// The device dropped FEATURES_OK, rejecting the agreed set.
    features_refused,
    /// The device asked to be reset partway through.
    reset_requested,
    /// The device reported failure.
    device_failed,
}

/// Access to one device's common configuration structure.
///
/// The feature registers are a pair: a selector chooses which 32-bit half of
/// the feature set the data register refers to, so reading all 64 bits is two
/// selected reads and agreeing them is two selected writes.
pub(super) trait common_configuration {
    fn status(&mut self) -> u8;
    fn set_status(&mut self, value: u8);
    fn device_features(&mut self, select: u32) -> u32;
    fn set_driver_features(&mut self, select: u32, value: u32);
}

fn features_of(configuration: &mut impl common_configuration) -> u64 {
    let low = configuration.device_features(0) as u64;
    let high = configuration.device_features(1) as u64;
    high << 32 | low
}

/// Stop, recording failure in the device so it is not left mid-handshake
/// looking like a driver is still arriving.
fn abandon(
    configuration: &mut impl common_configuration,
    reason: virtio_error,
) -> Result<u64, virtio_error> {
    let current = configuration.status();
    configuration.set_status(current | failed);
    Err(reason)
}

/// Reset the device, declare the driver, and agree a feature set.
///
/// `wanted` is what the driver would use; `required` is what it cannot work
/// without. The agreed set is the intersection of `wanted` with what the
/// device offers, so a feature the device did not offer is never claimed.
/// Returns the agreed set, which the caller needs to know which of its
/// optional features actually apply.
///
/// This stops short of DRIVER_OK. The device may not be used until the
/// virtqueues are in place, and saying otherwise before they are would be a
/// lie to the device.
pub(super) fn negotiate(
    wanted: u64,
    required: u64,
    configuration: &mut impl common_configuration,
) -> Result<u64, virtio_error> {
    configuration.set_status(0);
    // A reset is complete when the status reads back as zero, which is the
    // device's acknowledgement and not something to take on trust.
    let mut polls = reset_polls;
    loop {
        if configuration.status() == 0 {
            break;
        }
        polls -= 1;
        if polls == 0 {
            return Err(virtio_error::reset_refused);
        }
    }
    configuration.set_status(acknowledge);
    configuration.set_status(acknowledge | driver);

    let offered = features_of(configuration);
    if offered & version_1 == 0 {
        return abandon(configuration, virtio_error::version_absent);
    }
    if required & !offered != 0 {
        return abandon(configuration, virtio_error::required_feature_absent);
    }
    // Always keep version_1: it is how both sides agree on the current layout,
    // and a driver that negotiated without it would be speaking the legacy one.
    let agreed = (wanted & offered) | version_1;
    configuration.set_driver_features(0, agreed as u32);
    configuration.set_driver_features(1, (agreed >> 32) as u32);
    configuration.set_status(acknowledge | driver | features_ok);

    // The device may refuse the set by clearing FEATURES_OK, so the bit is
    // read back rather than assumed to have stuck.
    let settled = configuration.status();
    if settled & failed != 0 {
        return Err(virtio_error::device_failed);
    }
    if settled & needs_reset != 0 {
        return abandon(configuration, virtio_error::reset_requested);
    }
    if settled & features_ok == 0 {
        return abandon(configuration, virtio_error::features_refused);
    }
    Ok(agreed)
}

/// Tell the device the driver is ready, after the virtqueues are in place.
/// Refuses if the device stopped agreeing in the meantime, so DRIVER_OK is
/// never set over a device that has asked for a reset or reported failure.
pub(super) fn ready(configuration: &mut impl common_configuration) -> Result<(), virtio_error> {
    let current = configuration.status();
    if current & failed != 0 {
        return Err(virtio_error::device_failed);
    }
    if current & needs_reset != 0 {
        return Err(virtio_error::reset_requested);
    }
    if current & features_ok == 0 {
        return Err(virtio_error::features_refused);
    }
    configuration.set_status(current | driver_ok);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every register touch, so the order of the sequence is checked and not
    /// only its outcome.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum touch {
        read_status(u8),
        wrote_status(u8),
        read_features(u32),
        wrote_features(u32, u32),
    }

    const log_capacity: usize = 32;

    struct recorded {
        status: u8,
        offered: u64,
        /// Cleared from the status when the driver sets FEATURES_OK, which is
        /// how a device refuses the agreed set.
        refuse: u8,
        /// Added to the status when the driver sets FEATURES_OK.
        raise: u8,
        /// Status reads that still report non-zero after a reset.
        reset_delay: u32,
        log: [Option<touch>; log_capacity],
        entries: usize,
    }

    impl recorded {
        fn new(offered: u64) -> Self {
            Self {
                status: 0,
                offered,
                refuse: 0,
                raise: 0,
                reset_delay: 0,
                log: [None; log_capacity],
                entries: 0,
            }
        }

        fn note(&mut self, entry: touch) {
            if self.entries < log_capacity {
                self.log[self.entries] = Some(entry);
                self.entries += 1;
            }
        }

        fn touches(&self) -> impl Iterator<Item = touch> + '_ {
            self.log[..self.entries].iter().flatten().copied()
        }

        fn wrote(&self) -> impl Iterator<Item = u8> + '_ {
            self.touches().filter_map(|entry| match entry {
                touch::wrote_status(value) => Some(value),
                _ => None,
            })
        }
    }

    impl common_configuration for recorded {
        fn status(&mut self) -> u8 {
            if self.reset_delay > 0 {
                self.reset_delay -= 1;
                self.note(touch::read_status(needs_reset));
                return needs_reset;
            }
            let value = self.status;
            self.note(touch::read_status(value));
            value
        }

        fn set_status(&mut self, value: u8) {
            self.note(touch::wrote_status(value));
            if value == 0 {
                self.status = 0;
                return;
            }
            let mut next = value;
            if value & features_ok != 0 {
                next &= !self.refuse;
                next |= self.raise;
            }
            self.status = next;
        }

        fn device_features(&mut self, select: u32) -> u32 {
            self.note(touch::read_features(select));
            match select {
                0 => self.offered as u32,
                1 => (self.offered >> 32) as u32,
                _ => 0,
            }
        }

        fn set_driver_features(&mut self, select: u32, value: u32) {
            self.note(touch::wrote_features(select, value));
        }
    }

    /// A network device as QEMU offers it: the current specification, the MAC
    /// address feature and a couple the driver here does not ask for.
    const device_mac: u64 = 1 << 5;
    const device_status_feature: u64 = 1 << 16;
    const unwanted: u64 = 1 << 17;

    #[test]
    fn the_sequence_runs_in_the_order_the_device_expects() {
        let mut device = recorded::new(version_1 | device_mac | unwanted);
        let agreed = negotiate(device_mac, device_mac, &mut device).expect("handshake");
        assert_eq!(agreed, version_1 | device_mac);
        // Reset, then acknowledge, then driver, then features_ok, each adding
        // to the last. A device rejects a driver that reorders these.
        let written: [u8; 4] =
            core::array::from_fn(|index| device.wrote().nth(index).expect("four status writes"));
        assert_eq!(
            written,
            [
                0,
                acknowledge,
                acknowledge | driver,
                acknowledge | driver | features_ok
            ]
        );
        assert_eq!(device.wrote().count(), 4, "an extra status write");
        // Both halves of the feature set are read and both are agreed.
        let features: [touch; 2] = core::array::from_fn(|index| {
            device
                .touches()
                .filter(|entry| matches!(entry, touch::wrote_features(..)))
                .nth(index)
                .expect("two feature writes")
        });
        assert_eq!(
            features,
            [
                touch::wrote_features(0, device_mac as u32),
                touch::wrote_features(1, (version_1 >> 32) as u32)
            ]
        );
        assert!(device.touches().any(|e| e == touch::read_features(0)));
        assert!(device.touches().any(|e| e == touch::read_features(1)));
    }

    #[test]
    fn driver_ok_is_not_set_by_the_handshake() {
        let mut device = recorded::new(version_1);
        negotiate(0, 0, &mut device).expect("handshake");
        assert!(
            !device.wrote().any(|value| value & driver_ok != 0),
            "the device was told the driver was ready before its queues existed"
        );
        assert_eq!(device.status & driver_ok, 0);
        // It is a separate step, and it preserves the bits already agreed.
        ready(&mut device).expect("ready");
        assert_eq!(
            device.status,
            acknowledge | driver | features_ok | driver_ok
        );
    }

    #[test]
    fn a_feature_the_device_did_not_offer_is_never_claimed() {
        let mut device = recorded::new(version_1 | device_mac);
        // The driver asks for a feature the device does not have.
        let agreed =
            negotiate(device_mac | device_status_feature, 0, &mut device).expect("handshake");
        assert_eq!(agreed, version_1 | device_mac);
        assert!(
            !device
                .touches()
                .any(|e| e == touch::wrote_features(0, (device_mac | device_status_feature) as u32)),
            "claimed a feature the device never offered"
        );
    }

    #[test]
    fn version_1_is_kept_even_when_the_driver_does_not_ask_for_it() {
        let mut device = recorded::new(version_1 | device_mac);
        let agreed = negotiate(device_mac, 0, &mut device).expect("handshake");
        assert_eq!(
            agreed & version_1,
            version_1,
            "negotiated the legacy layout"
        );
    }

    #[test]
    fn a_device_without_the_current_specification_is_refused() {
        let mut device = recorded::new(device_mac);
        assert_eq!(
            negotiate(device_mac, 0, &mut device),
            Err(virtio_error::version_absent)
        );
        assert_eq!(
            device.status & failed,
            failed,
            "the device was left unmarked"
        );
        assert!(
            !device
                .touches()
                .any(|e| matches!(e, touch::wrote_features(..))),
            "agreed features with a device it had already refused"
        );
    }

    #[test]
    fn a_required_feature_that_is_absent_stops_the_handshake() {
        let mut device = recorded::new(version_1 | device_mac);
        assert_eq!(
            negotiate(
                device_mac | device_status_feature,
                device_status_feature,
                &mut device
            ),
            Err(virtio_error::required_feature_absent)
        );
        assert_eq!(device.status & failed, failed);
        // A feature that is merely wanted does not stop it.
        let mut willing = recorded::new(version_1 | device_mac);
        assert!(negotiate(device_mac | device_status_feature, device_mac, &mut willing).is_ok());
    }

    #[test]
    fn a_device_that_drops_features_ok_has_refused_the_set() {
        let mut device = recorded::new(version_1 | device_mac);
        device.refuse = features_ok;
        assert_eq!(
            negotiate(device_mac, 0, &mut device),
            Err(virtio_error::features_refused)
        );
        assert_eq!(device.status & failed, failed);
    }

    #[test]
    fn a_device_asking_for_a_reset_or_reporting_failure_is_not_driven() {
        let mut asking = recorded::new(version_1);
        asking.raise = needs_reset;
        assert_eq!(
            negotiate(0, 0, &mut asking),
            Err(virtio_error::reset_requested)
        );
        let mut broken = recorded::new(version_1);
        broken.raise = failed;
        assert_eq!(
            negotiate(0, 0, &mut broken),
            Err(virtio_error::device_failed)
        );
    }

    #[test]
    fn a_status_that_never_clears_fails_the_reset_instead_of_hanging() {
        let mut device = recorded::new(version_1);
        device.reset_delay = u32::MAX;
        assert_eq!(
            negotiate(0, 0, &mut device),
            Err(virtio_error::reset_refused)
        );
    }

    #[test]
    fn a_reset_that_takes_a_moment_still_completes() {
        let mut device = recorded::new(version_1 | device_mac);
        device.reset_delay = reset_polls - 1;
        assert!(negotiate(device_mac, 0, &mut device).is_ok());
    }

    #[test]
    fn ready_refuses_a_device_that_stopped_agreeing() {
        for (raise, expected) in [
            (failed, virtio_error::device_failed),
            (needs_reset, virtio_error::reset_requested),
        ] {
            let mut device = recorded::new(version_1);
            negotiate(0, 0, &mut device).expect("handshake");
            device.status |= raise;
            assert_eq!(ready(&mut device), Err(expected));
            assert_eq!(device.status & driver_ok, 0, "driver_ok was set anyway");
        }
        // And one that never agreed a feature set at all.
        let mut fresh = recorded::new(version_1);
        assert_eq!(ready(&mut fresh), Err(virtio_error::features_refused));
        assert_eq!(fresh.status & driver_ok, 0);
    }
}
