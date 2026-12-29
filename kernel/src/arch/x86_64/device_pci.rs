//! A bounded, read-only PCI layer for one explicitly identified device
//! function. Unlike the display snapshot, this exposes base address registers
//! and the capability list, because a device driver cannot find its registers
//! without them. It still performs no configuration-data port writes, so it
//! cannot size a region, enable decoding or become a bus master. Granting a
//! device those is a separate decision with a separate record.
//!
//! Every entry point is a total function over an injected reader, so the decode
//! is tested against synthetic configuration space with no hardware present.

/// Enable bit and a fully formed, aligned bus/device/function selector.
const selector: u32 = 0x8000_0000;
const slot_stride: u32 = 1 << 11;
const function_stride: u32 = 1 << 8;
const slot_count: u32 = 256 * 32;
const function_count: u32 = 8;
const multifunction: u32 = 0x0080_0000;
/// Configuration space is 256 bytes, so a capability chain cannot visit more
/// than 48 distinct aligned offsets above the 64-byte header. The bound is what
/// makes a malformed or circular chain terminate rather than hang the boot.
const capability_limit: u32 = 48;
const capability_first: u32 = 0x40;
/// The most capabilities of one identifier that `capabilities` reports. Virtio
/// defines six configuration structure types, so this leaves room to spare.
pub(super) const capability_capacity: usize = 16;
const capability_pointer: u32 = 0x34;
const status_capability_list: u32 = 0x0010_0000;
const first_bar: u32 = 0x10;
/// Type-zero headers carry six base address registers.
pub(super) const bar_count: u32 = 6;

/// Which address space a base address register decodes into.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum bar_kind {
    /// A 32-bit memory region.
    memory32,
    /// A 64-bit memory region, which consumes this register and the next.
    memory64,
    /// A port region.
    port,
}

/// One decoded base address register. The size is deliberately absent: it is
/// only observable by writing all ones and reading the result back, which this
/// module does not do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct bar_region {
    pub(super) kind: bar_kind,
    pub(super) base: u64,
    pub(super) prefetchable: bool,
}

/// The outcome of looking for one device. Ambiguity and instability are
/// distinct from absence so that a caller cannot treat either as "not present"
/// and carry on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum located {
    /// Exactly one matching function, as an aligned selector base.
    one(u32),
    /// No function carried the identity.
    none,
    /// More than one function carried it, which no caller here can resolve.
    ambiguous,
    /// A function changed or vanished while it was being read.
    unstable,
}

fn present(id: u32) -> bool {
    !matches!(id & 0xffff, 0 | 0xffff)
}

const fn identity(vendor: u16, device: u16) -> u32 {
    (device as u32) << 16 | vendor as u32
}

/// Find the one function carrying `vendor` and `device`. Scans segment zero
/// only, and consults function 1..8 of a slot only when its first function
/// claims to be multifunction, which keeps an absent slot to a single read.
pub(super) fn locate(vendor: u16, device: u16, mut read: impl FnMut(u32) -> u32) -> located {
    let wanted = identity(vendor, device);
    let mut found = located::none;
    for slot in 0..slot_count {
        let base = selector | (slot * slot_stride);
        let first = read(base);
        if !present(first) {
            continue;
        }
        let header = read(base | 12);
        let functions = if header & multifunction != 0 {
            function_count
        } else {
            1
        };
        for function in 0..functions {
            let address = base | (function * function_stride);
            let id = if function == 0 { first } else { read(address) };
            if !present(id) || id != wanted {
                continue;
            }
            // Only a type-zero header has six base address registers; a bridge
            // lays out the same offsets differently and is not a device here.
            let kind = if function == 0 {
                header
            } else {
                read(address | 12)
            };
            if kind & 0x007f_0000 != 0 {
                continue;
            }
            // Discard a function that changed under the read, so a caller never
            // receives a selector for an identity that is no longer there.
            if read(address) != id {
                return located::unstable;
            }
            if found != located::none {
                return located::ambiguous;
            }
            found = located::one(address);
        }
    }
    found
}

