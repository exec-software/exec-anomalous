//! Reading the clock from outside an interrupt gate, or saying that it cannot
//! be read.
//!
//! The coarse monotonic clock is advanced by the timer interrupt and read
//! through `time::now_if_disabled`, whose contract is explicit: **maskable
//! interrupts must be disabled.** Every reader before the network stack ran
//! inside an interrupt gate, where that already holds.
//!
//! # This used to roll its own, and should not have
//!
//! [ADR 0343](../../../../docs/adr/0343-a-moment-in-which-to-read-a-clock.md)
//! wrote a flags-read-`cli`-restore bracket here. The kernel already had
//! `interrupts::with_external_interrupts_disabled`, documented as *"the safe
//! bridge for consumers of the kernel's interrupt-owned `UnsafeCell` state"* --
//! which is exactly what this clock is. This now uses it, and keeps no
//! assembly of its own.
//!
//! The house bridge is not merely the same thing already written. It is
//! **stricter in a way that matters**: it refuses unless the interrupt backend
//! is prepared *and* interrupts were already enabled. The bracket written here
//! checked neither, so before the backend was ready it would hand back `0` --
//! not a reading of a clock that stands at zero, but a reading of **no clock at
//! all**, indistinguishable from the real thing.

use core::sync::atomic::{AtomicU32, Ordering};

/// How many readings have been refused, and how many granted.
///
/// Counted rather than inferred. A refusal is the honest answer during network
/// bring-up, where the timer is not yet delivering, and seeing the count rise
/// there is how the refusal path is known to be real and reachable rather than
/// merely written.
static refused: AtomicU32 = AtomicU32::new(0);
static granted: AtomicU32 = AtomicU32::new(0);

/// How many readings have been refused so far.
pub(super) fn refusals() -> u32 {
    refused.load(Ordering::Relaxed)
}

/// How many readings have been granted so far.
pub(super) fn grants() -> u32 {
    granted.load(Ordering::Relaxed)
}

/// The coarse monotonic tick, or `None` if no sound reading can be taken.
///
/// `None` is not "zero". It means the timer is not yet delivering, so there is
/// no time to read -- and a caller must not substitute a number for it, which
/// is why this does not return one.
pub(super) fn tick_now() -> Option<u64> {
    let reading = super::interrupts::with_external_interrupts_disabled(|| {
        // SAFETY: The bridge holds IF clear for this closure and succeeds only
        // when the backend is prepared and interrupts were enabled on entry,
        // which is the clock's exclusion contract: the timer cannot run, no
        // NMI or exception path is taken here, and no other processor exists.
        unsafe { crate::time::now_if_disabled() }.tick()
    });
    match reading {
        Some(_) => granted.fetch_add(1, Ordering::Relaxed),
        None => refused.fetch_add(1, Ordering::Relaxed),
    };
    reading
}
