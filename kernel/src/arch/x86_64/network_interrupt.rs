//! What an interrupt handler needs to service the network device.
//!
//! [ADR 0338](../../../../docs/adr/0338-which-way-it-would-arrive.md) measured
//! that **reading the device's interrupt-status byte is what lowers its
//! interrupt pin**. So a handler has to read that byte, and on a
//! level-triggered input one that does not will re-enter forever.
//!
//! That makes *how* the handler reaches the byte the whole design problem.
//!
//! # Why this is not behind the device's lease
//!
//! The obvious route is [`super::published_network_device`], which hands out
//! the device under a borrow flag. **An interrupt handler must never take
//! it.** The handler can fire while the main path holds the borrow, the borrow
//! would be refused, the byte would go unread, the pin would stay asserted --
//! and the interrupt would re-enter immediately, forever, with the main path
//! never getting to finish the work that would release the borrow. A
//! lock-ordering deadlock whose outer loop is the interrupt controller.
//!
//! So the status byte lives here instead, as its own address: published once
//! at bring-up, read with no flag, no lock and no refusal. It is a distinct
//! region from the rings, so reaching it needs no coordination with them.
//!
//! # The one-reader rule, and what it costs
//!
//! The byte is **read-to-clear**. ADR 0337 noted there was one reader and that
//! two would take each other's answers; once a handler is the reader, that
//! reader is the handler. Anything on the main path that reads the byte after
//! the line is unmasked is competing with the handler for the same clear, and
//! will see zero most of the time while believing the device went quiet.

use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use super::device_memory::device_window;

/// Where the interrupt-status byte is. Zero means nothing published.
static status_base: AtomicU64 = AtomicU64::new(0);
static status_length: AtomicU32 = AtomicU32::new(0);
/// Which line the device was found on, and whether one was published at all.
/// A line of zero is a real line, so presence is its own flag rather than a
/// sentinel value.
static line: AtomicU32 = AtomicU32::new(0);
static published: AtomicBool = AtomicBool::new(false);

/// How many times a handler has serviced this device, and how many of those
/// found the status byte unreachable. The second should stay zero: a handler
/// that cannot read the byte cannot lower the pin.
static serviced: AtomicU32 = AtomicU32::new(0);
static unreadable: AtomicU32 = AtomicU32::new(0);
/// What the most recent service read out of the byte, so that a transcript can
/// say the handler saw a real signal rather than merely ran.
static last_signal: AtomicU32 = AtomicU32::new(0);

/// Hand the handler what it needs. Returns false if there is nothing usable to
/// publish, in which case no line should be unmasked.
///
/// Publishing is deliberately **not** what arms the interrupt: this only makes
/// servicing possible. Unmasking is a separate decision made later, after the
/// handler is installed, because the pin is already asserted and the interrupt
/// arrives on the first instruction after the unmask.
pub(super) fn publish(base: u64, length: u32, on_line: u8) -> bool {
    if length == 0 || base == 0 {
        return false;
    }
    if device_window::new(base, length).is_none() {
        return false;
    }
    status_base.store(base, Ordering::Relaxed);
    status_length.store(length, Ordering::Relaxed);
    line.store(u32::from(on_line), Ordering::Relaxed);
    published.store(true, Ordering::Release);
    true
}

/// Which line to expect this device on, if one was published.
pub(super) fn published_line() -> Option<u8> {
    if !published.load(Ordering::Acquire) {
        return None;
    }
    u8::try_from(line.load(Ordering::Relaxed)).ok()
}

/// Whether `candidate` is the line this device was published on.
///
/// Used by the dispatcher to tell this device's interrupt from every other
/// line's. A line nothing was published for is nobody's, which keeps an
/// unexpected source unexpected.
pub(super) fn is_ours(candidate: u8) -> bool {
    published_line() == Some(candidate)
}

/// Service the device: read its status byte, which lowers its interrupt pin.
///
/// Called from an interrupt handler. Takes no lock and cannot be refused.
/// Returns whether the byte was read; a false here means the pin was not
/// lowered and the interrupt will re-enter.
pub(super) fn service() -> bool {
    serviced.fetch_add(1, Ordering::Relaxed);
    if !published.load(Ordering::Acquire) {
        unreadable.fetch_add(1, Ordering::Relaxed);
        return false;
    }
    let base = status_base.load(Ordering::Relaxed);
    let length = status_length.load(Ordering::Relaxed);
    let Some(window) = device_window::new(base, length) else {
        unreadable.fetch_add(1, Ordering::Relaxed);
        return false;
    };
    match window.read8(0) {
        Some(bits) => {
            last_signal.store(u32::from(bits), Ordering::Relaxed);
            true
        }
        None => {
            unreadable.fetch_add(1, Ordering::Relaxed);
            false
        }
    }
}

/// How many times the device has been serviced.
pub(super) fn serviced_count() -> u32 {
    serviced.load(Ordering::Relaxed)
}

/// How many of those could not read the byte. Should be zero.
pub(super) fn unreadable_count() -> u32 {
    unreadable.load(Ordering::Relaxed)
}

/// What the most recent service read.
pub(super) fn last_signal_seen() -> u8 {
    last_signal.load(Ordering::Relaxed) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    /// These statics are shared by every test in this binary, which run in
    /// parallel. Only the tests that do not publish can be written against
    /// them safely; anything that publishes would race the others. So the
    /// address arithmetic is tested through `publish`'s refusals, which do not
    /// touch the statics, and servicing is proved live instead.
    #[test]
    fn nothing_is_published_without_an_address() {
        assert!(!publish(0, 4, 11), "address zero is not a device");
        assert!(
            !publish(0xfebf_0000, 0, 11),
            "an empty region holds no byte"
        );
    }

    #[test]
    fn nothing_is_published_outside_the_identity_map() {
        // The handler reconstructs the window from this address with no
        // mapping step, so a region the identity map does not cover would be
        // a read of nothing -- and a pin that never falls.
        assert!(!publish(0x1_0000_0000, 4, 11), "above the identity map");
    }

    #[test]
    fn an_unpublished_line_belongs_to_nobody() {
        // Fresh statics in this binary: nothing has been published, so no line
        // is this device's. An unexpected source stays unexpected.
        assert_eq!(published_line(), None);
        for candidate in 0..=255u8 {
            assert!(!is_ours(candidate), "line {candidate}");
        }
    }

    #[test]
    fn servicing_without_a_published_byte_reports_failure() {
        // The honest answer when there is nothing to read: a handler that
        // returned true here would claim to have lowered a pin it never
        // touched.
        let before = unreadable_count();
        assert!(!service(), "nothing published, nothing read");
        assert!(unreadable_count() > before);
    }
}