/// Decode one base address register of a located type-zero function.
/// Returns `None` for an out-of-range index, an unassigned register, a
/// reserved memory type, or a 64-bit register with no room for its upper half.
pub(super) fn bar(
    address: u32,
    index: u32,
    mut read: impl FnMut(u32) -> u32,
) -> Option<bar_region> {
    if index >= bar_count {
        return None;
    }
    let raw = read(address | (first_bar + index * 4));
    if raw & 1 != 0 {
        let base = (raw & !0x3) as u64;
        // An unassigned register reads as zero, which is not an address.
        if base == 0 {
            return None;
        }
        return Some(bar_region {
            kind: bar_kind::port,
            base,
            prefetchable: false,
        });
    }
    let prefetchable = raw & 8 != 0;
    let low = (raw & !0xf) as u64;
    match (raw >> 1) & 3 {
        0 => {
            if low == 0 {
                return None;
            }
            Some(bar_region {
                kind: bar_kind::memory32,
                base: low,
                prefetchable,
            })
        }
        2 => {
            // The upper half lives in the following register, so the last
            // register cannot begin a 64-bit region.
            if index + 1 >= bar_count {
                return None;
            }
            let high = read(address | (first_bar + (index + 1) * 4)) as u64;
            let base = high << 32 | low;
            if base == 0 {
                return None;
            }
            Some(bar_region {
                kind: bar_kind::memory64,
                base,
                prefetchable,
            })
        }
        _ => None,
    }
}

/// Visit each capability in the chain until `visit` returns false. The walk is
/// bounded, so a chain that points at itself or at the header terminates
/// instead of spinning.
fn walk(address: u32, read: &mut impl FnMut(u32) -> u32, mut visit: impl FnMut(u32, u32) -> bool) {
    // Without the status bit the pointer is not meaningful, so it is not read.
    if read(address | 4) & status_capability_list == 0 {
        return;
    }
    let mut offset = read(address | capability_pointer) & 0xfc;
    let mut remaining = capability_limit;
    while remaining > 0 {
        // A capability cannot live inside the 64-byte header, and a zero
        // pointer ends the chain.
        if offset < capability_first {
            return;
        }
        let word = read(address | offset);
        if !visit(offset, word) {
            return;
        }
        offset = (word >> 8) & 0xfc;
        remaining -= 1;
    }
}

/// Find the first capability with `id`, as its aligned offset in configuration
/// space. Stops at the match rather than walking the rest of the chain.
pub(super) fn capability(address: u32, id: u8, mut read: impl FnMut(u32) -> u32) -> Option<u32> {
    let mut found = None;
    walk(address, &mut read, |offset, word| {
        if word & 0xff == id as u32 {
            found = Some(offset);
            return false;
        }
        true
    });
    found
}

