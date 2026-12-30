//! The address this kernel was granted, rather than the one it assumed.
//!
//! Every protocol address in this work so far has been the constant
//! `10.0.2.15`. Nobody granted it. It is the address this backend happens to
//! hand out first, written into the source because it was what the segment
//! answered to -- which works exactly as long as nothing else on the segment
//! wants it and the segment never changes its mind.
//!
//! A host that assumes an address is a host that will one day collide with the
//! one that was given it. So: ask, and keep what comes back.
//!
//! # What is kept, and what is not
//!
//! The address and the server that granted it. **Not the lease.** A lease has
//! a duration, and this layer has no clock to measure one against -- see
//! [`neighbours`](super::neighbours) for the measurement. An address held with
//! no notion of when it expires is an address held too long, and saying so is
//! better than storing a number nothing counts down.

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// The address, as four bytes in one word so that it is read and written
/// whole. Read as a pair of halves, a caller could see the first two bytes of
/// one address and the last two of another.
static granted: AtomicU32 = AtomicU32::new(0);
static granted_by: AtomicU32 = AtomicU32::new(0);
static held: AtomicBool = AtomicBool::new(false);

/// Keep an address that was granted.
///
/// Refuses the unusable ones rather than storing them: all zeroes is the
/// absence of an address, and a broadcast address is one no host may hold.
/// Both would otherwise be kept and later sent from.
pub(super) fn keep(address: [u8; 4], from: [u8; 4]) -> bool {
    if address == [0; 4] || address == [0xff; 4] {
        return false;
    }
    granted.store(u32::from_be_bytes(address), Ordering::Relaxed);
    granted_by.store(u32::from_be_bytes(from), Ordering::Relaxed);
    // Written last, so that nothing can see `held` before the address it
    // refers to.
    held.store(true, Ordering::Release);
    true
}

/// The address this kernel holds, if it holds one.
pub(super) fn address() -> Option<[u8; 4]> {
    if !held.load(Ordering::Acquire) {
        return None;
    }
    Some(granted.load(Ordering::Relaxed).to_be_bytes())
}

/// Who granted it.
pub(super) fn server() -> Option<[u8; 4]> {
    if !held.load(Ordering::Acquire) {
        return None;
    }
    Some(granted_by.load(Ordering::Relaxed).to_be_bytes())
}

/// The address to put in a packet sent before one has been granted.
///
/// All zeroes, which is what a host with no address says it is: it is the
/// only honest answer, and a protocol that cares reads it as "no address yet"
/// rather than as a host. Deliberately **not** a fallback to the constant this
/// module exists to remove -- a fallback would mean the assumed address came
/// back the moment anything went wrong, which is the one case where it would
/// do the most harm.
pub(super) fn address_or_unassigned() -> [u8; 4] {
    address().unwrap_or([0; 4])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The statics are shared by every test in this binary, so these run as
    /// one test rather than racing each other over them.
    #[test]
    fn an_address_is_kept_and_read_back_whole() {
        assert_eq!(address(), None, "nothing is held to begin with");
        assert_eq!(server(), None);
        assert_eq!(
            address_or_unassigned(),
            [0; 4],
            "and a packet sent now says it has no address, not 10.0.2.15"
        );

        // The unusable ones are refused rather than stored.
        assert!(!keep([0, 0, 0, 0], [10, 0, 2, 2]));
        assert!(!keep([255, 255, 255, 255], [10, 0, 2, 2]));
        assert_eq!(address(), None, "a refused grant is not held");

        assert!(keep([10, 0, 2, 15], [10, 0, 2, 2]));
        assert_eq!(address(), Some([10, 0, 2, 15]));
        assert_eq!(server(), Some([10, 0, 2, 2]));
        assert_eq!(address_or_unassigned(), [10, 0, 2, 15]);

        // Read whole: every byte belongs to the same grant.
        assert!(keep([192, 168, 1, 50], [192, 168, 1, 1]));
        assert_eq!(address(), Some([192, 168, 1, 50]));
        assert_eq!(server(), Some([192, 168, 1, 1]));
    }
}
