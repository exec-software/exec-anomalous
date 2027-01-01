//! Only the opt-in proof links the freestanding Ny entry. This single-use
//! test fixture cannot discover or program an actual adapter.
use super::{fixture::*, *};
use core::{
    cell::UnsafeCell,
    fmt::Write,
    sync::atomic::{AtomicBool, Ordering},
};

unsafe extern "C" {
    fn exec_anomalous_vesper_radeon_resize_entry() -> i32;
}

struct context {
    ledger: bridge<'static>,
    device: bus,
}

struct slot {
    busy: AtomicBool,
    value: UnsafeCell<Option<context>>,
}

// SAFETY: with_slot exclusively borrows the cell while busy, returning no
// borrowed values. It never holds a borrow across a call into the driver.
unsafe impl Sync for slot {}
static session: slot = slot {
    busy: AtomicBool::new(false),
    value: UnsafeCell::new(None),
};
static started: AtomicBool = AtomicBool::new(false);

fn with_slot<T>(f: impl FnOnce(&mut Option<context>) -> T) -> Option<T> {
    session
        .busy
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .ok()?;
    // SAFETY: Only the successful acquirer reaches this cell.
    let result = f(unsafe { &mut *session.value.get() });
    session.busy.store(false, Ordering::Release);
    Some(result)
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vesper_radeon_resize_word(source: i64, index: i64) -> i64 {
    with_slot(|s| s.as_ref()?.ledger.word(source, index))
        .flatten()
        .unwrap_or(-1)
}

#[unsafe(no_mangle)]
extern "C" fn exec_anomalous_vesper_radeon_resize_step(
    id: i64,
    generation: i64,
    approval: i64,
) -> i64 {
    i64::from(
        with_slot(|s| {
            s.as_mut()
                .is_some_and(|c| c.ledger.step(&mut c.device, id, generation, approval))
        })
        .unwrap_or(false),
    )
}

fn run(lost: Option<action>, partial: bool, expected: outcome, effects: u8) -> Option<()> {
    let mut ledger = bridge::new(window, function, original, &[])?;
    let mut device = bus::new(lost);
    device.partial = partial;
    if !ledger.begin(&mut device, request) || ledger.available(original) || ledger.available(target)
    {
        return None;
    }
    with_slot(|s| {
        if s.is_some() {
            return None;
        }
        *s = Some(context { ledger, device });
        Some(())
    })??;
    // SAFETY: The sole BSP invokes the hash-checked, scalar, no-red-zone
    // object synchronously, with a fresh slot and no outstanding borrows.
    let result = unsafe { exec_anomalous_vesper_radeon_resize_entry() };
    let context {
        mut ledger,
        mut device,
    } = with_slot(Option::take)??;
    if ledger.finish(&mut device, result) != expected || device.effects != effects {
        return None;
    }
    // Each case describes a distinct simulated machine. Inspect the old
    // and new reservations before destroying that entire fixture.
    let valid = match expected {
        outcome::committed => {
            result == 0x52420001 && ledger.available(original) && !ledger.available(target)
        }
        outcome::restored => {
            result == 0x52420002
                && !ledger.available(original)
                && ledger.available(target)
                && device.live == initial
        }
        outcome::quarantined => {
            result == 0x52420004
                && !ledger.available(original)
                && !ledger.available(target)
                && blocks_fresh(&mut ledger, &mut device)
        }
        outcome::refused => false,
    };
    valid.then_some(())
}

pub(crate) fn report(serial: &mut impl Write) {
    use action::*;
    use outcome::*;
    let cases = [
        (None, false, committed, 4),
        (Some(disable_original), false, restored, 3),
        (Some(apply_target), false, restored, 5),
        (None, true, restored, 5),
        (Some(enable_target), false, restored, 7),
        (Some(seal_target), false, quarantined, 4),
        (Some(seal_original), true, quarantined, 5),
    ];
    let mut completed = 0;
    if !started.swap(true, Ordering::AcqRel) {
        for (lost, partial, expected, effects) in cases {
            if run(lost, partial, expected, effects).is_none() {
                break;
            }
            completed += 1;
        }
    }
    let ok = completed == cases.len();
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"platform.radeon.owner","level":"info","simulated":true,"verified":{ok},"cases":{completed},"hardware_access":false}}"#
    );
}