/// Find every capability with `id`. A device may describe itself with several
/// capabilities of one identifier, distinguished by a field inside each —
/// virtio does, with one vendor capability per configuration structure — so
/// the first match is not enough to identify any of them.
///
/// Returns the offsets and how many were written. A chain carrying more than
/// `capability_capacity` of one identifier is reported up to the capacity
/// rather than growing a buffer this kernel has no heap for.
pub(super) fn capabilities(
    address: u32,
    id: u8,
    mut read: impl FnMut(u32) -> u32,
) -> ([u32; capability_capacity], usize) {
    let mut found = [0; capability_capacity];
    let mut count = 0;
    walk(address, &mut read, |offset, word| {
        if word & 0xff == id as u32 && count < capability_capacity {
            found[count] = offset;
            count += 1;
        }
        true
    });
    (found, count)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A virtio network function at bus 0, device 3, function 0.
    const virtio_vendor: u16 = 0x1af4;
    const virtio_network: u16 = 0x1041;
    const at_slot: u32 = 3;

    fn base_of(slot: u32, function: u32) -> u32 {
        selector | (slot * slot_stride) | (function * function_stride)
    }

    /// Synthetic configuration space: absent everywhere except one function.
    fn one_device(overrides: &[(u32, u32)]) -> impl FnMut(u32) -> u32 + '_ {
        let home = base_of(at_slot, 0);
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
                0 => identity(virtio_vendor, virtio_network),
                4 => 0,
                8 => 0x0200_0000,
                12 => 0,
                _ => 0,
            }
        }
    }

    #[test]
    fn one_matching_function_is_found_and_a_different_identity_is_not() {
        assert_eq!(
            locate(virtio_vendor, virtio_network, one_device(&[])),
            located::one(base_of(at_slot, 0))
        );
        assert_eq!(
            locate(virtio_vendor, 0x1000, one_device(&[])),
            located::none
        );
        assert_eq!(
            locate(0x8086, virtio_network, one_device(&[])),
            located::none
        );
    }

    #[test]
    fn an_absent_slot_costs_one_read_and_a_single_function_device_costs_no_probe() {
        let mut reads = 0;
        let mut seen_second_function = false;
        let home = base_of(at_slot, 0);
        let found = locate(virtio_vendor, virtio_network, |address| {
            reads += 1;
            if address == home | function_stride {
                seen_second_function = true;
            }
            one_device(&[])(address)
        });
        assert_eq!(found, located::one(home));
        // Every absent slot is one read; the present one adds header, identity
        // recheck and nothing else.
        assert_eq!(reads, slot_count as usize + 2);
        assert!(!seen_second_function, "probed a function the header denied");
    }

    #[test]
    fn a_multifunction_header_exposes_a_later_function() {
        let home = base_of(at_slot, 0);
        let wanted = base_of(at_slot, 2);
        let found = locate(virtio_vendor, virtio_network, |address| {
            if address == home {
                return identity(virtio_vendor, 0x1000);
            }
            if address == home | 12 {
                return multifunction;
            }
            if address == wanted || address == wanted | 12 {
                return if address == wanted {
                    identity(virtio_vendor, virtio_network)
                } else {
                    0
                };
            }
            if address & !0xff == home || address & !0xff == wanted {
                return 0;
            }
            0xffff_ffff
        });
        assert_eq!(found, located::one(wanted));
    }

    #[test]
    fn two_matching_functions_are_ambiguous_rather_than_the_first() {
        let home = base_of(at_slot, 0);
        let found = locate(virtio_vendor, virtio_network, |address| {
            let slot_base = address & !(function_stride * function_count - 1);
            if slot_base == home || slot_base == base_of(at_slot + 1, 0) {
                return match address & 0xff {
                    0 => identity(virtio_vendor, virtio_network),
                    8 => 0x0200_0000,
                    _ => 0,
                };
            }
            0xffff_ffff
        });
        assert_eq!(found, located::ambiguous);
    }

    #[test]
    fn a_function_that_changes_under_the_read_is_unstable_not_present() {
        let mut first = true;
        let home = base_of(at_slot, 0);
        let found = locate(virtio_vendor, virtio_network, |address| {
            if address == home {
                if first {
                    first = false;
                    return identity(virtio_vendor, virtio_network);
                }
                return 0xffff_ffff;
            }
            if address & !0xff == home {
                return 0;
            }
            0xffff_ffff
        });
        assert_eq!(found, located::unstable);
    }

    #[test]
    fn a_bridge_header_is_not_a_device() {
        assert_eq!(
            locate(
                virtio_vendor,
                virtio_network,
                one_device(&[(12, 0x0001_0000)])
            ),
            located::none
        );
    }

    #[test]
    fn bars_decode_each_kind_and_reject_the_reserved_type() {
        let home = base_of(at_slot, 0);
        let mut read = one_device(&[
            (first_bar, 0x0000_c001),
            (first_bar + 4, 0xfebf_0000),
            (first_bar + 8, 0xfe00_000c),
            (first_bar + 12, 0x0000_0001),
            (first_bar + 16, 0xfe90_0006),
        ]);
        assert_eq!(
            bar(home, 0, &mut read),
            Some(bar_region {
                kind: bar_kind::port,
                base: 0xc000,
                prefetchable: false
            })
        );
        assert_eq!(
            bar(home, 1, &mut read),
            Some(bar_region {
                kind: bar_kind::memory32,
                base: 0xfebf_0000,
                prefetchable: false
            })
        );
        // Prefetchable 64-bit, upper half in the following register.
        assert_eq!(
            bar(home, 2, &mut read),
            Some(bar_region {
                kind: bar_kind::memory64,
                base: 0x0000_0001_fe00_0000,
                prefetchable: true
            })
        );
        // Type 3 is reserved and must not be guessed at.
        assert_eq!(bar(home, 4, &mut read), None);
    }

    #[test]
    fn an_unassigned_bar_and_an_out_of_range_index_are_refused() {
        let home = base_of(at_slot, 0);
        let mut read = one_device(&[]);
        assert_eq!(bar(home, 0, &mut read), None, "zero is not an address");
        assert_eq!(bar(home, bar_count, &mut read), None);
        assert_eq!(bar(home, u32::MAX, &mut read), None);
        // A 64-bit region cannot begin in the last register, because its upper
        // half would fall outside the header.
        let mut last = one_device(&[(first_bar + 20, 0xfe00_0004)]);
        assert_eq!(bar(home, bar_count - 1, &mut last), None);
    }

    #[test]
    fn a_capability_is_found_only_when_the_status_bit_claims_a_list() {
        let home = base_of(at_slot, 0);
        let chain = [
            (4, status_capability_list),
            (capability_pointer, 0x40),
            (0x40, 0x0000_5009),
            (0x50, 0x0000_0011),
        ];
        assert_eq!(capability(home, 0x09, one_device(&chain)), Some(0x40));
        assert_eq!(capability(home, 0x11, one_device(&chain)), Some(0x50));
        assert_eq!(capability(home, 0x12, one_device(&chain)), None);
        // Without the status bit the pointer is not meaningful and is not read.
        let mut denied = chain.to_vec();
        denied[0] = (4, 0);
        assert_eq!(capability(home, 0x09, one_device(&denied)), None);
    }

    #[test]
    fn every_capability_of_one_identifier_is_reported_in_chain_order() {
        let home = base_of(at_slot, 0);
        // Three vendor capabilities with one other identifier between them,
        // which is what a virtio function's chain looks like.
        let chain = [
            (4, status_capability_list),
            (capability_pointer, 0x40),
            (0x40, 0x0000_5009),
            (0x50, 0x0000_6011),
            (0x60, 0x0000_7009),
            (0x70, 0x0000_0009),
        ];
        let (found, count) = capabilities(home, 0x09, one_device(&chain));
        assert_eq!(count, 3);
        assert_eq!(&found[..count], &[0x40, 0x60, 0x70]);
        // The single-match helper still stops at the first one.
        assert_eq!(capability(home, 0x09, one_device(&chain)), Some(0x40));
        let (power, powers) = capabilities(home, 0x11, one_device(&chain));
        assert_eq!(&power[..powers], &[0x50]);
        let (absent, none) = capabilities(home, 0x12, one_device(&chain));
        assert_eq!(none, 0);
        assert_eq!(absent, [0; capability_capacity]);
    }

    #[test]
    fn more_capabilities_than_the_capacity_are_reported_up_to_it() {
        let home = base_of(at_slot, 0);
        // A chain of capability_capacity + 4 entries, all the same identifier.
        // Sized as an array because the kernel has no allocator, in tests or
        // anywhere else.
        const total: usize = capability_capacity + 4;
        let mut chain = [(0u32, 0u32); total + 2];
        chain[0] = (4, status_capability_list);
        chain[1] = (capability_pointer, 0x40);
        for step in 0..total {
            let here = 0x40 + (step as u32) * 4;
            let next = if step + 1 == total { 0 } else { here + 4 };
            chain[step + 2] = (here, next << 8 | 0x09);
        }
        let (found, count) = capabilities(home, 0x09, one_device(&chain));
        assert_eq!(count, capability_capacity, "capacity was exceeded");
        assert_eq!(found[0], 0x40);
        assert_eq!(
            found[capability_capacity - 1],
            0x40 + (capability_capacity as u32 - 1) * 4
        );
    }

    #[test]
    fn a_circular_chain_does_not_fill_the_capacity_forever() {
        let home = base_of(at_slot, 0);
        let loops = [
            (4, status_capability_list),
            (capability_pointer, 0x40),
            (0x40, 0x0000_5009),
            (0x50, 0x0000_4009),
        ];
        let mut reads = 0;
        let (_, count) = capabilities(home, 0x09, |address| {
            reads += 1;
            one_device(&loops)(address)
        });
        // The walk is bounded, so a two-entry loop fills the capacity and
        // stops rather than spinning; what matters is that it returns at all.
        assert!(count <= capability_capacity);
        assert!(reads <= 50, "walk was not bounded: {reads} reads");
    }

    #[test]
    fn a_circular_or_header_pointing_chain_terminates() {
        let home = base_of(at_slot, 0);
        // 0x40 points at 0x50, which points back at 0x40.
        let loops = [
            (4, status_capability_list),
            (capability_pointer, 0x40),
            (0x40, 0x0000_5009),
            (0x50, 0x0000_4011),
        ];
        let mut reads = 0;
        let found = capability(home, 0x99, |address| {
            reads += 1;
            one_device(&loops)(address)
        });
        assert_eq!(found, None);
        // A literal bound, so widening capability_limit cannot widen the
        // assertion along with it and leave the walk unbounded in practice.
        assert!(reads <= 50, "walk was not bounded: {reads} reads");
        // A chain that points into the header stops rather than reading it.
        // The sought id is the low byte of the word that the header offset
        // would yield, so a missing bound check returns Some(0x04) here
        // instead of failing to find anything for an unrelated reason.
        let into_header = [
            (4, status_capability_list),
            (capability_pointer, 0x40),
            (0x40, 0x0000_0409),
        ];
        assert_eq!(
            status_capability_list & 0xff,
            0,
            "fixture assumes a zero low byte"
        );
        assert_eq!(capability(home, 0x00, one_device(&into_header)), None);
    }
}
