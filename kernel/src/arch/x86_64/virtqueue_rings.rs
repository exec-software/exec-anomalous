//! Describe the memory a device may write into, and offer it.
//!
//! The queue installed in `virtqueue_install` is empty: three structures at
//! addresses the device has confirmed, holding nothing. This fills the first
//! of them and publishes entries in the second, which is the first time this
//! kernel puts data somewhere a device will read rather than telling it an
//! address.
//!
//! Two properties decide the shape of this module.
//!
//! The ordering is a publication, not a sequence of writes. A descriptor is
//! not offered because it was written; it is offered when the available ring's
//! index counts it. So every descriptor and every ring entry is written first,
//! the writes are fenced, and only then does the index move. A device that
//! reads the index at any moment sees either the entries that were there
//! before or all of the new ones, never a half-filled ring.
//!
//! The buffers are described as device-writable. A receive queue exists for
//! the device to put packets in, so each descriptor carries the write flag,
//! and that flag is the whole difference between memory the device may change
//! and memory it may only read. Getting it wrong in the other direction would
//! hand the device a buffer it is entitled to overwrite and this kernel
//! believes it owns.
//!
//! Nothing here sets `DRIVER_OK` or notifies the device, so the entries sit
//! unread: the specification forbids a device from touching a queue before the
//! driver declares itself ready.
//!
//! Unlike the registers the earlier steps wrote, these three structures are
//! this kernel's own identity-mapped memory. A write that the window admits
//! always lands, so nothing here reads a value back to confirm it: that check
//! belonged to a device that might keep something other than what it was
//! given, and repeating it against RAM would only add a refusal no input can
//! reach.

use super::device_memory::device_window;
use super::virtqueue::queue_layout;

/// Field offsets within one descriptor, which the specification fixes.
const descriptor_address: u32 = 0;
pub(super) const descriptor_length: u32 = 8;
const descriptor_flags: u32 = 12;
const descriptor_next: u32 = 14;
/// Bytes per descriptor, repeated from the layout it must agree with.
/// How far apart two descriptors sit. Public because a driver with more than
/// one buffer in a queue has to say which one it means.
pub(super) const descriptor_stride: u32 = 16;

/// Offsets within the available ring: a flags word, then the index, then the
/// array of descriptor indices.
const available_flags: u32 = 0;
const available_index: u32 = 2;
const available_ring: u32 = 4;
/// Each available-ring entry is one 16-bit descriptor index.
const available_entry_bytes: u32 = 2;

/// The descriptor is one the device may write into. Without it a buffer is
/// read-only to the device, which is what a transmit descriptor wants and the
/// opposite of what a receive descriptor does.
pub(super) const device_writable: u16 = 2;

/// One buffer offered to the device.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct buffer {
    pub(super) address: u64,
    pub(super) length: u32,
    /// Whether the device may write into this buffer.
    ///
    /// This is the difference between a buffer the device fills and one it
    /// reads. A receive buffer is writable: the device puts a packet there. A
    /// transmit buffer is not: it holds bytes this kernel wrote and the
    /// device is only to read them. Marking a transmit buffer writable would
    /// invite the device to overwrite the frame it was asked to send, and
    /// marking a receive buffer read-only leaves the device nowhere to put
    /// what arrives, so neither direction has a safe default and every
    /// caller states which it means.
    pub(super) writable: bool,
}

/// What was published, so the caller can report it rather than assume it.
///
/// `available_index` is set to the number of descriptors written, not added to
/// whatever was there. This publishes a queue's first batch, which is all this
/// kernel does with a queue so far; a driver that refills a queue the device
/// has consumed from would have to read the index and advance it, and would
/// need the used ring read first to know what is free.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct published {
    pub(super) descriptors: u16,
    /// The available ring's index after publication, which is what the device
    /// compares against to find new entries.
    pub(super) available_index: u16,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum fill_error {
    no_buffers,
    too_many_buffers,
    buffer_at_zero,
    empty_buffer,
    buffer_wraps,
    descriptor_refused,
    ring_refused,
    index_refused,
}

