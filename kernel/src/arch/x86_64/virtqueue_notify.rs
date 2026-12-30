//! Where to tell a device that its queue has something in it.
//!
//! A modern virtio device does not have one doorbell. It has a notification
//! region and, per queue, an offset into that region, which is multiplied by a
//! factor the device also supplies. The product is where a write announces
//! that queue. Both the offset and the multiplier come from the device, so the
//! address is arithmetic on values this kernel did not choose, and a product
//! that lands outside the region would be a write to whatever happens to
//! follow it.
//!
//! That is the whole reason this is its own module: the arithmetic is small
//! and the consequence of getting it wrong is a write somewhere nothing
//! expects, so it is settled here against the specification and checked
//! against a region before anything is written.

use super::device_memory::device_window;

/// The offset within the common configuration structure that holds a queue's
/// notification offset, read after selecting the queue.
pub(super) const queue_notify_off: u32 = 0x1e;

/// The bytes a notification region must have for this queue's write to fit.
/// A notification is one 16-bit write of the queue index.
const notification_bytes: u32 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum notify_error {
    offset_overflows,
    outside_region,
    write_refused,
}

/// Where in the notification region this queue's doorbell sits.
///
/// The specification multiplies the queue's own offset by the multiplier the
/// device published, so a device with a multiplier of zero puts every queue at
/// the same address, which is legal and means the index written is what
/// distinguishes them.
pub(super) fn offset_of(notify_offset: u16, multiplier: u32) -> Option<u32> {
    u32::from(notify_offset).checked_mul(multiplier)
}

/// Tell the device that `queue_index` has entries.
///
/// The write is the announcement. Nothing is read back: a notification
/// register has no value to read, and a device is permitted to ignore the
/// write entirely when it is already looking at the queue.
pub(super) fn notify(
    region: &device_window,
    notify_offset: u16,
    multiplier: u32,
    queue_index: u16,
) -> Result<u32, notify_error> {
    let Some(offset) = offset_of(notify_offset, multiplier) else {
        return Err(notify_error::offset_overflows);
    };
    // Checked against the region before the write, so a product that lands
    // past the end is refused rather than written to whatever follows.
    match offset.checked_add(notification_bytes) {
        Some(end) if end <= region.length() => {}
        _ => return Err(notify_error::outside_region),
    }
    if !region.write16(offset, queue_index) {
        return Err(notify_error::write_refused);
    }
    Ok(offset)
}

/// How a refusal is named in the record the kernel writes.
pub(super) const fn notify_named(error: notify_error) -> &'static str {
    match error {
        notify_error::offset_overflows => "offset_overflows",
        notify_error::outside_region => "outside_region",
        notify_error::write_refused => "write_refused",
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use std::vec;

    #[test]
    fn the_doorbell_is_the_queue_offset_times_the_multiplier() {
        // What QEMU publishes for a virtio network device: a multiplier of
        // four, so queue zero is at zero and queue one is four bytes on.
        assert_eq!(offset_of(0, 4), Some(0));
        assert_eq!(offset_of(1, 4), Some(4));
        assert_eq!(offset_of(3, 4), Some(12));
        // A multiplier of zero is legal: every queue shares one address and
        // the index written is what tells them apart.
        assert_eq!(offset_of(7, 0), Some(0));
        // And a product that does not fit is no address at all.
        assert_eq!(offset_of(u16::MAX, u32::MAX), None);
    }

    #[test]
    fn a_notification_writes_the_queue_index_at_that_offset() {
        let mut backing = [0u32; 4];
        let region = device_window::over(&mut backing, 16);
        assert_eq!(notify(&region, 1, 4, 0), Ok(4));
        // The index, where the arithmetic said, and nowhere else.
        assert_eq!(region.read16(4), Some(0));
        assert_eq!(region.read32(0), Some(0));
        assert_eq!(notify(&region, 2, 4, 9), Ok(8));
        assert_eq!(region.read16(8), Some(9));
    }

    #[test]
    fn a_doorbell_past_the_end_of_the_region_is_refused_not_written() {
        let mut backing = [0u32; 4];
        let region = device_window::over(&mut backing, 16);
        // The last two bytes of the region are the last place a notification
        // fits; one byte further is outside it.
        assert_eq!(notify(&region, 7, 2, 1), Ok(14));
        assert_eq!(notify(&region, 8, 2, 1), Err(notify_error::outside_region));
        assert_eq!(
            notify(&region, u16::MAX, u32::MAX, 1),
            Err(notify_error::offset_overflows)
        );
        // Nothing past the region was touched: the whole backing still holds
        // only the one notification that was admitted.
        assert_eq!(region.read16(14), Some(1));
        for offset in (0..14).step_by(2) {
            assert_eq!(region.read16(offset), Some(0));
        }
    }

    #[test]
    fn every_refusal_is_named_distinctly() {
        let named = [
            notify_error::offset_overflows,
            notify_error::outside_region,
            notify_error::write_refused,
        ];
        for (index, error) in named.iter().enumerate() {
            assert!(!notify_named(*error).is_empty());
            for other in &named[index + 1..] {
                assert_ne!(notify_named(*error), notify_named(*other));
            }
        }
        // write_refused is what an odd product reports: the window measures
        // alignment from the address, and a 16-bit write to an odd address is
        // two bus operations, which a device may read as two registers. The
        // product fits the region, so only the window's own check stops it.
        let mut backing = [0u32; 4];
        let region = device_window::over(&mut backing, 16);
        assert_eq!(notify(&region, 1, 1, 0), Err(notify_error::write_refused));
        assert_eq!(notify(&region, 3, 1, 0), Err(notify_error::write_refused));
        // Nothing was written by either refusal.
        for offset in (0..16).step_by(2) {
            assert_eq!(region.read16(offset), Some(0));
        }
        let mut narrow_backing = vec![0u32; 1];
        let narrow = device_window::over(&mut narrow_backing, 2);
        assert_eq!(notify(&narrow, 0, 4, 0), Ok(0));
        assert_eq!(notify(&narrow, 1, 4, 0), Err(notify_error::outside_region));
    }
}
