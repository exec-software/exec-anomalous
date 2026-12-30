//! How long this host's address is granted for, and when to ask to keep it.
//!
//! # What was not here
//!
//! The lease option was never read. An address was taken and held as though it
//! were this host's for ever. The server believes otherwise: when the lease
//! runs out it is free to give the address away, and this host would go on
//! using one that belongs to somebody else.
//!
//! # Seconds and ticks
//!
//! A lease is in **seconds** and this kernel counts **ticks**, about a hundred
//! a second. The conversion is kept in one place, and it saturates: a lease of
//! a hundred years must not become a small number of ticks by wrapping.
//!
//! # What cannot be shown here
//!
//! The segment grants a lease measured in **hours**, and a smoke run lives for
//! a second and a half. **The moment of renewal cannot be reached by any run in
//! this repository.** What can be, and is: the lease is read from the wire, the
//! moment is computed from it, the decision is tested at every boundary, and
//! the renewal message is put on the wire and answered. The clock reaching the
//! moment is the one part taken on arithmetic, and this says so rather than
//! implying otherwise.

use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

/// Timer ticks a second, from the divisor this kernel programmed.
///
/// Held here rather than asked for each time, because the sum below has to be
/// the same sum every time it is worked out.
const ticks_a_second: u64 = 99;

/// What fraction of a lease to let pass before asking to keep the address.
///
/// Half, which is what every DHCP client does: it leaves the whole second half
/// of the lease to keep trying in if the first attempt is not answered. Asking
/// at nine tenths would leave almost no room to retry.
const renew_at_half: u64 = 2;

static granted_seconds: AtomicU32 = AtomicU32::new(0);
static granted_at: AtomicU64 = AtomicU64::new(0);
static granted_at_known: AtomicBool = AtomicBool::new(false);
static renewals_asked: AtomicU32 = AtomicU32::new(0);

/// A lease in seconds, as ticks of this kernel's clock.
///
/// Saturating: a lease long enough to overflow must not come out small.
pub(super) const fn as_ticks(seconds: u32) -> u64 {
    (seconds as u64).saturating_mul(ticks_a_second)
}

/// When a lease granted at `at` should be renewed.
pub(super) const fn renew_at(at: u64, seconds: u32) -> u64 {
    at.saturating_add(as_ticks(seconds) / renew_at_half)
}

/// Remember a lease. `at` is `None` when no clock could be read.
pub(super) fn granted(seconds: Option<u32>, at: Option<u64>) {
    let Some(seconds) = seconds else {
        // A server that named no lease has not granted one of no length; it
        // left the question open. Nothing is recorded, so nothing is
        // scheduled, and `due` below says so rather than renewing at once.
        return;
    };
    granted_seconds.store(seconds, Ordering::Relaxed);
    match at {
        Some(at) => {
            granted_at.store(at, Ordering::Relaxed);
            granted_at_known.store(true, Ordering::Relaxed);
        }
        None => granted_at_known.store(false, Ordering::Relaxed),
    }
}

/// How long the lease is, in seconds, or zero if none was named.
pub(super) fn seconds() -> u32 {
    granted_seconds.load(Ordering::Relaxed)
}

/// Whether the moment to renew is known at all.
pub(super) fn moment_is_known() -> bool {
    granted_at_known.load(Ordering::Relaxed) && granted_seconds.load(Ordering::Relaxed) != 0
}

/// The tick at which to ask to keep the address, if that is knowable.
pub(super) fn moment() -> Option<u64> {
    if !moment_is_known() {
        return None;
    }
    Some(renew_at(
        granted_at.load(Ordering::Relaxed),
        granted_seconds.load(Ordering::Relaxed),
    ))
}

/// Whether it is time to ask to keep the address.
///
/// `false` when no lease was named, when the clock could not be read when the
/// lease was taken, or when the moment has not come. **A lease nobody can time
/// is never renewed on a schedule** -- the same rule as a held packet with no
/// knowable age, and for the same reason: there is no schedule to put it on.
pub(super) fn due(now: u64) -> bool {
    match moment() {
        Some(moment) => now >= moment,
        None => false,
    }
}

/// Count an attempt to keep the address.
pub(super) fn asked_to_keep() {
    renewals_asked.fetch_add(1, Ordering::Relaxed);
}

/// How many times this host has asked to keep its address.
pub(super) fn renewals() -> u32 {
    renewals_asked.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lease_in_seconds_becomes_ticks() {
        assert_eq!(as_ticks(1), ticks_a_second);
        assert_eq!(as_ticks(10), 10 * ticks_a_second);
        assert_eq!(as_ticks(0), 0);
    }

    #[test]
    fn an_enormous_lease_saturates_rather_than_wrapping() {
        // A lease long enough to overflow must not come out SMALL, which is
        // what a wrap would do and would schedule a renewal in the past.
        let huge = as_ticks(u32::MAX);
        assert!(huge > as_ticks(u32::MAX - 1));
        assert_eq!(as_ticks(u32::MAX), u64::from(u32::MAX) * ticks_a_second);
        assert_eq!(renew_at(u64::MAX, u32::MAX), u64::MAX, "saturates");
    }

    #[test]
    fn the_moment_is_half_way_through_the_lease() {
        // Half, so the whole second half is left to keep trying in.
        assert_eq!(renew_at(0, 100), as_ticks(100) / 2);
        assert_eq!(renew_at(1000, 100), 1000 + as_ticks(100) / 2);
        assert_eq!(
            renew_at(0, 2),
            ticks_a_second,
            "a two-second lease: one second"
        );
    }

    #[test]
    fn a_lease_is_not_due_before_its_moment() {
        assert!(!due_for(1000, 100, 1000));
        assert!(!due_for(1000, 100, renew_at(1000, 100) - 1));
    }

    #[test]
    fn a_lease_is_due_at_its_moment_and_after() {
        // At, not after: the moment is when a client should ask, and waiting
        // one more tick for no reason is a tick of the lease spent.
        assert!(due_for(1000, 100, renew_at(1000, 100)));
        assert!(due_for(1000, 100, renew_at(1000, 100) + 1));
        assert!(due_for(1000, 100, u64::MAX));
    }

    #[test]
    fn a_day_long_lease_comes_due_half_a_day_in() {
        // The real shape of the thing: the segment grants hours, so the moment
        // is millions of ticks away and no run in this repository reaches it.
        let a_day = 86_400;
        let at = renew_at(0, a_day);
        assert_eq!(at, as_ticks(a_day) / 2);
        assert_eq!(at, 4_276_800, "about half a day in ticks");
        assert!(!due_for(0, a_day, 150), "a smoke run gets nowhere near");
    }

    /// The decision, without the statics, so a test can set up any lease.
    fn due_for(at: u64, seconds: u32, now: u64) -> bool {
        now >= renew_at(at, seconds)
    }

    #[test]
    fn the_rate_matches_what_the_timer_is_programmed_for() {
        // If these drift apart every lease is mistimed by the ratio between
        // them, silently, and nothing else would notice.
        assert_eq!(ticks_a_second, 1_193_182 / 11_932);
    }
}
