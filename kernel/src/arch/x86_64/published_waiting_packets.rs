//! The one table of packets waiting for an address.
//!
//! Lent out the same way the neighbour table is, and for the same reason: one
//! table, one borrower at a time, and a refusal rather than a wait.
//!
//! # The two-lock hazard, and why there is none here
//!
//! A caller holding this table must not also borrow the device: `send_to`
//! takes the neighbour table, releases it, then borrows the device, and a
//! third lock taken across that sequence would be a second ordering to get
//! right. So [`packets::take_for`] **copies the payload out** and frees the
//! slot, which lets every caller release this table before it sends.

#[cfg(not(test))]
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, Ordering};

#[cfg(not(test))]
use super::waiting_packets::packets;

static borrowed: AtomicBool = AtomicBool::new(false);

/// The table. One processor, one borrower, enforced by the flag above.
#[cfg(not(test))]
struct sole_table(UnsafeCell<packets>);
// SAFETY: the flag admits one borrower at a time, and the kernel runs on the
// bootstrap processor alone at the point this is reached.
#[cfg(not(test))]
unsafe impl Sync for sole_table {}
#[cfg(not(test))]
static held: sole_table = sole_table(UnsafeCell::new(packets::new()));

/// The table is already lent out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[cfg_attr(test, allow(dead_code))]
pub(super) struct busy;

/// Borrow the table for the length of `work`.
#[cfg(not(test))]
pub(super) fn with_waiting_packets<R>(work: impl FnOnce(&mut packets) -> R) -> Result<R, busy> {
    if borrowed.swap(true, Ordering::Acquire) {
        return Err(busy);
    }
    // SAFETY: the swap above succeeded, so no other borrower holds the table,
    // and this is the only path that reaches it.
    let table = unsafe { &mut *held.0.get() };
    let answer = work(table);
    borrowed.store(false, Ordering::Release);
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Observe this process-wide flag in one test, including its release.
    #[test]
    fn the_table_starts_free_and_refuses_a_second_borrow() {
        assert!(!borrowed.load(Ordering::Relaxed));
        // The flag is what a second borrower meets. Tested directly because the
        // table itself is not built for the host.
        assert!(!borrowed.swap(true, Ordering::Acquire), "taken");
        assert!(borrowed.swap(true, Ordering::Acquire), "and refused");
        borrowed.store(false, Ordering::Release);
        assert!(!borrowed.load(Ordering::Relaxed));
    }
}
