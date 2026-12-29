//! What a split virtqueue occupies.
//!
//! A queue is three separate structures: a table of descriptors, a ring the
//! driver writes and the device reads, and a ring the device writes and the
//! driver reads. Their sizes follow from the number of descriptors, and each
//! has an alignment the specification fixes. Deciding that arithmetic here,
//! away from any allocation, means the sizes can be checked against the
//! specification rather than against whatever was allocated.
//!
//! Nothing here allocates, maps or tells a device anything.

/// Bytes per descriptor: a 64-bit address, a 32-bit length, and two 16-bit
/// fields.
const descriptor_bytes: u32 = 16;
/// Both rings carry a flags word, an index word, and a trailing event word
/// around their own array.
const ring_overhead: u32 = 6;
/// Bytes per entry in the ring the driver writes: one descriptor index.
const available_entry_bytes: u32 = 2;
/// Bytes per entry in the ring the device writes: an index and a length.
const used_entry_bytes: u32 = 8;

/// The alignments the specification fixes for a split queue.
const descriptor_alignment: u32 = 16;
const available_alignment: u32 = 2;
const used_alignment: u32 = 4;

/// A queue index is sixteen bits and the size must be a power of two, so this
/// is the largest queue that can exist.
pub(super) const largest_queue: u16 = 1 << 15;

/// Where the three structures of one queue sit and how far each reaches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct queue_layout {
    pub(super) size: u16,
    pub(super) descriptor_offset: u32,
    pub(super) descriptor_length: u32,
    pub(super) available_offset: u32,
    pub(super) available_length: u32,
    pub(super) used_offset: u32,
    pub(super) used_length: u32,
    /// Everything the three structures need when laid out together, including
    /// the padding that alignment forces between them.
    pub(super) total_length: u32,
}

const fn aligned_up(value: u32, alignment: u32) -> Option<u32> {
    match value.checked_add(alignment - 1) {
        Some(raised) => Some(raised & !(alignment - 1)),
        None => None,
    }
}

/// Lay out one queue of `size` descriptors.
///
/// Refuses a size of zero, one that is not a power of two, and one past the
/// largest a sixteen-bit index can address. A device reports its own maximum
/// and a driver may choose smaller, but every choice has to satisfy these.
pub(super) fn layout(size: u16) -> Option<queue_layout> {
    // is_power_of_two is false for zero, so that case needs no clause of its
    // own; adding one back would be a guard no test could ever reach.
    if !size.is_power_of_two() || size > largest_queue {
        return None;
    }
    let count = size as u32;
    let descriptor_length = descriptor_bytes.checked_mul(count)?;
    let available_length = ring_overhead.checked_add(available_entry_bytes.checked_mul(count)?)?;
    let used_length = ring_overhead.checked_add(used_entry_bytes.checked_mul(count)?)?;

    // The three are laid out in the order the specification lists them, each
    // raised to its own alignment. The first is at zero, so the region a
    // caller allocates needs the descriptor table's alignment and no more.
    let descriptor_offset = 0;
    let available_offset = aligned_up(descriptor_length, available_alignment)?;
    let used_offset = aligned_up(
        available_offset.checked_add(available_length)?,
        used_alignment,
    )?;
    let total_length = used_offset.checked_add(used_length)?;
    Some(queue_layout {
        size,
        descriptor_offset,
        descriptor_length,
        available_offset,
        available_length,
        used_offset,
        used_length,
        total_length,
    })
}