/// Write the descriptors without offering them.
///
/// `fill` describes buffers *and* publishes them, which is what a receive
/// queue wants: a buffer the device may write into is useful the moment it is
/// offered. A transmit queue is the other way round. Describing where the
/// frame will go is setup; offering it means "send this", and at that point
/// there is nothing in it to send. Publishing an empty frame would have the
/// device transmit nothing onto the segment.
///
/// So a sender describes its frame here and offers it later, from
/// [`network_device::send`], once there is something in it. `fill` is written
/// in terms of this, so the two cannot disagree about a descriptor's layout.
///
/// [`network_device::send`]: super::network_device::network_device::send
pub(super) fn place(
    laid: &queue_layout,
    buffers: &[buffer],
    window: &device_window,
) -> Result<(), fill_error> {
    if buffers.is_empty() {
        return Err(fill_error::no_buffers);
    }
    let count = u16::try_from(buffers.len()).map_err(|_| fill_error::too_many_buffers)?;
    if count > laid.size {
        return Err(fill_error::too_many_buffers);
    }
    // Check every buffer before writing any descriptor, so a refusal never
    // leaves the table half filled with addresses the device could be given.
    for offered in buffers {
        if offered.address == 0 {
            return Err(fill_error::buffer_at_zero);
        }
        if offered.length == 0 {
            return Err(fill_error::empty_buffer);
        }
        if offered.address.checked_add(offered.length as u64).is_none() {
            return Err(fill_error::buffer_wraps);
        }
    }
    for (index, offered) in buffers.iter().enumerate() {
        let at = laid.descriptor_offset + index as u32 * descriptor_stride;
        if !window.write64(at + descriptor_address, offered.address)
            || !window.write32(at + descriptor_length, offered.length)
            || !window.write16(
                at + descriptor_flags,
                if offered.writable { device_writable } else { 0 },
            )
            || !window.write16(at + descriptor_next, 0)
        {
            return Err(fill_error::descriptor_refused);
        }
    }
    Ok(())
}

/// Fill the descriptor table with `buffers` and offer every one of them.
///
/// Each buffer becomes one descriptor with no continuation: a receive buffer
/// of a single extent needs no chain, and a chain would mean the device could
/// follow `next` into a descriptor this kernel has not written. The ring is
/// filled from entry zero because the queue is new and its index starts there.
pub(super) fn fill(
    laid: &queue_layout,
    buffers: &[buffer],
    window: &device_window,
) -> Result<published, fill_error> {
    if buffers.is_empty() {
        return Err(fill_error::no_buffers);
    }
    let count = u16::try_from(buffers.len()).map_err(|_| fill_error::too_many_buffers)?;
    if count > laid.size {
        return Err(fill_error::too_many_buffers);
    }

    // Check every buffer before writing any descriptor, so a refusal never
    // leaves the table half filled with addresses the device could be given.
    for offered in buffers {
        if offered.address == 0 {
            return Err(fill_error::buffer_at_zero);
        }
        if offered.length == 0 {
            return Err(fill_error::empty_buffer);
        }
        if offered.address.checked_add(offered.length as u64).is_none() {
            return Err(fill_error::buffer_wraps);
        }
    }

    place(laid, buffers, window)?;

    // The ring's own flags word: no interrupt suppression. The device decides
    // whether to interrupt; this kernel is not asking it not to.
    if !window.write16(laid.available_offset + available_flags, 0) {
        return Err(fill_error::ring_refused);
    }
    for index in 0..count {
        let at = laid.available_offset + available_ring + index as u32 * available_entry_bytes;
        if !window.write16(at, index) {
            return Err(fill_error::ring_refused);
        }
    }

    // Everything the index will point at is now in memory. Order the index
    // after it: the device may read the index at any time, and the entries
    // must be there before it counts them.
    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);

    if !window.write16(laid.available_offset + available_index, count) {
        return Err(fill_error::index_refused);
    }

    Ok(published {
        descriptors: count,
        available_index: count,
    })
}

