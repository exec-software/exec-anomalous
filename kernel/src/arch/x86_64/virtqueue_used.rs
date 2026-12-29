//! What a device says it has finished with.
//!
//! The used ring is the device's half of a virtqueue. Where the available ring
//! carries descriptor indices this kernel is offering, the used ring carries
//! the ones the device has finished with, each paired with how many bytes it
//! wrote. It is the only place a device reports back without being asked, and
//! so the only evidence available that a device read the descriptors at all.
//!
//! Everything read here was written by the device into this kernel's memory,
//! which makes it the first input in this sequence that an outside party
//! chose. A descriptor index out of range or a length longer than the buffer
//! are both things a device can report, so both are checked rather than
//! carried into arithmetic.

use super::device_memory::device_window;
use super::virtqueue::queue_layout;

/// Field offsets within the used ring, from the specification.
const used_flags: u32 = 0;
const used_index: u32 = 2;
const used_ring: u32 = 4;
/// Each entry is a 32-bit descriptor index then a 32-bit length.
const used_entry_stride: u32 = 8;
const used_entry_id: u32 = 0;
const used_entry_length: u32 = 4;

/// One completion, as the device reported it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct completion {
    /// Which descriptor the device finished with.
    pub(super) descriptor: u16,
    /// How many bytes the device wrote into it. Zero for a buffer the device
    /// only read, which is what a transmitted frame reports.
    pub(super) written: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum used_error {
    /// The ring could not be read where the layout says it is.
    unreadable,
    /// The device named a descriptor this queue does not have.
    descriptor_out_of_range,
    /// The device claims to have written more than the buffer holds.
    length_too_long,
}

/// How far the device has got: the number of entries it has ever published.
///
/// This wraps at sixteen bits and is not reduced modulo the queue size, which
/// is what the specification says and what makes it usable as a count.
pub(super) fn published(laid: &queue_layout, window: &device_window) -> Option<u16> {
    window.read16(laid.used_offset + used_index)
}

/// The flags the device set on its ring, whose only defined bit asks the
/// driver not to notify. Read so a caller can report it rather than guess.
pub(super) fn flags(laid: &queue_layout, window: &device_window) -> Option<u16> {
    window.read16(laid.used_offset + used_flags)
}

/// Read the entry at `position` in the ring.
///
/// `position` is a slot, not an index: the caller reduces the device's index
/// modulo the queue size, because the ring holds exactly that many slots and
/// the index does not wrap with it.
pub(super) fn entry(
    laid: &queue_layout,
    window: &device_window,
    position: u16,
    buffer_length: u32,
) -> Result<completion, used_error> {
    if position >= laid.size {
        return Err(used_error::descriptor_out_of_range);
    }
    let at = laid.used_offset + used_ring + u32::from(position) * used_entry_stride;
    let (Some(id), Some(written)) = (
        window.read32(at + used_entry_id),
        window.read32(at + used_entry_length),
    ) else {
        return Err(used_error::unreadable);
    };
    // The device chose both of these. A descriptor index past the table would
    // otherwise be carried straight into addressing a descriptor that is not
    // there, and a length past the buffer into reading what follows it.
    if id >= u32::from(laid.size) {
        return Err(used_error::descriptor_out_of_range);
    }
    if written > buffer_length {
        return Err(used_error::length_too_long);
    }
    Ok(completion {
        descriptor: id as u16,
        written,
    })
}

