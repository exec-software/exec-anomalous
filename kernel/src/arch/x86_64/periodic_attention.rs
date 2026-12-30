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
/// A **quarter** of the span a packet is given to wait. It was half, which was
/// enough to decide when a packet goes but not enough to ask a question again
/// four times inside that span: attention can only act when it runs, so the
/// interval is a ceiling on how often anything can be retried. The finer
/// number is what makes the retry below possible at all.
const every: u64 = super::waiting_packets::waits_for / 4;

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
static asked_again: AtomicU32 = AtomicU32::new(0);
static renewed: AtomicU32 = AtomicU32::new(0);
static renewals_refused: AtomicU32 = AtomicU32::new(0);
static frames_read: AtomicU32 = AtomicU32::new(0);
static frames_acted_on: AtomicU32 = AtomicU32::new(0);

/// How many frames attention has taken off the wire, and how many a handler
/// acted on.
#[cfg(feature = "network_idle_probe")]
pub(super) fn frames_taken() -> u32 {
    frames_read.load(Ordering::Relaxed)
}

#[cfg(feature = "network_idle_probe")]
pub(super) fn frames_handled() -> u32 {
    frames_acted_on.load(Ordering::Relaxed)
}

/// How many times this host has asked to keep its address, and how many times
/// it could not.
#[cfg(feature = "network_idle_probe")]
pub(super) fn renewals_sent() -> u32 {
    renewed.load(Ordering::Relaxed)
}

#[cfg(feature = "network_idle_probe")]
pub(super) fn renewals_refused_count() -> u32 {
    renewals_refused.load(Ordering::Relaxed)
}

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

/// How many questions have been asked a second or later time.
#[cfg(feature = "network_idle_probe")]
pub(super) fn questions_asked_again() -> u32 {
    asked_again.load(Ordering::Relaxed)
}

/// The interval as a constant, for sizing things off it at compile time.
///
/// Only the idle probe sizes anything off it: the probe has to watch for long
/// enough that a packet held when the loop started passes the span it waits,
/// and that span is a multiple of this.
#[cfg(feature = "network_idle_probe")]
pub(super) const fn interval_ticks() -> u64 {
    every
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

    // Ask again, before giving up on anything.
    //
    // Order matters. A question re-asked now may be answered before the next
    // round, and the packet waiting on it sent instead of dropped. Sweeping
    // first would throw away packets this round could still have saved.
    let due = super::published_neighbours::with_neighbours(|known| known.question_due(now))
        .ok()
        .flatten();
    if let Some(about) = due {
        let asked = super::ask_who_holds::ask(about);
        super::count_a_question(asked);
        if asked.is_ok() {
            asked_again.fetch_add(1, Ordering::Relaxed);
            // Recorded as another asking of the same question, which is what
            // keeps the count that eventually stops this host asking.
            let _ =
                super::published_neighbours::with_neighbours(|known| known.ask(about, Some(now)));
        }
    }

    // Give up on packets that have waited past answering. This is the sweep
    // ADR 0344 said did not exist: until now the only one ran when a full
    // table needed room, so a table that was never full was never swept.
    // Take what arrived FIRST, before asking anything. An answer already on
    // the wire makes the question below unnecessary and releases the packet
    // waiting on it -- asking first would put a question out for an address
    // this round is about to learn.
    //
    // Left out of the virtio probe for the same reason as the renewal: that
    // image publishes its own device and never runs attention.
    #[cfg(not(feature = "virtio_network_probe"))]
    {
        let (read, acted_on) = super::take_what_arrived();
        frames_read.fetch_add(read, Ordering::Relaxed);
        frames_acted_on.fetch_add(acted_on, Ordering::Relaxed);
    }

    // Ask to keep this host's address if the lease has run half its length.
    // `due` is false when no lease was named and when the clock could not be
    // read when the lease was taken, so a lease nobody can time is never
    // renewed on a schedule -- there is no schedule to put it on.
    //
    // Left out of the virtio probe, which publishes its own device and has no
    // send path to reach: that image never runs attention at all. This is the
    // same shape as the question counter, which was gated one way and called
    // the other, and broke that build.
    #[cfg(not(feature = "virtio_network_probe"))]
    if super::the_lease::due(now) {
        if super::send_a_renewal().is_ok() {
            renewed.fetch_add(1, Ordering::Relaxed);
        } else {
            renewals_refused.fetch_add(1, Ordering::Relaxed);
        }
    }

    let freed = super::published_waiting_packets::with_waiting_packets(|packets| {
        packets.expire(now, super::waiting_packets::waits_for)
    })
    .unwrap_or_default();
    if freed > 0 {
        given_up_on.fetch_add(freed as u32, Ordering::Relaxed);
    }
    true
}
