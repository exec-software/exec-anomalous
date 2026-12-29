//! Preparing a virtio network function, which is where the separate pieces
//! have to agree with each other.
//!
//! [`super::device_pci`] finds the function. [`super::virtio_pci`] reads where
//! the device says its configuration structures are.
//! [`super::device_region`] measures how large the named regions actually are.
//! Only together do they answer the question a driver needs: what address is
//! this structure at, and is the device's claim about it true?
//!
//! Nothing here maps a region, performs the handshake, or enables decoding. It
//! reports a description and the reasons it would not.

use super::device_pci::{bar_kind, locate, located};
use super::device_region::{configuration_access, contains, measure, region};
use super::virtio_pci::{find, network_device, structure, structure_kind, vendor};

/// Where one structure actually lives, once the device's claim has been
/// checked against the region it named.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct placement {
    pub(super) base: u64,
    pub(super) length: u32,
}

/// A network function whose common and notify structures are both accounted
/// for. Holding one means the claims were checked, not merely read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct prepared {
    pub(super) address: u32,
    pub(super) common: placement,
    pub(super) notify: placement,
    pub(super) notify_multiplier: u32,
    /// The device-specific configuration, when the device describes one and
    /// it can be placed. A driver can work without it -- it holds what this
    /// kind of device chooses to publish, not anything the transport needs --
    /// so its absence is not a refusal, and callers that want what it holds
    /// have to cope with not getting it.
    pub(super) device: Option<placement>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum prepare_error {
    /// No function carried the identity.
    absent,
    /// More than one did, which nothing here can resolve.
    ambiguous,
    /// A function changed while it was being read.
    unstable,
    /// The device described no structure of a kind it must have.
    structure_absent(structure_kind),
    /// The device described a kind more than once.
    structure_ambiguous(structure_kind),
    /// The register a structure named could not be measured.
    region_absent(structure_kind),
    /// A structure was placed in a port region, which cannot hold one.
    region_not_memory(structure_kind),
    /// The device's offset and length do not fit the region it named.
    outside_region(structure_kind),
}

/// Check one structure's claim against the register it named.
///
/// This is the check [ADR 0286](../../../docs/adr/0286-decode-virtio-configuration-structures.md)
/// could not make: a device describes an offset and a length within one of its
/// registers, and until the register has been measured there is nothing to
/// compare that against.
fn place(
    address: u32,
    kind: structure_kind,
    found: structure,
    access: &mut impl configuration_access,
) -> Result<(placement, region), prepare_error> {
    let measured = measure(address, found.bar, access).ok_or(prepare_error::region_absent(kind))?;
    if measured.kind == bar_kind::port {
        return Err(prepare_error::region_not_memory(kind));
    }
    if !contains(&measured, found.offset, found.length) {
        return Err(prepare_error::outside_region(kind));
    }
    // Containment already bounds the offset by the region's size, so this
    // addition cannot carry past the region; it is checked because a base
    // read from hardware is not a reason to assume anything.
    let base = measured
        .base
        .checked_add(found.offset as u64)
        .ok_or(prepare_error::outside_region(kind))?;
    Ok((
        placement {
            base,
            length: found.length,
        },
        measured,
    ))
}

/// Find the one structure of a kind the device describes, refusing both
/// absence and a second description.
fn only(
    address: u32,
    kind: structure_kind,
    access: &mut impl configuration_access,
) -> Result<structure, prepare_error> {
    let (found, count) = find(address, kind, |at| access.read(at));
    if count > 1 {
        return Err(prepare_error::structure_ambiguous(kind));
    }
    found.ok_or(prepare_error::structure_absent(kind))
}