/// How a refusal is named in the record the kernel writes.
pub(super) const fn used_named(error: used_error) -> &'static str {
    match error {
        used_error::unreadable => "unreadable",
        used_error::descriptor_out_of_range => "descriptor_out_of_range",
        used_error::length_too_long => "length_too_long",
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use std::vec;

    use super::super::virtqueue::layout;

    /// A window over host memory with a used ring the test writes itself,
    /// standing in for what a device would have written.
    fn ring(size: u16) -> (queue_layout, vec::Vec<u32>) {
        let laid = layout(size).unwrap();
        (laid, vec![0u32; (laid.total_length as usize).div_ceil(4)])
    }

    fn put(window: &device_window, laid: &queue_layout, slot: u16, id: u32, written: u32) {
        let at = laid.used_offset + used_ring + u32::from(slot) * used_entry_stride;
        assert!(window.write32(at, id));
        assert!(window.write32(at + 4, written));
    }

    #[test]
    fn nothing_published_reads_as_nothing() {
        let (laid, mut backing) = ring(64);
        let window = device_window::over(&mut backing, laid.total_length);
        assert_eq!(published(&laid, &window), Some(0));
        assert_eq!(flags(&laid, &window), Some(0));
    }

    #[test]
    fn a_completion_is_read_from_the_slot_the_specification_puts_it_in() {
        let (laid, mut backing) = ring(64);
        let window = device_window::over(&mut backing, laid.total_length);
        // A transmitted frame: the device read the buffer and wrote nothing.
        put(&window, &laid, 0, 0, 0);
        assert_eq!(
            entry(&laid, &window, 0, 4096),
            Ok(completion {
                descriptor: 0,
                written: 0
            })
        );
        // A received packet in a later slot, with a length inside the buffer.
        put(&window, &laid, 3, 7, 1514);
        assert_eq!(
            entry(&laid, &window, 3, 4096),
            Ok(completion {
                descriptor: 7,
                written: 1514
            })
        );
        // Reading one slot does not disturb another.
        assert_eq!(
            entry(&laid, &window, 0, 4096),
            Ok(completion {
                descriptor: 0,
                written: 0
            })
        );
    }

    #[test]
    fn a_device_naming_a_descriptor_this_queue_does_not_have_is_refused() {
        let (laid, mut backing) = ring(16);
        let window = device_window::over(&mut backing, laid.total_length);
        // The last descriptor is the last that exists; one past it is not.
        put(&window, &laid, 0, 15, 0);
        assert!(entry(&laid, &window, 0, 4096).is_ok());
        put(&window, &laid, 0, 16, 0);
        assert_eq!(
            entry(&laid, &window, 0, 4096),
            Err(used_error::descriptor_out_of_range)
        );
        // A device is free to write nonsense; this is what that looks like.
        put(&window, &laid, 0, u32::MAX, 0);
        assert_eq!(
            entry(&laid, &window, 0, 4096),
            Err(used_error::descriptor_out_of_range)
        );
        // And a slot past the ring is the caller's error, refused the same way
        // rather than read from memory the ring does not cover.
        put(&window, &laid, 0, 0, 0);
        assert_eq!(
            entry(&laid, &window, 16, 4096),
            Err(used_error::descriptor_out_of_range)
        );
    }

    #[test]
    fn a_device_claiming_to_have_written_more_than_the_buffer_holds_is_refused() {
        let (laid, mut backing) = ring(16);
        let window = device_window::over(&mut backing, laid.total_length);
        // Exactly the buffer is allowed; one byte more is not. A caller that
        // trusted this would read past the buffer it allocated.
        put(&window, &laid, 0, 0, 4096);
        assert_eq!(
            entry(&laid, &window, 0, 4096),
            Ok(completion {
                descriptor: 0,
                written: 4096
            })
        );
        put(&window, &laid, 0, 0, 4097);
        assert_eq!(
            entry(&laid, &window, 0, 4096),
            Err(used_error::length_too_long)
        );
        put(&window, &laid, 0, 0, u32::MAX);
        assert_eq!(
            entry(&laid, &window, 0, 4096),
            Err(used_error::length_too_long)
        );
    }

    #[test]
    fn a_ring_outside_the_window_is_refused_rather_than_read() {
        let (laid, mut backing) = ring(16);
        // A window that stops before the used ring: every read of it fails,
        // and none of them reads whatever lies past the window instead.
        let short = device_window::over(&mut backing, laid.used_offset);
        assert_eq!(published(&laid, &short), None);
        assert_eq!(flags(&laid, &short), None);
        assert_eq!(entry(&laid, &short, 0, 4096), Err(used_error::unreadable));
    }

    #[test]
    fn every_refusal_is_named_distinctly() {
        let named = [
            used_error::unreadable,
            used_error::descriptor_out_of_range,
            used_error::length_too_long,
        ];
        for (index, error) in named.iter().enumerate() {
            assert!(!used_named(*error).is_empty());
            for other in &named[index + 1..] {
                assert_ne!(used_named(*error), used_named(*other));
            }
        }
    }
}