/// Offer a descriptor again, after the device has finished with it.
///
/// This is the difference between a queue that works once and a queue that
/// keeps working. `fill` publishes a queue's first batch by setting the index;
/// this appends one descriptor and advances it, which is what a driver does
/// with a buffer the device has returned.
///
/// The descriptor itself is not rewritten. A receive buffer the device filled
/// still names the same memory with the same length and the same write flag,
/// so re-offering it is a ring entry and an index, and nothing else.
///
/// Returns the index after advancing, which is what the device compares
/// against to find the new entry.
pub(super) fn republish(
    laid: &queue_layout,
    window: &device_window,
    descriptor: u16,
) -> Result<u16, fill_error> {
    if descriptor >= laid.size {
        return Err(fill_error::too_many_buffers);
    }
    let Some(index) = window.read16(laid.available_offset + available_index) else {
        return Err(fill_error::ring_refused);
    };
    // The index counts every entry ever offered and wraps at sixteen bits,
    // while the ring holds `size` slots. The specification requires a
    // power-of-two size, which is what makes the slot a plain remainder: 65536
    // is a whole number of rings, so the mapping does not shift when the index
    // wraps.
    let slot = index % laid.size;
    let at = laid.available_offset + available_ring + u32::from(slot) * available_entry_bytes;
    if !window.write16(at, descriptor) {
        return Err(fill_error::ring_refused);
    }
    // The entry has to be in place before the index admits it, for the same
    // reason `fill` fences: a device reading the index must not be sent to a
    // slot that still holds the last thing in it.
    core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst);
    let next = index.wrapping_add(1);
    if !window.write16(laid.available_offset + available_index, next) {
        return Err(fill_error::index_refused);
    }
    Ok(next)
}