impl queue_layout {
    /// Whether a region starting at `base` would place every structure on its
    /// required alignment. Offsets are relative, so the base decides it.
    pub(super) fn fits(&self, base: u64, length: u32) -> bool {
        if length < self.total_length {
            return false;
        }
        for (offset, alignment) in [
            (self.descriptor_offset, descriptor_alignment),
            (self.available_offset, available_alignment),
            (self.used_offset, used_alignment),
        ] {
            match base.checked_add(offset as u64) {
                Some(address) if address % alignment as u64 == 0 => {}
                _ => return false,
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_queue_of_two_hundred_and_fifty_six_matches_the_specification() {
        // What QEMU offers a virtio network device. Worked out by hand from
        // the specification rather than from this implementation: 256 * 16 for
        // the descriptors, 6 + 256 * 2 for the ring the driver writes, and
        // 6 + 256 * 8 for the ring the device writes.
        let laid = layout(256).expect("a layout");
        assert_eq!(laid.descriptor_length, 4096);
        assert_eq!(laid.available_length, 518);
        assert_eq!(laid.used_length, 2054);
        assert_eq!(laid.descriptor_offset, 0);
        assert_eq!(laid.available_offset, 4096);
        // 4096 + 518 is 4614, which is not a multiple of four, so the ring the
        // device writes starts at the next multiple.
        assert_eq!(laid.used_offset, 4616);
        assert_eq!(laid.total_length, 4616 + 2054);
    }

    #[test]
    fn the_smallest_queue_is_laid_out_too() {
        let laid = layout(1).expect("a layout");
        assert_eq!(laid.descriptor_length, 16);
        assert_eq!(laid.available_length, 8);
        assert_eq!(laid.used_length, 14);
        assert_eq!(laid.available_offset, 16);
        // 16 + 8 is already a multiple of four.
        assert_eq!(laid.used_offset, 24);
        assert_eq!(laid.total_length, 38);
    }

    #[test]
    fn the_largest_queue_a_sixteen_bit_index_can_address_is_laid_out() {
        let laid = layout(largest_queue).expect("a layout");
        assert_eq!(laid.descriptor_length, 32768 * 16);
        assert_eq!(laid.used_length, 6 + 32768 * 8);
        // Nothing overflowed on the way.
        assert!(laid.total_length > laid.used_offset);
    }

    #[test]
    fn a_size_that_is_not_a_power_of_two_is_refused() {
        // A ring index wraps by masking, which only works on a power of two.
        for size in [3, 5, 6, 7, 100, 255, 1000] {
            assert_eq!(layout(size), None, "size {size} was laid out");
        }
        // And the powers of two around them are not.
        for size in [1, 2, 4, 8, 256, 1024] {
            assert!(layout(size).is_some(), "size {size} was refused");
        }
    }

    #[test]
    fn a_size_of_zero_is_refused() {
        // A queue with no descriptors is not a small queue; it is no queue.
        assert_eq!(layout(0), None);
    }

    #[test]
    fn the_structures_never_overlap_at_any_size() {
        let mut size = 1u16;
        loop {
            let laid = layout(size).expect("a layout");
            assert!(
                laid.available_offset >= laid.descriptor_offset + laid.descriptor_length,
                "the rings overlap the descriptors at size {size}"
            );
            assert!(
                laid.used_offset >= laid.available_offset + laid.available_length,
                "the two rings overlap at size {size}"
            );
            assert!(
                laid.total_length >= laid.used_offset + laid.used_length,
                "the total does not cover the last ring at size {size}"
            );
            if size == largest_queue {
                break;
            }
            size <<= 1;
        }
    }

    #[test]
    fn every_structure_lands_on_its_own_alignment_at_any_size() {
        let mut size = 1u16;
        loop {
            let laid = layout(size).expect("a layout");
            // Measured from a base that satisfies the strictest of the three,
            // which is what a caller is asked to provide.
            let base = 0x1000u64;
            assert_eq!(
                (base + laid.descriptor_offset as u64) % descriptor_alignment as u64,
                0,
                "the descriptors are misaligned at size {size}"
            );
            assert_eq!(
                (base + laid.available_offset as u64) % available_alignment as u64,
                0,
                "the driver ring is misaligned at size {size}"
            );
            assert_eq!(
                (base + laid.used_offset as u64) % used_alignment as u64,
                0,
                "the device ring is misaligned at size {size}"
            );
            if size == largest_queue {
                break;
            }
            size <<= 1;
        }
    }

    #[test]
    fn a_region_is_accepted_only_when_it_is_long_enough_and_aligned() {
        let laid = layout(256).expect("a layout");
        assert!(laid.fits(0x1000, laid.total_length));
        // One byte short.
        assert!(!laid.fits(0x1000, laid.total_length - 1));
        // A base that does not satisfy the descriptor table's alignment puts
        // every structure in the wrong place, however long the region is.
        assert!(!laid.fits(0x1008, laid.total_length));
        assert!(!laid.fits(0x1001, laid.total_length * 2));
        // A base that is aligned to sixteen is enough for all three.
        assert!(laid.fits(0x2010, laid.total_length));
    }
}
