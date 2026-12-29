//! Where a virtio function keeps its configuration structures.
//!
//! A modern virtio device does not place its registers at a fixed address.
//! It describes them with one vendor capability per structure, each naming a
//! base address register, an offset into it and a length. Nothing can be read
//! from the device until those are decoded, so this is the step between
//! locating a virtio function and talking to it.
//!
//! This decodes and validates only. It reads configuration space, never a
//! described region, so it cannot confirm that a region contains what the
//! device claims, and it performs no configuration-data port writes.

use super::device_pci::{bar_count, capabilities, capability_capacity};

/// Virtio's PCI vendor. Every virtio function carries it.
pub(super) const vendor: u16 = 0x1af4;
/// Modern device identifiers are 0x1040 plus the virtio device type, so a
/// network function is 0x1041. A transitional function also answers to the
/// legacy 0x1000, which has no capability-described layout and is not decoded
/// here.
pub(super) const network_device: u16 = 0x1041;
pub(super) const legacy_network_device: u16 = 0x1000;

/// The capability identifier virtio describes its structures with.
const vendor_capability: u8 = 0x09;
/// A structure capability is sixteen bytes, and a notify capability adds its
/// multiplier, making twenty. A shorter one cannot be read as either.
const structure_bytes: u32 = 16;
const notify_bytes: u32 = 20;

/// Which configuration structure a capability describes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum structure_kind {
    /// Feature negotiation, queue selection and device status.
    common,
    /// The doorbell a driver writes to tell the device a queue advanced.
    notify,
    /// The interrupt status byte.
    interrupt_status,
    /// The device's own configuration, whose meaning depends on its type.
    device,
    /// A window for reaching the others through configuration space.
    configuration_access,
    /// A shared memory region.
    shared_memory,
}

const fn kind_of(value: u32) -> Option<structure_kind> {
    match value {
        1 => Some(structure_kind::common),
        2 => Some(structure_kind::notify),
        3 => Some(structure_kind::interrupt_status),
        4 => Some(structure_kind::device),
        5 => Some(structure_kind::configuration_access),
        8 => Some(structure_kind::shared_memory),
        _ => None,
    }
}

/// One decoded structure. `offset` and `length` are relative to the start of
/// the named base address register, which this module does not read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct structure {
    pub(super) kind: structure_kind,
    pub(super) bar: u32,
    pub(super) offset: u32,
    pub(super) length: u32,
    /// Present only for the notify structure, which is the only kind that
    /// carries it. A driver multiplies a queue's notify offset by this.
    pub(super) notify_multiplier: Option<u32>,
}

/// Decode the capability at `offset`, rejecting one that cannot be read as a
/// structure: an unknown type, a capability too short for its own fields, a
/// base address register this header does not have, an empty region, or a
/// region whose end does not fit in the offset it is measured in.
fn decode(address: u32, offset: u32, read: &mut impl FnMut(u32) -> u32) -> Option<structure> {
    let first = read(address | offset);
    let kind = kind_of(first >> 24)?;
    let length_of_capability = (first >> 16) & 0xff;
    let wanted = if kind == structure_kind::notify {
        notify_bytes
    } else {
        structure_bytes
    };
    if length_of_capability < wanted {
        return None;
    }
    let bar = read(address | (offset + 4)) & 0xff;
    if bar >= bar_count {
        return None;
    }
    let within = read(address | (offset + 8));
    let length = read(address | (offset + 12));
    if length == 0 {
        return None;
    }
    // The region is addressed as an offset within its register, so an end that
    // does not fit there describes nothing a driver can reach. The last byte
    // is offset + length - 1, which length being nonzero makes safe to form:
    // checking offset + length instead would reject a region whose final byte
    // is the last addressable one.
    within.checked_add(length - 1)?;
    let notify_multiplier = if kind == structure_kind::notify {
        Some(read(address | (offset + 16)))
    } else {
        None
    };
    Some(structure {
        kind,
        bar,
        offset: within,
        length,
        notify_multiplier,
    })
}

