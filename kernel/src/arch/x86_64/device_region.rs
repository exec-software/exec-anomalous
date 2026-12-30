//! Measuring how large a device's region is.
//!
//! A base address register reports where a region starts but not how far it
//! goes. The extent is only observable by writing all ones to the register and
//! reading back which bits the device left clear, so unlike
//! [`super::device_pci`] this writes to configuration space.
//!
//! That write is why this is a separate module. While a device is decoding,
//! replacing its base with all ones moves its window to the top of the address
//! space, where it can answer for addresses belonging to another device or to
//! memory. So decoding is switched off before any register is written and
//! restored afterwards, and the original values are put back whatever the
//! outcome. The probe is arranged as read, restore, then decide: nothing
//! returns between disturbing the device and putting it back.
//!
//! This still does not enable decoding, and it never sets bus mastering. A
//! device that could not reach host memory before cannot reach it after.

use super::device_pci::{bar_count, bar_kind};

/// Command register bits. Clearing the first two stops the device answering
/// for its regions; the third is bus mastering, which this never touches.
const io_space: u32 = 1 << 0;
const memory_space: u32 = 1 << 1;
pub(super) const bus_master: u32 = 1 << 2;
/// The command register, where bus mastering is granted. Three copies of this
/// four exist in this tree; collapsing them onto this one is follow-up.
pub(super) const command: u32 = 4;
const first_bar: u32 = 0x10;
/// All ones, which a device answers by clearing the bits its region spans.
const probe_pattern: u32 = 0xffff_ffff;

/// A region with both of its ends known.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct region {
    pub(super) kind: bar_kind,
    pub(super) base: u64,
    pub(super) size: u64,
    pub(super) prefetchable: bool,
}

/// Read and write access to one function's configuration space.
pub(super) trait configuration_access {
    fn read(&mut self, address: u32) -> u32;
    fn write(&mut self, address: u32, value: u32);
}

/// What a register's original value says about it, before any probing.
struct described {
    kind: bar_kind,
    prefetchable: bool,
    /// The bits that hold the address, as opposed to the type.
    address_mask: u32,
}

fn describe(raw: u32) -> Option<described> {
    if raw & 1 != 0 {
        return Some(described {
            kind: bar_kind::port,
            prefetchable: false,
            address_mask: !0x3,
        });
    }
    let prefetchable = raw & 8 != 0;
    match (raw >> 1) & 3 {
        0 => Some(described {
            kind: bar_kind::memory32,
            prefetchable,
            address_mask: !0xf,
        }),
        2 => Some(described {
            kind: bar_kind::memory64,
            prefetchable,
            address_mask: !0xf,
        }),
        _ => None,
    }
}

/// A region spans the cleared low bits of the probe, so its size is one more
/// than the complement of the bits the device held.
///
/// `spanned` is what the device reported, narrowed to its address bits and
/// nothing else. Zero means the device implements no region here, which is
/// why the check happens before a narrow register's absent upper half is
/// accounted for: padding first would make an absent register look like a
/// four-gigabyte one. Anything that is not a power of two is not a region.
fn extent(spanned: u64, wide: bool) -> Option<u64> {
    if spanned == 0 {
        return None;
    }
    let size = if wide {
        (!spanned).wrapping_add(1)
    } else {
        // Complement within the register's own width, so the bits it does not
        // have are not counted as part of the region.
        ((!spanned as u32) as u64).wrapping_add(1)
    };
    if !size.is_power_of_two() {
        return None;
    }
    Some(size)
}

