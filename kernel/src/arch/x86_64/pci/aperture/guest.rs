//! Only the opt-in proof links the freestanding Ny entry. This single-use
//! test fixture cannot discover or program an actual adapter.
use super::{
    configuration::{fault, simulated},
    fixture::*,
    *,
};
use core::{
    cell::UnsafeCell,
    fmt::Write,
    sync::atomic::{AtomicBool, Ordering},
};

unsafe extern "C" {
    fn exec_anomalous_vesper_radeon_resize_entry() -> i32;
}

// One static slot. Keep both fixtures inline so no heap or stack
// reference is needed across the freestanding driver call.
#[allow(clippy::large_enum_variant)]
enum backend {
    endpoint(bus),
    registers(simulated),
}

struct context {
    ledger: bridge<'static>,
    device: backend,
}

impl context {
    fn step(&mut self, id: i64, generation: i64, approval: i64) -> bool {
        match &mut self.device {
            backend::endpoint(b) => self.ledger.step(b, id, generation, approval),
            backend::registers(b) => self.ledger.step(b, id, generation, approval),
        }
    }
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
        with_slot(|s| s.as_mut().is_some_and(|c| c.step(id, generation, approval)))
            .unwrap_or(false),
    )
}

#[derive(Clone, Copy)]
enum scenario {
    endpoint(Option<action>, bool),
    registers(fault),
}

fn run(case: scenario, expected: outcome, effects: u8) -> Option<()> {
    let mut ledger = bridge::new(window, function, original, &[])?;
    let device = match case {
        scenario::endpoint(lost, partial) => {
            let mut b = bus::new(lost);
            b.partial = partial;
            ledger.begin(&mut b, request).then_some(())?;
            backend::endpoint(b)
        }
        scenario::registers(failure) => {
            let mut b = simulated::new(grant, failure);
            ledger.begin(&mut b, request).then_some(())?;
            backend::registers(b)
        }
    };
    if ledger.available(original) || ledger.available(target) {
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
    let (observed, count) = match &mut device {
        backend::endpoint(b) => (ledger.finish(b, result), b.effects),
        backend::registers(b) => (ledger.finish(b, result), b.effects()),
    };
    if observed != expected || count != effects {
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
                && ledger.assigned == original
        }
        outcome::quarantined => {
            result == 0x52420004
                && !ledger.available(original)
                && !ledger.available(target)
                && match &mut device {
                    backend::endpoint(b) => blocks_fresh(&mut ledger, b),
                    backend::registers(b) => b.blocks_fresh(&mut ledger),
                }
        }
        outcome::refused => false,
    };
    valid.then_some(())
}

pub(crate) fn report(serial: &mut impl Write) {
    use action::*;
    use outcome::*;
    use scenario::*;
    let cases = [
        (endpoint(None, false), committed, 4),
        (endpoint(Some(disable_original), false), restored, 3),
        (endpoint(Some(apply_target), false), restored, 5),
        (endpoint(None, true), restored, 5),
        (endpoint(Some(enable_target), false), restored, 7),
        (endpoint(Some(seal_target), false), quarantined, 4),
        (endpoint(Some(seal_original), true), quarantined, 5),
        (registers(fault::none), committed, 6),
        (registers(fault::lost_size), restored, 7),
        (registers(fault::missing_drain), quarantined, 2),
    ];
    let mut completed = 0;
    if !started.swap(true, Ordering::AcqRel) {
        for (case, expected, effects) in cases {
            if run(case, expected, effects).is_none() {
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
