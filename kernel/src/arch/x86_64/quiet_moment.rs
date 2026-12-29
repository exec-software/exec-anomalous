//! Reading something the timer interrupt is allowed to change.
//!
//! The coarse monotonic clock is advanced by the timer interrupt and read
//! through `time::now_if_disabled`, whose contract is explicit: **maskable
//! interrupts must be disabled.** Before [ADR 0339](../../../../docs/adr/0339-the-first-thing-we-did-not-ask-for.md)
//! every caller in this kernel satisfied that by running inside an interrupt
//! gate, where they already are.
//!
//! The network stack is the first caller that does not. It now runs after
//! `enable_external_interrupts`, with interrupts **on**, so it cannot read the
//! clock without a moment in which the timer cannot run.
//!
//! # Why not simply call it anyway
//!
//! The clock is a multi-word value behind an `UnsafeCell` with no
//! synchronisation of its own -- that is what its unsafe accessors are saying.
//! A reader preempted by the timer mid-read sees one word from before the tick
//! and one from after. The value that comes back is not merely stale, which
//! the contract allows; it is a time that never existed.
//!
//! # What this does not make safe
//!
//! It closes a window, it does not create a lock. The work must be **short and
//! must not fault**: a page fault or any other exception inside it reaches a
//! handler that may itself read the clock, and nothing here excludes that.
//! Nothing that can block, wait, or borrow anything belongs in it.

use core::arch::asm;

/// Bit 9 of the flags register: whether maskable interrupts are enabled.
const interrupts_enabled: u64 = 1 << 9;

/// Whether maskable interrupts are enabled right now.
pub(super) fn interrupts_are_enabled() -> bool {
    let flags: u64;
    // SAFETY: Reads the flags register into a register and changes nothing.
    unsafe { asm!("pushfq", "pop {}", out(reg) flags, options(preserves_flags)) };
    flags & interrupts_enabled != 0
}

/// Run `work` with maskable interrupts disabled, then put them back as they
/// were.
///
/// Restores rather than enables: a caller that was already running with
/// interrupts disabled -- inside a handler, say -- must not come out of this
/// with them on. Enabling unconditionally would be a one-line way to make an
/// interrupt handler re-entrant.
pub(super) fn in_a_quiet_moment<R>(work: impl FnOnce() -> R) -> R {
    let was_enabled = interrupts_are_enabled();
    if was_enabled {
        // SAFETY: Masks maskable interrupts on this processor. Restored below,
        // on every path out of this function, because `work` is not permitted
        // to unwind: the kernel is built with panic = abort.
        unsafe { asm!("cli", options(nomem, nostack, preserves_flags)) };
    }
    let answer = work();
    if was_enabled {
        // SAFETY: Restores the state read above, and only that state.
        unsafe { asm!("sti", options(nomem, nostack, preserves_flags)) };
    }
    answer
}

/// The coarse monotonic tick, read from a caller that may have interrupts on.
pub(super) fn tick_now() -> u64 {
    in_a_quiet_moment(|| {
        // SAFETY: Interrupts are masked for the length of this closure, which
        // is the clock's exclusion contract: the timer cannot run, no NMI or
        // exception path is taken here, and no other processor is started.
        unsafe { crate::time::now_if_disabled() }.tick()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flag_is_bit_nine() {
        // Named rather than spelled 0x200 at the use site. The wrong bit here
        // would have this kernel restore some other flag, or none.
        assert_eq!(interrupts_enabled, 0x200);
        assert_eq!(interrupts_enabled.trailing_zeros(), 9);
    }
}
