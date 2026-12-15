#![forbid(unsafe_code)]

//! Retained clock binding for the bounded ANPG delivery gate.
//!
//! Only the authenticated BSP dispatcher supplies samples. The launch
//! controller binds authority to a live task identity before publication.

use anomalous_native_runtime::program_status;

use super::interrupts::{pit_divisor, pit_input_hz};
use crate::identity::task_identity;
use crate::time::{boot_timebase, monotonic_instant};

pub(super) struct read_request {
    pub caller: task_identity,
    pub sequence: u64,
    /// Reserved RDI, RSI, RDX and R8 words, in that order.
    pub reserved: [u64; 4],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct read_reply {
    pub status: u64,
    pub sequence: u64,
    pub milliseconds: i64,
}

impl read_reply {
    const fn rejected(status: u64) -> Self {
        Self {
            status,
            sequence: 0,
            milliseconds: 0,
        }
    }
}

pub(super) struct state {
    identity: task_identity,
    granted: bool,
    closed: bool,
    next_sequence: u64,
    last_tick: Option<u64>,
    first_ms: i64,
    last_ms: i64,
}

impl state {
    pub(super) const fn new(identity: task_identity, granted: bool) -> Self {
        Self {
            identity,
            granted,
            closed: false,
            next_sequence: 1,
            last_tick: None,
            first_ms: 0,
            last_ms: 0,
        }
    }

    pub(super) const fn last_sequence(&self) -> u64 {
        self.next_sequence - 1
    }

    pub(super) const fn first_ms(&self) -> i64 {
        self.first_ms
    }

    pub(super) const fn last_ms(&self) -> i64 {
        self.last_ms
    }

    pub(super) const fn is_revoked(&self) -> bool {
        self.closed && !self.granted
    }

    pub(super) fn close(&mut self) {
        self.closed = true;
        self.granted = false;
    }

    pub(super) fn read(
        &mut self,
        request: read_request,
        sample: impl FnOnce() -> Option<monotonic_instant>,
    ) -> read_reply {
        if self.closed {
            return read_reply::rejected(program_status::closed);
        }
        if !self.granted || request.caller != self.identity {
            return read_reply::rejected(program_status::denied);
        }
        if request.sequence != self.next_sequence || request.reserved != [0; 4] {
            return read_reply::rejected(program_status::invalid);
        }
        let Some(next_sequence) = self.next_sequence.checked_add(1) else {
            return read_reply::rejected(program_status::invalid);
        };
        let Some(instant) = sample() else {
            return read_reply::rejected(program_status::unavailable);
        };
        let Some(milliseconds) = milliseconds(instant) else {
            return read_reply::rejected(program_status::unavailable);
        };
        if self.last_tick.is_some_and(|last| instant.tick() < last) {
            return read_reply::rejected(program_status::unavailable);
        }
        if request.sequence == 1 {
            self.first_ms = milliseconds;
        }
        self.last_ms = milliseconds;
        self.last_tick = Some(instant.tick());
        self.next_sequence = next_sequence;
        read_reply {
            status: program_status::ok,
            sequence: request.sequence,
            milliseconds,
        }
    }
}

fn milliseconds(instant: monotonic_instant) -> Option<i64> {
    if instant.timebase() != boot_timebase || instant.is_saturated() {
        return None;
    }
    // A PIT interrupt advances by one divisor period. Form the exact ratio
    // before rounding down to milliseconds or checking the signed ABI range.
    let milliseconds = u128::from(instant.tick())
        .checked_mul(u128::from(pit_divisor))?
        .checked_mul(1_000)?
        .checked_div(u128::from(pit_input_hz))?;
    i64::try_from(milliseconds).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        identity::{circle_id, task_id},
        time::{monotonic_clock, timebase_id},
    };

    fn identity(task_generation: u64, circle_generation: u64) -> task_identity {
        task_identity::new(
            task_id::try_from_parts(2, task_generation).unwrap(),
            circle_id::try_from_parts(3, circle_generation).unwrap(),
        )
    }

    fn request(sequence: u64) -> read_request {
        read_request {
            caller: identity(7, 4),
            sequence,
            reserved: [0; 4],
        }
    }

    fn sample(tick: u64) -> Option<monotonic_instant> {
        Some(monotonic_instant::new(boot_timebase, tick))
    }

    #[test]
    fn closed_ungranted_and_foreign_requests_never_sample() {
        let mut bound = state::new(identity(7, 4), false);
        assert_eq!(
            bound.read(request(1), || panic!("ungranted sample")),
            read_reply::rejected(program_status::denied)
        );
        let mut bound = state::new(identity(7, 4), true);
        for caller in [identity(6, 4), identity(7, 3)] {
            let foreign = read_request {
                caller,
                ..request(1)
            };
            assert_eq!(
                bound.read(foreign, || panic!("foreign sample")),
                read_reply::rejected(program_status::denied)
            );
        }
        bound.close();
        assert!(bound.is_revoked());
        assert_eq!(
            bound.read(request(1), || panic!("closed sample")),
            read_reply::rejected(program_status::closed)
        );
        assert_eq!(bound.last_sequence(), 0);
    }

    #[test]
    fn reserved_registers_and_wrong_sequences_never_sample() {
        let mut bound = state::new(identity(7, 4), true);
        let first = bound.read(request(1), || sample(u64::from(pit_input_hz)));
        assert_eq!(first.status, program_status::ok);
        assert_eq!(first.sequence, 1);
        assert_eq!(first.milliseconds, i64::from(pit_divisor) * 1_000);
        for index in 0..4 {
            let mut bad = request(2);
            bad.reserved[index] = 1;
            assert_eq!(
                bound.read(bad, || panic!("reserved sample")),
                read_reply::rejected(program_status::invalid)
            );
        }
        for sequence in [0, 1, 3, u64::MAX] {
            assert_eq!(
                bound.read(request(sequence), || panic!("out-of-order sample")),
                read_reply::rejected(program_status::invalid)
            );
        }
        let second = bound.read(request(2), || sample(u64::from(pit_input_hz)));
        assert_eq!(
            second,
            read_reply {
                sequence: 2,
                ..first
            }
        );
        assert_eq!(bound.last_sequence(), 2);
        assert_eq!(bound.first_ms(), first.milliseconds);
        assert_eq!(bound.last_ms(), first.milliseconds);
        bound.next_sequence = u64::MAX;
        assert_eq!(
            bound.read(request(u64::MAX), || panic!("exhausted sequence sampled")),
            read_reply::rejected(program_status::invalid)
        );
    }

    #[test]
    fn unavailable_samples_leave_committed_state_unchanged() {
        let mut bound = state::new(identity(7, 4), true);
        let first = bound.read(request(1), || sample(5));
        assert_eq!(first.status, program_status::ok);
        let mut saturated = monotonic_clock::new(boot_timebase);
        saturated.advance(u64::MAX);
        for unavailable in [
            None,
            sample(4),
            Some(monotonic_instant::new(timebase_id::new(1, 1), 5)),
            Some(monotonic_instant::new(timebase_id::new(0, 2), 5)),
            Some(saturated.advance(1)),
            sample(u64::MAX),
        ] {
            assert_eq!(
                bound.read(request(2), || unavailable),
                read_reply::rejected(program_status::unavailable)
            );
            assert_eq!(bound.last_sequence(), 1);
            assert_eq!(bound.last_ms(), first.milliseconds);
        }
        let retry = bound.read(request(2), || sample(6));
        assert_eq!(retry.status, program_status::ok);
        assert_eq!(bound.last_sequence(), 2);
        assert!(retry.milliseconds > first.milliseconds);
    }
}