/// How a refusal is named in the record the kernel writes.
pub(super) const fn fill_named(error: fill_error) -> &'static str {
    match error {
        fill_error::no_buffers => "no_buffers",
        fill_error::too_many_buffers => "too_many_buffers",
        fill_error::buffer_at_zero => "buffer_at_zero",
        fill_error::empty_buffer => "empty_buffer",
        fill_error::buffer_wraps => "buffer_wraps",
        fill_error::descriptor_refused => "descriptor_refused",
        fill_error::ring_refused => "ring_refused",
        fill_error::index_refused => "index_refused",
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::super::virtqueue::layout;
    use super::*;
    use std::vec;
    use std::vec::Vec;

    /// A window over host memory standing in for the queue's own frames.
    /// Sized from the layout so the offsets being wrong shows up as a refusal
    /// rather than as a write into a neighbouring structure.
    fn queue_memory(laid: &queue_layout) -> (Vec<u32>, u32) {
        let words = laid.total_length.div_ceil(4) as usize;
        (vec![0u32; words], words as u32 * 4)
    }

    #[test]
    fn republishing_appends_and_advances_rather_than_resetting() {
        let mut backing = vec![0u32; 2048];
        let window = device_window::over(&mut backing, 8192);
        let laid = layout(4).unwrap();
        let offered: [buffer; 4] = core::array::from_fn(|n| buffer {
            address: 0x20_0000 + n as u64 * 4096,
            length: 4096,
            writable: true,
        });
        assert_eq!(
            fill(&laid, &offered, &window),
            Ok(published {
                descriptors: 4,
                available_index: 4,
            })
        );

        let slot = |n: u32| {
            window.read16(laid.available_offset + available_ring + n * available_entry_bytes)
        };
        assert_eq!(
            (slot(0), slot(1), slot(2), slot(3)),
            (Some(0), Some(1), Some(2), Some(3))
        );

        // The device finished with descriptor 1. Offering it again writes the
        // next slot and moves the index on by one. Index 4 is slot 0, because
        // the ring holds four, so that slot is reused -- which is correct: the
        // device consumed the entry there before returning the descriptor, and
        // the index is what tells it the slot is new again.
        assert_eq!(republish(&laid, &window, 1), Ok(5));
        assert_eq!(
            (slot(0), slot(1), slot(2), slot(3)),
            (Some(1), Some(1), Some(2), Some(3))
        );
        // The next goes in slot 1, in step with the index and not with the
        // descriptor it carries.
        assert_eq!(republish(&laid, &window, 2), Ok(6));
        assert_eq!((slot(0), slot(1)), (Some(1), Some(2)));
        // The descriptor itself was never rewritten: the buffer it names and
        // the write flag it carries are the ones `fill` wrote.
        let at = laid.descriptor_offset + descriptor_stride;
        assert_eq!(window.read64(at), Some(0x20_1000));
        assert_eq!(window.read16(at + descriptor_flags), Some(device_writable));
    }

    #[test]
    fn the_slot_mapping_survives_the_index_wrapping() {
        // The index counts every entry ever offered and wraps at sixteen bits,
        // while the ring holds `size` slots. This only works because the size
        // is a power of two and divides 65536: were it not, the slot would
        // jump when the index wrapped and the device would be sent to the
        // wrong entry exactly once per wrap.
        let mut backing = vec![0u32; 2048];
        let window = device_window::over(&mut backing, 8192);
        let laid = layout(4).unwrap();
        // Set the index one short of wrapping, as a long-running queue would.
        assert!(window.write16(laid.available_offset + available_index, u16::MAX));
        assert_eq!(republish(&laid, &window, 3), Ok(0));
        // 65535 % 4 is 3, so the last entry before the wrap is the last slot.
        assert_eq!(
            window.read16(laid.available_offset + available_ring + 3 * available_entry_bytes),
            Some(3)
        );
        // And the entry after the wrap is slot 0, continuing in step.
        assert_eq!(republish(&laid, &window, 1), Ok(1));
        assert_eq!(
            window.read16(laid.available_offset + available_ring),
            Some(1)
        );
    }

    #[test]
    fn a_descriptor_this_queue_does_not_have_is_not_offered() {
        let mut backing = vec![0u32; 2048];
        let window = device_window::over(&mut backing, 8192);
        let laid = layout(4).unwrap();
        // The last descriptor exists; one past it does not. Offering it would
        // send the device to a descriptor outside the table.
        assert!(republish(&laid, &window, 3).is_ok());
        assert_eq!(
            republish(&laid, &window, 4),
            Err(fill_error::too_many_buffers)
        );
        assert_eq!(
            republish(&laid, &window, u16::MAX),
            Err(fill_error::too_many_buffers)
        );
    }

    #[test]
    fn a_ring_the_window_does_not_reach_refuses_rather_than_advancing() {
        let mut backing = vec![0u32; 2048];
        let laid = layout(4).unwrap();
        // A window stopping before the available ring: the index cannot be
        // read, so nothing is written and nothing is advanced.
        let short = device_window::over(&mut backing, laid.available_offset);
        assert_eq!(republish(&laid, &short, 0), Err(fill_error::ring_refused));
    }

    #[test]
    fn a_read_only_buffer_carries_no_write_flag() {
        // A transmit buffer holds bytes this kernel wrote. The write flag
        // would invite the device to overwrite the frame it was asked to
        // send, so its absence is the whole difference, and it is read back
        // from the specification's own offset rather than from this code.
        let mut backing = vec![0u32; 2048];
        let window = device_window::over(&mut backing, 8192);
        let laid = layout(4).unwrap();
        let sending = [buffer {
            address: 0x20_0000,
            length: 54,
            writable: false,
        }];
        assert_eq!(
            fill(&laid, &sending, &window),
            Ok(published {
                descriptors: 1,
                available_index: 1,
            })
        );
        assert_eq!(window.read16(laid.descriptor_offset + 12), Some(0));
        // The length is the frame's, not the buffer's, and the descriptor is
        // not chained.
        assert_eq!(window.read32(laid.descriptor_offset + 8), Some(54));
        assert_eq!(window.read16(laid.descriptor_offset + 14), Some(0));

        // The same buffer the other way round is writable and nothing else
        // changes, so the flag is what the direction turns on. The index is
        // set rather than advanced, so republishing one descriptor leaves it
        // at one.
        let receiving = [buffer {
            writable: true,
            ..sending[0]
        }];
        assert_eq!(
            fill(&laid, &receiving, &window),
            Ok(published {
                descriptors: 1,
                available_index: 1,
            })
        );
        assert_eq!(
            window.read16(laid.descriptor_offset + 12),
            Some(device_writable)
        );
    }

    #[test]
    fn each_buffer_becomes_one_device_writable_descriptor() {
        let laid = layout(256).unwrap();
        let (mut backing, bytes) = queue_memory(&laid);
        let window = device_window::over(&mut backing, bytes);
        let offered = [
            buffer {
                address: 0x20_0000,
                length: 2048,
                writable: true,
            },
            buffer {
                address: 0x20_1000,
                length: 1526,
                writable: true,
            },
        ];
        let done = fill(&laid, &offered, &window).expect("fill");
        assert_eq!(done.descriptors, 2);
        assert_eq!(done.available_index, 2);

        // Read the table back through the specification's own byte offsets,
        // worked out here rather than taken from the module.
        for (index, expected) in offered.iter().enumerate() {
            let at = laid.descriptor_offset + index as u32 * 16;
            assert_eq!(window.read64(at), Some(expected.address));
            assert_eq!(window.read32(at + 8), Some(expected.length));
            // The write flag, and no continuation.
            assert_eq!(window.read16(at + 12), Some(2));
            assert_eq!(window.read16(at + 14), Some(0));
        }
        // The ring names each descriptor, in order, and counts them.
        assert_eq!(window.read16(laid.available_offset), Some(0));
        assert_eq!(window.read16(laid.available_offset + 2), Some(2));
        assert_eq!(window.read16(laid.available_offset + 4), Some(0));
        assert_eq!(window.read16(laid.available_offset + 6), Some(1));
    }

    #[test]
    fn the_descriptors_are_written_before_the_index_counts_them() {
        // The index is the publication. Whatever it counts must already be in
        // memory, so a ring whose index is set must have every entry below it
        // filled in. Checked by filling and then reading only through the
        // index: every entry it counts resolves to a written descriptor.
        let laid = layout(64).unwrap();
        let (mut backing, bytes) = queue_memory(&laid);
        let window = device_window::over(&mut backing, bytes);
        let offered: Vec<buffer> = (0..8)
            .map(|n| buffer {
                address: 0x30_0000 + n * 4096,
                length: 4096,
                writable: true,
            })
            .collect();
        let done = fill(&laid, &offered, &window).expect("fill");
        let counted = window
            .read16(laid.available_offset + available_index)
            .expect("index");
        assert_eq!(counted, done.descriptors);
        for slot in 0..counted {
            let entry = window
                .read16(laid.available_offset + available_ring + slot as u32 * 2)
                .expect("ring entry");
            let at = laid.descriptor_offset + entry as u32 * 16;
            // Every descriptor the index counts holds a real buffer.
            assert_eq!(window.read64(at), Some(0x30_0000 + entry as u64 * 4096));
            assert_eq!(window.read32(at + 8), Some(4096));
            assert_eq!(window.read16(at + 12), Some(device_writable));
        }
    }

    #[test]
    fn nothing_outside_the_two_structures_is_touched() {
        // The used ring belongs to the device. Writing into it would be this
        // kernel claiming a structure it only reads.
        let laid = layout(16).unwrap();
        let (mut backing, bytes) = queue_memory(&laid);
        let window = device_window::over(&mut backing, bytes);
        fill(
            &laid,
            &[buffer {
                address: 0x40_0000,
                length: 1526,
                writable: true,
            }],
            &window,
        )
        .expect("fill");
        for offset in (laid.used_offset..laid.used_offset + laid.used_length).step_by(4) {
            assert_eq!(window.read32(offset), Some(0), "used ring at {offset:#x}");
        }
        // And the descriptors past the one offered stay empty.
        for index in 1..laid.size {
            let at = laid.descriptor_offset + index as u32 * 16;
            assert_eq!(window.read64(at), Some(0));
            assert_eq!(window.read16(at + 12), Some(0));
        }
    }

    #[test]
    fn a_queue_that_cannot_hold_the_offer_is_refused() {
        let laid = layout(4).unwrap();
        let (mut backing, bytes) = queue_memory(&laid);
        let window = device_window::over(&mut backing, bytes);
        let offered: Vec<buffer> = (0..5)
            .map(|n| buffer {
                address: 0x50_0000 + n * 4096,
                length: 4096,
                writable: true,
            })
            .collect();
        assert_eq!(
            fill(&laid, &offered, &window),
            Err(fill_error::too_many_buffers)
        );
        // Refused before anything was written.
        assert_eq!(
            window.read16(laid.available_offset + available_index),
            Some(0)
        );
        assert_eq!(window.read64(laid.descriptor_offset), Some(0));
    }

    #[test]
    fn every_refusal_is_reachable_and_named() {
        let laid = layout(16).unwrap();
        let (mut backing, bytes) = queue_memory(&laid);
        let window = device_window::over(&mut backing, bytes);

        assert_eq!(fill(&laid, &[], &window), Err(fill_error::no_buffers));

        let good = buffer {
            address: 0x60_0000,
            length: 1526,
            writable: true,
        };
        for (offered, expected) in [
            (buffer { address: 0, ..good }, fill_error::buffer_at_zero),
            (buffer { length: 0, ..good }, fill_error::empty_buffer),
            (
                buffer {
                    address: u64::MAX,
                    length: 2,
                    writable: true,
                },
                fill_error::buffer_wraps,
            ),
        ] {
            assert_eq!(fill(&laid, &[offered], &window), Err(expected));
            // Nothing was published by a refused offer.
            assert_eq!(
                window.read16(laid.available_offset + available_index),
                Some(0)
            );
        }

        // A window too short for even one descriptor refuses the table.
        let mut tiny = vec![0u32; 2];
        let eight = device_window::over(&mut tiny, 8);
        assert_eq!(
            fill(&laid, &[good], &eight),
            Err(fill_error::descriptor_refused)
        );
        // One that holds the descriptor but not the ring refuses the ring, so
        // the two refusals are told apart by where the window ends.
        let mut small = vec![0u32; 8];
        let narrow = device_window::over(&mut small, 32);
        assert_eq!(fill(&laid, &[good], &narrow), Err(fill_error::ring_refused));

        // Each refusal has a distinct name.
        let named = [
            fill_error::no_buffers,
            fill_error::too_many_buffers,
            fill_error::buffer_at_zero,
            fill_error::empty_buffer,
            fill_error::buffer_wraps,
            fill_error::descriptor_refused,
            fill_error::ring_refused,
            fill_error::index_refused,
        ];
        for (index, error) in named.iter().enumerate() {
            assert!(!fill_named(*error).is_empty());
            for other in &named[index + 1..] {
                assert_ne!(fill_named(*error), fill_named(*other));
            }
        }
    }

    #[test]
    fn a_full_queue_offers_every_descriptor() {
        // The ring must hold exactly as many entries as the queue has
        // descriptors, so offering that many is the boundary case that proves
        // the last entry lands inside the available ring and not past it.
        let laid = layout(256).unwrap();
        let (mut backing, bytes) = queue_memory(&laid);
        let window = device_window::over(&mut backing, bytes);
        let offered: Vec<buffer> = (0..256)
            .map(|n| buffer {
                address: 0x8000_0000 + n as u64 * 2048,
                length: 2048,
                writable: true,
            })
            .collect();
        let done = fill(&laid, &offered, &window).expect("fill");
        assert_eq!(done.descriptors, 256);
        let last = laid.available_offset + available_ring + 255 * 2;
        assert_eq!(window.read16(last), Some(255));
        // The last ring entry stays inside the available ring's own extent.
        assert!(last + 2 <= laid.available_offset + laid.available_length);
    }
}