/// Find the one structure of `kind` that a function describes.
///
/// A device may legitimately describe more than one structure of a kind, for
/// instance to offer the same registers through different registers. Taking
/// the first would be a guess about which one the device prefers, so this
/// reports the first valid one and the count found, leaving that judgement to
/// the caller rather than hiding it.
pub(super) fn find(
    address: u32,
    kind: structure_kind,
    mut read: impl FnMut(u32) -> u32,
) -> (Option<structure>, usize) {
    let (offsets, count) = capabilities(address, vendor_capability, &mut read);
    let mut first = None;
    let mut matching = 0;
    for offset in offsets.iter().take(count.min(capability_capacity)) {
        if let Some(found) = decode(address, *offset, &mut read) {
            if found.kind == kind {
                matching += 1;
                if first.is_none() {
                    first = Some(found);
                }
            }
        }
    }
    (first, matching)
}

#[cfg(test)]
mod tests {
    use super::*;

    const home: u32 = 0x8000_0000 | (3 << 11);
    const status_capability_list: u32 = 0x0010_0000;
    const capability_pointer: u32 = 0x34;

    /// One capability word triple, laid out as a device would.
    const fn header(next: u32, length: u32, cfg_type: u32) -> u32 {
        cfg_type << 24 | length << 16 | next << 8 | vendor_capability as u32
    }

