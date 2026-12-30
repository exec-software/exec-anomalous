//! Work the network needs doing again later, done from the idle loop.
//!
//! # Where this runs, and why not in the handler
//!
//! [ADR 0339](../../../../docs/adr/0339-the-first-thing-we-did-not-ask-for.md)
//! established that the interrupt handler must never take the borrow flag of
//! the device or of a packet table: the outer loop of that deadlock is the
//! interrupt controller itself, so it cannot be broken by waiting.
//!
//! The handler therefore cannot do this work. What can is the shell's idle
//! loop -- `shell::run_session`, which calls `wait_for_interrupt_if_idle` and
//! is woken by every timer tick. It runs with interrupts on, outside any
//! handler, and may take any borrow it likes.
//!
//! # Rate
//!
//! The loop wakes about a hundred times a second, and this has nothing to do
//! that often. It keeps the tick it last ran at and declines until a full
//! interval has passed, so the cost at each wake is one clock reading.
//!
//! A declined pass is counted, not silent. A ratio of attempts to runs is how
//! the interval is known to be respected rather than merely written.

use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// How many ticks between one round of attention and the next.
///
/// Half the span a packet is given to wait, so nothing waits more than half an
/// interval past its welcome. Any longer and the interval, not the budget,
/// would be what decides when a packet goes.
const every: u64 = super::waiting_packets::waits_for / 2;

/// The tick attention last ran at, or `u64::MAX` for "never".
///
/// `u64::MAX` and not `0`, because `0` is a real tick this clock reads -- the
/// first one after the timer is armed. The same mistake, in miniature, that
/// [ADR 0345](../../../../docs/adr/0345-a-reading-that-can-say-no.md) is about.
static last_ran: AtomicU64 = AtomicU64::new(u64::MAX);
static rounds: AtomicU32 = AtomicU32::new(0);
static declined: AtomicU32 = AtomicU32::new(0);
static unreadable: AtomicU32 = AtomicU32::new(0);
static given_up_on: AtomicU32 = AtomicU32::new(0);

/// How many rounds of attention have run, and how many passes declined.
#[cfg(feature = "network_idle_probe")]
pub(super) fn rounds_run() -> u32 {
    rounds.load(Ordering::Relaxed)
}

/// How many passes declined because the interval had not elapsed.
#[cfg(feature = "network_idle_probe")]
pub(super) fn passes_declined() -> u32 {
    declined.load(Ordering::Relaxed)
}

/// How many passes found no clock to read.
#[cfg(feature = "network_idle_probe")]
pub(super) fn passes_unreadable() -> u32 {
    unreadable.load(Ordering::Relaxed)
}

/// How many packets have been given up on across all rounds.
#[cfg(feature = "network_idle_probe")]
pub(super) fn packets_given_up_on() -> u32 {
    given_up_on.load(Ordering::Relaxed)
}

/// The interval, in ticks, so a reader does not have to look it up.
#[cfg(feature = "network_idle_probe")]
pub(super) fn interval() -> u64 {
    every
}

/// One pass of the idle loop's attention. Cheap, and usually does nothing.
///
/// Returns whether a round actually ran.
pub(super) fn attend() -> bool {
    let Some(now) = super::quiet_moment::tick_now() else {
        // No clock, nothing to decide with. Refusing is the honest answer and
        // is counted, so a run where the clock never became readable says so
        // rather than looking like a loop with nothing to do.
        unreadable.fetch_add(1, Ordering::Relaxed);
        return false;
    };

    let last = last_ran.load(Ordering::Relaxed);
    if last != u64::MAX && now.saturating_sub(last) < every {
        declined.fetch_add(1, Ordering::Relaxed);
        return false;
    }
    last_ran.store(now, Ordering::Relaxed);
    rounds.fetch_add(1, Ordering::Relaxed);

    // Give up on packets that have waited past answering. This is the sweep
    // ADR 0344 said did not exist: until now the only one ran when a full
    // table needed room, so a table that was never full was never swept.
    let freed = super::published_waiting_packets::with_waiting_packets(|packets| {
        packets.expire(now, super::waiting_packets::waits_for)
    })
    .unwrap_or_default();
    if freed > 0 {
        given_up_on.fetch_add(freed as u32, Ordering::Relaxed);
    }
    true
}
