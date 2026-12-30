//! Keep the device that was opened.
//!
//! Opening a device and then dropping it is what the kernel did until now: it
//! brought the interface up, read its address into a log line, and let the
//! interface fall out of scope. The device stayed up -- the queues are
//! installed in memory the frame allocator will not hand out again, and
//! nothing resets it -- but nothing could reach it. There was no way to send a
//! frame, because there was nothing left holding the thing that sends.
//!
//! So the device is published, in the way this kernel publishes its allocator:
//! one slot, one state, and a borrow that cannot be handed out twice. A
//! network stack asks for the device, is lent it for the length of one call,
//! and gives it back.
//!
//! Why a borrow and not a handle a caller keeps: two callers each holding a
//! device would each believe they owned its queues, and the available index is
//! a single number that both would advance. The borrow is what makes "the
//! device" one thing.

use core::mem::MaybeUninit;
use core::ptr;
use core::sync::atomic::{AtomicU8, Ordering};

use super::network_device::network_device;

/// Nothing has been published.
const device_empty: u8 = 0;
/// A device is published and nobody holds it.
const device_ready: u8 = 1;
/// A device is published and one caller holds it.
const device_borrowed: u8 = 2;

static device_state: AtomicU8 = AtomicU8::new(device_empty);

#[cfg(not(test))]
static mut published_device: MaybeUninit<network_device> = MaybeUninit::uninit();

/// Why the device could not be lent out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum borrow_error {
    /// No device was ever published: either the bus had none, or bringing it
    /// up refused. Both are reported where that happened, and neither is this
    /// module's to explain.
    absent,
    /// A device is published, and somebody else is using it.
    busy,
}

pub(super) const fn borrow_named(error: borrow_error) -> &'static str {
    match error {
        borrow_error::absent => "absent",
        borrow_error::busy => "busy",
    }
}

/// Publish the opened device, once.
///
/// Refuses a second publication rather than replacing the first. Replacing it
/// would leave whatever had been using the old device holding queues the new
/// one does not know about, and this kernel brings a device up once.
#[cfg(not(test))]
pub(super) fn publish(device: network_device) -> bool {
    if device_state
        .compare_exchange(
            device_empty,
            device_borrowed,
            Ordering::Acquire,
            Ordering::Relaxed,
        )
        .is_err()
    {
        return false;
    }
    // SAFETY: the exchange above took the slot from empty, so no borrow is
    // outstanding and nothing else may write here until the state is released.
    unsafe { ptr::write(ptr::addr_of_mut!(published_device).cast(), device) };
    device_state.store(device_ready, Ordering::Release);
    true
}

/// Lend the device for the length of one call.
#[cfg(not(test))]
pub(super) fn with_network_device<R>(
    operation: impl FnOnce(&mut network_device) -> R,
) -> Result<R, borrow_error> {
    if device_state
        .compare_exchange(
            device_ready,
            device_borrowed,
            Ordering::Acquire,
            Ordering::Relaxed,
        )
        .is_err()
    {
        // Told apart rather than collapsed: a caller that finds the device
        // busy should try again, and one that finds it absent never should.
        return Err(match device_state.load(Ordering::Relaxed) {
            device_empty => borrow_error::absent,
            _ => borrow_error::busy,
        });
    }
    // SAFETY: the state transition grants this call the only mutable borrow of
    // the published device, and the borrow ends before the state returns to
    // ready.
    let result = unsafe { operation(&mut *ptr::addr_of_mut!(published_device).cast()) };
    device_state.store(device_ready, Ordering::Release);
    Ok(result)
}

/// Whether a device is published, without borrowing it.
///
/// For a report that wants to say whether there is one, which is not a reason
/// to take the device away from whoever may be using it.
pub(super) fn published() -> bool {
    device_state.load(Ordering::Relaxed) != device_empty
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_published_to_begin_with() {
        assert!(!published());
    }

    #[test]
    fn the_two_refusals_are_named_apart() {
        // One says try again and the other says never: a caller that could not
        // tell them apart would retry forever against a bus with no device.
        assert_ne!(
            borrow_named(borrow_error::absent),
            borrow_named(borrow_error::busy)
        );
    }
}