/// Measure one base address register of a located type-zero function.
///
/// Returns `None` for an out-of-range index, a reserved type, a register the
/// device does not implement, a 64-bit register with no room for its upper
/// half, or an extent that is not a power of two.
pub(super) fn measure(
    address: u32,
    index: u32,
    access: &mut impl configuration_access,
) -> Option<region> {
    if index >= bar_count {
        return None;
    }
    let low_at = address | (first_bar + index * 4);
    let original_low = access.read(low_at);
    let shape = describe(original_low)?;
    let wide = shape.kind == bar_kind::memory64;
    if wide && index + 1 >= bar_count {
        return None;
    }
    let high_at = address | (first_bar + (index + 1) * 4);
    let original_high = if wide { access.read(high_at) } else { 0 };

    // Stop the device answering for its regions before its base is disturbed.
    // Without this the probed window covers the top of the address space and
    // can answer for another device's addresses.
    let original_command = access.read(address | command);
    access.write(
        address | command,
        original_command & !(io_space | memory_space),
    );

    access.write(low_at, probe_pattern);
    let probe_low = access.read(low_at);
    let probe_high = if wide {
        access.write(high_at, probe_pattern);
        let value = access.read(high_at);
        access.write(high_at, original_high);
        value
    } else {
        0
    };
    access.write(low_at, original_low);
    access.write(address | command, original_command);

    // Everything below is arithmetic on what was read, so the device is
    // already back as it was no matter which way this goes.
    let masked_low = probe_low & shape.address_mask;
    let base_low = (original_low & shape.address_mask) as u64;
    let (spanned, base) = if wide {
        (
            (probe_high as u64) << 32 | masked_low as u64,
            (original_high as u64) << 32 | base_low,
        )
    } else {
        (masked_low as u64, base_low)
    };
    Some(region {
        kind: shape.kind,
        base,
        size: extent(spanned, wide)?,
        prefetchable: shape.prefetchable,
    })
}

