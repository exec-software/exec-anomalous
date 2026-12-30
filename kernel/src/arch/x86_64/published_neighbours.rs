//! The one neighbour table, where anything in the kernel can reach it.
//!
//! The same problem as
//! [`published_network_device`](super::published_network_device) and a
//! **simpler** answer, which is the point of it being its own module rather
//! than a second copy of that one. A device has to be found before it exists,
//! so that slot needs an empty state and a publish step. A table of what is
//! known starts out knowing nothing, which is a perfectly good state to be in:
//! it is `const`-constructed at boot and the only question left is who is
//! holding it.
//!
//! So: no publish, no absent, one refusal instead of two.

use super::neighbours::neighbours;
use core::sync::atomic::{AtomicBool, Ordering};

#[cfg(not(test))]
use core::cell::UnsafeCell;

static borrowed: AtomicBool = AtomicBool::new(false);

#[cfg(not(test))]
static known: sole_table = sole_table(UnsafeCell::new(neighbours::new()));

/// A wrapper whose only purpose is to carry the promise below.
#[cfg(not(test))]
struct sole_table(UnsafeCell<neighbours>);

// SAFETY: The cell is reached only through `with_neighbours`, which hands out
// the one `&mut` after winning a compare_exchange on `borrowed` and returns it
// before releasing. No other path in the kernel names `known`.
#[cfg(not(test))]
unsafe impl Sync for sole_table {}

/// Why a borrow was refused.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum borrow_error {
    /// Somebody else holds it. A caller reached by this is calling from inside
    /// a borrow, which is a fault in the caller and not a condition to wait on
    /// -- there is nobody else to release it.
    busy,
}

pub(super) const fn busy_named(error: borrow_error) -> &'static str {
    match error {
        borrow_error::busy => "busy",
    }
}

/// Borrow the table for the duration of one operation.
///
/// Soundness is the exchange and not who calls this: whoever wins it holds the
/// only `&mut` until the operation returns.
pub(super) fn with_neighbours<R>(
    operation: impl FnOnce(&mut neighbours) -> R,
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
    let answer = operation(unsafe { &mut *known.0.get() });

    // The host build has no static table: a test that wants one makes it. What
    // is tested here is the borrow, which is the part with a contract.
    #[cfg(test)]
    let answer = operation(&mut neighbours::new());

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
        let inner = with_neighbours(|_| with_neighbours(|_| ())).expect("the outer borrow");
        assert_eq!(inner, Err(borrow_error::busy));
        assert!(with_neighbours(|known| known.known()).is_ok());
        assert!(with_neighbours(|known| known.known()).is_ok());
    }

    #[test]
    fn the_refusal_is_named() {
        assert_eq!(busy_named(borrow_error::busy), "busy");
    }
}