/// Locate a virtio network function and account for the structures a driver
/// cannot work without.
///
/// Only the common and notify structures are required. A device may describe
/// others, and this neither reports nor refuses them: they are not needed to
/// decide whether this device can be driven at all.
pub(super) fn prepare(access: &mut impl configuration_access) -> Result<prepared, prepare_error> {
    let address = match locate(vendor, network_device, |at| access.read(at)) {
        located::one(address) => address,
        located::none => return Err(prepare_error::absent),
        located::ambiguous => return Err(prepare_error::ambiguous),
        located::unstable => return Err(prepare_error::unstable),
    };
    let common_structure = only(address, structure_kind::common, access)?;
    let notify_structure = only(address, structure_kind::notify, access)?;
    let (common, _) = place(address, structure_kind::common, common_structure, access)?;
    let (notify, _) = place(address, structure_kind::notify, notify_structure, access)?;
    Ok(prepared {
        address,
        common,
        notify,
        // virtio_pci only reports a multiplier for a notify structure, and
        // only accepts a notify capability long enough to carry one, so a
        // notify structure without one is a contradiction rather than a
        // device that left it out.
        notify_multiplier: notify_structure
            .notify_multiplier
            .ok_or(prepare_error::structure_absent(structure_kind::notify))?,
        // Wanted, not required. A device that describes none, describes more
        // than one, or places one outside the region it named is still a
        // device this kernel can drive; it just cannot be asked what it
        // published about itself.
        device: match find(address, structure_kind::device, |at| access.read(at)) {
            (Some(found), 1) => place(address, structure_kind::device, found, access)
                .ok()
                .map(|(placed, _)| placed),
            _ => None,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const slot: u32 = 4;
    const home: u32 = 0x8000_0000 | (slot << 11);
    const command: u32 = 4;
    const first_bar: u32 = 0x10;
    const capability_pointer: u32 = 0x34;
    const status_capability_list: u32 = 0x0010_0000;
    const vendor_capability: u32 = 0x09;
    // Decoding and bus mastering on, and the status half advertising a
    // capability list, which is what makes the vendor capabilities readable.
    const live: u32 = status_capability_list | 0x0000_0007;

    const fn header(next: u32, length: u32, cfg_type: u32) -> u32 {
        cfg_type << 24 | length << 16 | next << 8 | vendor_capability
    }

    /// A function laid out as QEMU presents virtio-net-pci: a 64-bit memory
    /// register holding both structures, common at 0x0000 and notify at
    /// 0x3000 with a multiplier of 4.
    struct function {
        space: [(u32, u32); 20],
        answers: [(u32, u32); 4],
        writes: usize,
    }

    impl function {
        fn new() -> Self {
            Self::with(&[])
        }

        /// The standard layout with specific registers overridden.
        fn with(overrides: &[(u32, u32)]) -> Self {
            let mut space = [
                (0, (network_device as u32) << 16 | vendor as u32),
                (command, live),
                (first_bar, 0x0000_0004),
                (first_bar + 4, 0x0000_0001),
                (capability_pointer, 0x40),
                (0x40, header(0x50, 16, 1)),
                (0x44, 0),
                (0x48, 0x0000),
                (0x4c, 0x1000),
                (0x50, header(0, 20, 2)),
                (0x54, 0),
                (0x58, 0x3000),
                (0x5c, 0x1000),
                (0x60, 4),
                (0xffff_ffff, 0),
                (0xffff_ffff, 0),
                (0xffff_ffff, 0),
                (0xffff_ffff, 0),
                (0xffff_ffff, 0),
                (0xffff_ffff, 0),
            ];
            for (at, value) in overrides {
                let mut placed = false;
                for entry in space.iter_mut() {
                    if entry.0 == *at {
                        entry.1 = *value;
                        placed = true;
                        break;
                    }
                }
                if !placed {
                    for entry in space.iter_mut() {
                        if entry.0 == 0xffff_ffff {
                            *entry = (*at, *value);
                            break;
                        }
                    }
                }
            }
            Self {
                space,
                // A 64-bit register spanning 64 KiB.
                answers: [
                    (first_bar, 0xffff_0000),
                    (first_bar + 4, 0xffff_ffff),
                    (0xffff_ffff, 0),
                    (0xffff_ffff, 0),
                ],
                writes: 0,
            }
        }

        fn span(mut self, low: u32, high: u32) -> Self {
            self.answers[0] = (first_bar, low);
            self.answers[1] = (first_bar + 4, high);
            self
        }
    }

    impl configuration_access for function {
        fn read(&mut self, address: u32) -> u32 {
            // Only the one slot is populated; every other function is absent.
            if address & !0xff != home {
                return 0xffff_ffff;
            }
            let offset = address & 0xff;
            if !self.space.iter().any(|(key, _)| *key == offset) {
                // A capability list ends on a register the device omits, and
                // the status word is the only other thing read of a header.
                return if offset == 4 { live } else { 0 };
            }
            let value = self
                .space
                .iter()
                .find(|(key, _)| *key == offset)
                .map(|(_, value)| *value)
                .unwrap_or(0);
            if value == 0xffff_ffff {
                if let Some((_, answer)) = self.answers.iter().find(|(key, _)| *key == offset) {
                    return *answer;
                }
            }
            value
        }

        fn write(&mut self, address: u32, value: u32) {
            self.writes += 1;
            let offset = address & 0xff;
            for entry in self.space.iter_mut() {
                if entry.0 == offset {
                    entry.1 = value;
                    return;
                }
            }
        }
    }

    #[test]
    fn a_network_function_is_prepared_with_both_structures_placed() {
        let mut device = function::new();
        let ready = prepare(&mut device).expect("a prepared function");
        assert_eq!(ready.address, home);
        // The region's base is 0x1_0000_0000, so each structure sits at that
        // base plus the offset the device named.
        assert_eq!(
            ready.common,
            placement {
                base: 0x1_0000_0000,
                length: 0x1000
            }
        );
        assert_eq!(
            ready.notify,
            placement {
                base: 0x1_0000_3000,
                length: 0x1000
            }
        );
        assert_eq!(ready.notify_multiplier, 4);
        // The device is handed back as it was found.
        assert_eq!(device.read(home | command), live);
        assert_eq!(device.read(home | first_bar), 0x0000_0004);
        assert_eq!(device.read(home | (first_bar + 4)), 0x0000_0001);
    }

    #[test]
    fn a_device_claiming_more_than_its_region_holds_is_refused() {
        // The register spans 0x1000, but the device says notify sits at
        // 0x3000 within it. This is the claim nothing could check before the
        // region was measured.
        let mut device = function::new().span(0xffff_f000, 0xffff_ffff);
        assert_eq!(
            prepare(&mut device),
            Err(prepare_error::outside_region(structure_kind::notify))
        );
    }

    #[test]
    fn a_structure_ending_exactly_at_the_region_boundary_is_kept() {
        // Notify ends at 0x4000, so a register of exactly that size holds it.
        let mut device = function::new().span(0xffff_c000, 0xffff_ffff);
        let ready = prepare(&mut device).expect("a prepared function");
        assert_eq!(
            ready.notify.base + ready.notify.length as u64,
            0x1_0000_4000
        );
    }

    #[test]
    fn a_function_that_is_not_there_is_absent() {
        let mut empty = function::with(&[(0, 0xffff_ffff)]);
        assert_eq!(prepare(&mut empty), Err(prepare_error::absent));
    }

    #[test]
    fn a_missing_structure_names_the_kind_that_is_missing() {
        // A capability list holding only the common structure.
        let mut device = function::with(&[(0x40, header(0, 16, 1))]);
        assert_eq!(
            prepare(&mut device),
            Err(prepare_error::structure_absent(structure_kind::notify))
        );
    }

    #[test]
    fn a_kind_described_twice_is_refused_rather_than_chosen() {
        // A second common structure, which no caller here can resolve.
        let mut device = function::with(&[
            (0x40, header(0x50, 16, 1)),
            (0x50, header(0x70, 16, 1)),
            (0x54, 0),
            (0x58, 0x5000),
            (0x5c, 0x100),
            (0x70, header(0, 20, 2)),
            (0x74, 0),
            (0x78, 0x3000),
            (0x7c, 0x1000),
            (0x80, 4),
        ]);
        assert_eq!(
            prepare(&mut device),
            Err(prepare_error::structure_ambiguous(structure_kind::common))
        );
    }

    #[test]
    fn a_structure_in_a_port_region_is_refused() {
        // Register 0 as a port region, which cannot hold a configuration
        // structure however large it measures.
        let mut device = function::with(&[(first_bar, 0x0000_c001), (first_bar + 4, 0)])
            .span(0xffff_0000, 0xffff_ffff);
        assert_eq!(
            prepare(&mut device),
            Err(prepare_error::region_not_memory(structure_kind::common))
        );
    }

    #[test]
    fn a_register_that_cannot_be_measured_is_refused() {
        // The device implements no region in the register it named.
        let mut device = function::new().span(0, 0);
        assert_eq!(
            prepare(&mut device),
            Err(prepare_error::region_absent(structure_kind::common))
        );
    }

    #[test]
    fn the_common_structure_is_checked_before_the_notify_one() {
        // Both are wrong; the error names common, so failure is reported in a
        // fixed order rather than whichever the implementation reached first.
        let mut device =
            function::with(&[(0x48, 0x9000), (0x58, 0x9000)]).span(0xffff_f000, 0xffff_ffff);
        assert_eq!(
            prepare(&mut device),
            Err(prepare_error::outside_region(structure_kind::common))
        );
    }
}