/// Whether a sub-range named by a device lies inside a measured region.
///
/// A virtio function describes its structures as an offset and a length
/// within a register, and nothing checks that claim until the region's extent
/// is known. An empty range is refused: it names nothing a driver can reach.
pub(super) fn contains(region: &region, offset: u32, length: u32) -> bool {
    if length == 0 {
        return false;
    }
    match (offset as u64).checked_add(length as u64) {
        Some(end) => end <= region.size,
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const home: u32 = 0x8000_0000 | (5 << 11);
    const log_capacity: usize = 24;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum touch {
        read(u32, u32),
        wrote(u32, u32),
    }

    /// A function whose registers answer the probe pattern with a stored
    /// response, recording the order every access happened in.
    struct recorded {
        /// Register offset and its value, in order.
        space: [(u32, u32); 10],
        /// What each register answers while it holds the probe pattern.
        answers: [(u32, u32); 4],
        log: [Option<touch>; log_capacity],
        entries: usize,
    }

    impl recorded {
        fn new(space: &[(u32, u32)], answers: &[(u32, u32)]) -> Self {
            let mut device = Self {
                space: [(0xffff_ffff, 0); 10],
                answers: [(0xffff_ffff, 0); 4],
                log: [None; log_capacity],
                entries: 0,
            };
            for (index, entry) in space.iter().enumerate() {
                device.space[index] = *entry;
            }
            for (index, entry) in answers.iter().enumerate() {
                device.answers[index] = *entry;
            }
            device
        }

        fn at(&self, offset: u32) -> u32 {
            self.space
                .iter()
                .find(|(key, _)| *key == offset)
                .map(|(_, value)| *value)
                .unwrap_or(0)
        }

        fn touches(&self) -> impl Iterator<Item = touch> + '_ {
            self.log[..self.entries].iter().flatten().copied()
        }

        fn writes(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
            self.touches().filter_map(|entry| match entry {
                touch::wrote(offset, value) => Some((offset, value)),
                _ => None,
            })
        }

        /// Where in the recorded order a condition first holds.
        fn first_write<F: Fn(u32, u32) -> bool>(&self, when: F) -> Option<usize> {
            self.touches().position(|entry| match entry {
                touch::wrote(offset, value) => when(offset, value),
                _ => false,
            })
        }
    }

    impl configuration_access for recorded {
        fn read(&mut self, address: u32) -> u32 {
            let offset = address & 0xff;
            let value = self.at(offset);
            // A register holding the probe pattern answers with its span.
            let value = if value == probe_pattern {
                self.answers
                    .iter()
                    .find(|(key, _)| *key == offset)
                    .map(|(_, answer)| *answer)
                    .unwrap_or(0)
            } else {
                value
            };
            if self.entries < log_capacity {
                self.log[self.entries] = Some(touch::read(offset, value));
                self.entries += 1;
            }
            value
        }

        fn write(&mut self, address: u32, value: u32) {
            let offset = address & 0xff;
            if self.entries < log_capacity {
                self.log[self.entries] = Some(touch::wrote(offset, value));
                self.entries += 1;
            }
            for entry in self.space.iter_mut() {
                if entry.0 == offset {
                    entry.1 = value;
                    return;
                }
            }
        }
    }

    /// Decoding is enabled and the device is bus mastering, as firmware would
    /// leave a device it had already set up.
    const live: u32 = io_space | memory_space | bus_master | 0x0010_0000;

    /// A four-kilobyte memory region at 0xfebf0000.
    fn simple() -> recorded {
        recorded::new(
            &[(command, live), (first_bar, 0xfebf_0000)],
            &[(first_bar, 0xffff_f000)],
        )
    }

    #[test]
    fn a_memory_region_is_measured_and_the_device_put_back() {
        let mut device = simple();
        let measured = measure(home, 0, &mut device).expect("a region");
        assert_eq!(
            measured,
            region {
                kind: bar_kind::memory32,
                base: 0xfebf_0000,
                size: 4096,
                prefetchable: false
            }
        );
        assert_eq!(
            device.at(first_bar),
            0xfebf_0000,
            "the base was not restored"
        );
        assert_eq!(
            device.at(command),
            live,
            "the command register was not restored"
        );
    }

    #[test]
    fn decoding_is_off_before_the_base_is_disturbed() {
        let mut device = simple();
        measure(home, 0, &mut device).expect("a region");
        let disabled = device
            .first_write(|offset, value| {
                offset == command && value & (io_space | memory_space) == 0
            })
            .expect("decoding was never switched off");
        let disturbed = device
            .first_write(|offset, _| offset == first_bar)
            .expect("the base was never written");
        assert!(
            disabled < disturbed,
            "the base was probed while the device was still answering for it"
        );
        // And decoding comes back only after the base is back.
        let restored_base = device
            .first_write(|offset, value| offset == first_bar && value == 0xfebf_0000)
            .expect("the base was never restored");
        let restored_command = device
            .first_write(|offset, value| offset == command && value == live)
            .expect("decoding was never restored");
        assert!(
            restored_base < restored_command,
            "decoding was restored over a base that had not been put back"
        );
    }

    #[test]
    fn bus_mastering_is_never_granted() {
        let mut quiet = recorded::new(
            &[(command, 0), (first_bar, 0xfebf_0000)],
            &[(first_bar, 0xffff_f000)],
        );
        measure(home, 0, &mut quiet).expect("a region");
        assert!(
            !quiet
                .writes()
                .any(|(offset, value)| offset == command && value & bus_master != 0),
            "a device that could not reach memory was given a way to"
        );
        assert_eq!(quiet.at(command), 0);
    }

    #[test]
    fn a_sixty_four_bit_region_spans_both_halves() {
        let mut device = recorded::new(
            &[
                (command, live),
                (first_bar, 0xfe00_0004),
                (first_bar + 4, 0x0000_0001),
            ],
            &[(first_bar, 0xfffc_0000), (first_bar + 4, 0xffff_ffff)],
        );
        let measured = measure(home, 0, &mut device).expect("a region");
        assert_eq!(
            measured,
            region {
                kind: bar_kind::memory64,
                base: 0x1_fe00_0000,
                size: 0x40000,
                prefetchable: false
            }
        );
        assert_eq!(
            device.at(first_bar),
            0xfe00_0004,
            "the low half was not restored"
        );
        assert_eq!(
            device.at(first_bar + 4),
            1,
            "the upper half was not restored"
        );
    }

    #[test]
    fn a_prefetchable_region_is_reported_as_one() {
        let mut device = recorded::new(
            &[
                (command, live),
                (first_bar, 0xd000_000c),
                (first_bar + 4, 0),
            ],
            &[(first_bar, 0xf000_0000), (first_bar + 4, 0xffff_ffff)],
        );
        let measured = measure(home, 0, &mut device).expect("a region");
        assert!(measured.prefetchable);
        assert_eq!(measured.kind, bar_kind::memory64);
        assert_eq!(measured.size, 0x1000_0000);
    }

    #[test]
    fn a_port_region_is_measured_in_its_own_bits() {
        let mut device = recorded::new(
            &[(command, live), (first_bar, 0x0000_c001)],
            &[(first_bar, 0xffff_ffe1)],
        );
        let measured = measure(home, 0, &mut device).expect("a region");
        assert_eq!(
            measured,
            region {
                kind: bar_kind::port,
                base: 0xc000,
                size: 32,
                prefetchable: false
            }
        );
    }

    #[test]
    fn a_register_the_device_does_not_implement_is_absent() {
        // An unimplemented register holds every probed bit clear, which is not
        // a region of any size, least of all the whole address space.
        let mut device = recorded::new(&[(command, live), (first_bar, 0)], &[(first_bar, 0)]);
        assert_eq!(measure(home, 0, &mut device), None);
        assert_eq!(device.at(command), live, "the device was left undecoding");
    }

    #[test]
    fn an_extent_that_is_not_a_power_of_two_is_refused() {
        let mut device = recorded::new(
            &[(command, live), (first_bar, 0xfebf_0000)],
            &[(first_bar, 0xffff_3000)],
        );
        assert_eq!(measure(home, 0, &mut device), None);
        // Refused or not, the device is back as it was.
        assert_eq!(device.at(first_bar), 0xfebf_0000);
        assert_eq!(device.at(command), live);
    }

    #[test]
    fn a_reserved_type_is_refused_without_touching_the_device() {
        // Type 1 was the one-megabyte memory space and is reserved now.
        let mut device = recorded::new(&[(command, live), (first_bar, 0xfebf_0002)], &[]);
        assert_eq!(measure(home, 0, &mut device), None);
        assert_eq!(
            device.writes().count(),
            0,
            "a refused register was still probed"
        );
    }

    #[test]
    fn a_wide_register_with_no_room_for_its_upper_half_is_refused() {
        let last = first_bar + (bar_count - 1) * 4;
        let mut device = recorded::new(&[(command, live), (last, 0xfe00_0004)], &[]);
        assert_eq!(measure(home, bar_count - 1, &mut device), None);
        assert_eq!(
            device.writes().count(),
            0,
            "probed past the end of the header"
        );
    }

    #[test]
    fn an_index_past_the_header_is_refused_before_anything_is_read() {
        let mut device = simple();
        assert_eq!(measure(home, bar_count, &mut device), None);
        assert_eq!(
            device.touches().count(),
            0,
            "read a register that does not exist"
        );
    }

    #[test]
    fn a_range_is_contained_only_when_it_fits() {
        let measured = region {
            kind: bar_kind::memory32,
            base: 0xfebf_0000,
            size: 0x1000,
            prefetchable: false,
        };
        assert!(
            contains(&measured, 0, 0x1000),
            "the whole region does not fit"
        );
        assert!(contains(&measured, 0xfff, 1), "the last byte does not fit");
        assert!(!contains(&measured, 0x1000, 1), "a range past the end fits");
        assert!(
            !contains(&measured, 0xfff, 2),
            "a range overrunning the end fits"
        );
        assert!(!contains(&measured, 0, 0), "an empty range was accepted");
        assert!(
            !contains(&measured, 0xffff_ffff, 0xffff_ffff),
            "a range that wraps was accepted"
        );
    }
}
