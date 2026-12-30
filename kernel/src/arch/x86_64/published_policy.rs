//! The one arrival policy, where anything in the kernel can reach it.
//!
//! The same shape as [`published_neighbours`](super::published_neighbours) and
//! for the same reason: a table that starts out empty needs no publish step,
//! only an answer to who is holding it. An empty policy is a perfectly good
//! state to be in -- it refuses everything, which is the default this kernel
//! wants anyway.
//!
//! # The borrow and the gate
//!
//! The gate takes this borrow and nothing else while it holds it. A handler
//! called **after** the gate's verdict may take the device, the neighbour
//! table or the waiting packets; none of them is taken here, so this borrow
//! cannot be the one that completes a cycle.

use super::arrival_policy::policy;
use core::sync::atomic::{AtomicBool, Ordering};

#[cfg(not(test))]
use core::cell::UnsafeCell;

static borrowed: AtomicBool = AtomicBool::new(false);

#[cfg(not(test))]
static rules: sole_policy = sole_policy(UnsafeCell::new(policy::new()));

/// A wrapper whose only purpose is to carry the promise below.
#[cfg(not(test))]
struct sole_policy(UnsafeCell<policy>);

// SAFETY: The cell is reached only through `with_policy`, which hands out the
// one `&mut` after winning a compare_exchange on `borrowed` and returns it
// before releasing. No other path in the kernel names `rules`.
#[cfg(not(test))]
unsafe impl Sync for sole_policy {}

/// Why a borrow was refused.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::arch) enum borrow_error {
    /// Somebody else holds it, which means a caller inside a borrow.
    busy,
}

#[cfg_attr(not(test), allow(dead_code))]
pub(in crate::arch) const fn busy_named(error: borrow_error) -> &'static str {
    match error {
        borrow_error::busy => "busy",
    }
}

/// Borrow the policy for the duration of one operation.
pub(in crate::arch) fn with_policy<R>(
    operation: impl FnOnce(&mut policy) -> R,
) -> Result<R, borrow_error> {
    if borrowed
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        return Err(borrow_error::busy);
    }

    #[cfg(not(test))]
    // SAFETY: This call won the exchange, so no other borrow is outstanding,
    // and the reference does not outlive `operation`.
    let answer = operation(unsafe { &mut *rules.0.get() });

    // The host build has no static policy: a test that wants one makes it.
    // What is tested here is the borrow, which is the part with a contract.
    #[cfg(test)]
    let answer = operation(&mut policy::new());

    borrowed.store(false, Ordering::Release);
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Both checks touch the same process-wide flag. Follow one borrow
    // through refusal and release without a competing host test.
    #[test]
    fn nested_borrow_is_refused_until_the_outer_borrow_returns() {
        let inner = with_policy(|_| with_policy(|_| ())).expect("the outer borrow");
        assert_eq!(inner, Err(borrow_error::busy));
        assert!(with_policy(|rules| rules.held()).is_ok());
        assert!(with_policy(|rules| rules.held()).is_ok());
    }

    #[test]
    fn the_refusal_is_named() {
        assert_eq!(busy_named(borrow_error::busy), "busy");
    }
}