    fn space(overrides: &[(u32, u32)]) -> impl FnMut(u32) -> u32 + '_ {
        move |address| {
            for (at, value) in overrides {
                if address == home | at {
                    return *value;
                }
            }
            if address & !0xff != home {
                return 0xffff_ffff;
            }
            match address & 0xff {
                0 => (network_device as u32) << 16 | vendor as u32,
                4 => status_capability_list,
                _ => 0,
            }
        }
    }

    /// A function describing a common and a notify structure, as QEMU does.
    fn two_structures() -> [(u32, u32); 11] {
        [
            (4, status_capability_list),
            (capability_pointer, 0x40),
            // Common configuration in base address register 4, at 0x0000.
            (0x40, header(0x50, structure_bytes, 1)),
            (0x44, 4),
            (0x48, 0x0000),
            (0x4c, 0x1000),
            // Notify in the same register at 0x3000, multiplier 4.
            (0x50, header(0, notify_bytes, 2)),
            (0x54, 4),
            (0x58, 0x3000),
            (0x5c, 0x1000),
            (0x60, 4),
        ]
    }

    #[test]
    fn the_common_and_notify_structures_decode_with_their_registers() {
        let chain = two_structures();
        let (common, count) = find(home, structure_kind::common, space(&chain));
        assert_eq!(count, 1);
        assert_eq!(
            common,
            Some(structure {
                kind: structure_kind::common,
                bar: 4,
                offset: 0x0000,
                length: 0x1000,
                notify_multiplier: None
            })
        );
        let (notify, count) = find(home, structure_kind::notify, space(&chain));
        assert_eq!(count, 1);
        assert_eq!(
            notify,
            Some(structure {
                kind: structure_kind::notify,
                bar: 4,
                offset: 0x3000,
                length: 0x1000,
                notify_multiplier: Some(4)
            })
        );
    }

    #[test]
    fn a_structure_the_function_does_not_describe_is_absent() {
        let chain = two_structures();
        let (device, count) = find(home, structure_kind::device, space(&chain));
        assert_eq!(device, None);
        assert_eq!(count, 0);
    }

    #[test]
    fn the_notify_multiplier_belongs_only_to_notify() {
        // A common capability long enough to hold a multiplier still must not
        // report one, because the field is not defined for it.
        let chain = [
            (4, status_capability_list),
            (capability_pointer, 0x40),
            (0x40, header(0, notify_bytes, 1)),
            (0x44, 1),
            (0x48, 0x20),
            (0x4c, 0x40),
            (0x50, 0xdead_beef),
        ];
        let (common, _) = find(home, structure_kind::common, space(&chain));
        assert_eq!(common.unwrap().notify_multiplier, None);
    }

    #[test]
    fn a_capability_too_short_for_its_fields_is_refused() {
        // Fifteen bytes cannot hold the sixteen a structure needs.
        let short = [
            (4, status_capability_list),
            (capability_pointer, 0x40),
            (0x40, header(0, structure_bytes - 1, 1)),
            (0x44, 1),
            (0x48, 0x20),
            (0x4c, 0x40),
        ];
        assert_eq!(find(home, structure_kind::common, space(&short)).0, None);
        // A notify capability needs four more bytes than any other kind, so
        // one sized for a plain structure is refused as notify.
        let notify_short = [
            (4, status_capability_list),
            (capability_pointer, 0x40),
            (0x40, header(0, structure_bytes, 2)),
            (0x44, 1),
            (0x48, 0x20),
            (0x4c, 0x40),
            (0x50, 4),
        ];
        assert_eq!(
            find(home, structure_kind::notify, space(&notify_short)).0,
            None
        );
    }

    #[test]
    fn an_unknown_type_and_an_absent_register_are_refused() {
        let unknown = [
            (4, status_capability_list),
            (capability_pointer, 0x40),
            (0x40, header(0, structure_bytes, 6)),
            (0x44, 1),
            (0x48, 0x20),
            (0x4c, 0x40),
        ];
        // Type 6 is not defined, so nothing is reported for any kind.
        for kind in [
            structure_kind::common,
            structure_kind::notify,
            structure_kind::device,
        ] {
            assert_eq!(find(home, kind, space(&unknown)).0, None);
        }
        // A header has six base address registers, so register 6 is not one.
        let absent = [
            (4, status_capability_list),
            (capability_pointer, 0x40),
            (0x40, header(0, structure_bytes, 1)),
            (0x44, bar_count),
            (0x48, 0x20),
            (0x4c, 0x40),
        ];
        assert_eq!(find(home, structure_kind::common, space(&absent)).0, None);
    }

    #[test]
    fn an_empty_or_wrapping_region_is_refused() {
        let empty = [
            (4, status_capability_list),
            (capability_pointer, 0x40),
            (0x40, header(0, structure_bytes, 1)),
            (0x44, 1),
            (0x48, 0x20),
            (0x4c, 0),
        ];
        assert_eq!(find(home, structure_kind::common, space(&empty)).0, None);
        // An end past the offset it is measured in reaches nothing.
        let wrapping = [
            (4, status_capability_list),
            (capability_pointer, 0x40),
            (0x40, header(0, structure_bytes, 1)),
            (0x44, 1),
            (0x48, 0xffff_ff00),
            (0x4c, 0x200),
        ];
        assert_eq!(find(home, structure_kind::common, space(&wrapping)).0, None);
        // The largest region that still ends inside the offset is kept.
        let exact = [
            (4, status_capability_list),
            (capability_pointer, 0x40),
            (0x40, header(0, structure_bytes, 1)),
            (0x44, 1),
            (0x48, 0xffff_ff00),
            (0x4c, 0x100),
        ];
        assert_eq!(
            find(home, structure_kind::common, space(&exact))
                .0
                .map(|s| s.length),
            Some(0x100)
        );
    }

    #[test]
    fn two_structures_of_one_kind_are_counted_not_hidden() {
        let twice = [
            (4, status_capability_list),
            (capability_pointer, 0x40),
            (0x40, header(0x50, structure_bytes, 1)),
            (0x44, 1),
            (0x48, 0x20),
            (0x4c, 0x40),
            (0x50, header(0, structure_bytes, 1)),
            (0x54, 2),
            (0x58, 0x80),
            (0x5c, 0x40),
        ];
        let (first, count) = find(home, structure_kind::common, space(&twice));
        assert_eq!(count, 2, "a second description was hidden");
        assert_eq!(first.unwrap().bar, 1, "the first description was not kept");
    }

    #[test]
    fn an_invalid_capability_does_not_hide_a_later_valid_one() {
        let after_bad = [
            (4, status_capability_list),
            (capability_pointer, 0x40),
            // Refused for an absent register, and must not end the search.
            (0x40, header(0x50, structure_bytes, 1)),
            (0x44, bar_count),
            (0x48, 0x20),
            (0x4c, 0x40),
            (0x50, header(0, structure_bytes, 1)),
            (0x54, 2),
            (0x58, 0x80),
            (0x5c, 0x40),
        ];
        let (found, count) = find(home, structure_kind::common, space(&after_bad));
        assert_eq!(count, 1);
        assert_eq!(found.unwrap().bar, 2);
    }

    #[test]
    fn a_function_describing_nothing_reports_nothing() {
        let bare = [(4, 0u32)];
        assert_eq!(find(home, structure_kind::common, space(&bare)), (None, 0));
    }
}
