//! One bounded output stream for the opt-in echo launch. The veil decides
//! which Linux invocation names this stream. Only the prepared native reply
//! can publish bytes read from the suspended caller.
use super::close_reply::closed_report_valid;
use super::registration::emit_field;
use super::*;
use crate::arch::x86_64::linux_loader_reply::follows_mapping;

pub(super) const sequence: u64 = stack_output::stat_sequence + 1;
const capacity: usize = 10;

pub(super) fn active(scenario: u64, call: u64) -> bool {
    echo_profile && scenario >= 29 && call == sequence
}

// Each standard stream may close once, in the order observed after the
// write. Closing the producer preserves data already captured by its reader.
pub(super) fn closing(scenario: u64, call: u64) -> bool {
    echo_profile
        && ((scenario >= 30 && call == sequence + 1) || (scenario >= 31 && call == sequence + 2))
}

#[derive(Default)]
pub(super) struct stream {
    early_rejections: u64,
    length_rejections: u64,
    pub(super) committed: Option<receipt>,
    pub(super) closed: u64,
}

pub(super) struct receipt {
    index: usize,
    address: u64,
    bytes: [u8; capacity],
    request: [u8; 80],
    report: [u8; 80],
    correlation: [u64; 4],
}

impl receipt {
    pub(super) fn matches(&self, authority: &scheduler_call_authorization) -> bool {
        authority.correlation_words() == self.correlation
    }
}

fn read_complete(copy: &copy_observation, address: u64) -> bool {
    copy.sequence == sequence
        && copy.address == address
        && copy.length == capacity
        && copy.attempts == capacity as u64
        && copy.successes == copy.attempts
        && copy.rejections == 0
}

impl runtime {
    #[inline(never)]
    pub(super) fn prepare_stdout(&mut self, result: u64) -> Option<receipt> {
        if !self.stat_successor()
            || self.stdout.committed.is_some()
            || self.waiting.is_some()
            || !self.scratch_is_clear()
        {
            return None;
        }
        let current = &self.boundaries[self.sequence as usize - 1];
        let address = current.arguments[1];
        let count = current.arguments[2];
        let heap = &self.heap.ready;
        if count != capacity as u64
            || address < heap.base
            || address.checked_add(count)? > heap.base.checked_add(heap.byte_length)?
        {
            return None;
        }
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        if !closed_report_valid(
            &report,
            self.scenario,
            sequence,
            stack_output::stat_sequence,
        ) {
            return None;
        }
        if self.copy.is_clear() && result == count {
            self.stdout.early_rejections += 1;
            return None;
        }
        if self.stdout.early_rejections != 1 || !read_complete(&self.copy, address) {
            return None;
        }
        if result != count {
            if result == count - 1 {
                self.stdout.length_rejections += 1;
            }
            return None;
        }
        if self.stdout.length_rejections != 1 {
            return None;
        }

        // Re-read the complete range under the same held call. A partial
        // journal or a write to the veil's own scratch cannot supply data.
        let authority = self.pending.as_ref()?;
        let mut bytes = [0; capacity];
        self.execution
            .copy_from_suspended_caller(
                &self.tasks,
                &self.circles,
                &self.scheduler,
                authority,
                address,
                &mut bytes,
            )
            .ok()?;
        if bytes != self.copy.bytes[..capacity] {
            return None;
        }
        Some(receipt {
            index: self.sequence as usize - 1,
            address,
            bytes,
            request: self.request,
            report,
            correlation: authority.correlation_words(),
        })
    }

    pub(super) fn stdout_successor(&self) -> bool {
        if !active(self.scenario, self.last_committed)
            || self.sequence != sequence + 1
            || self.caller_returns != sequence
            || self.raw_calls != self.sequence
            || !self.copy.is_clear()
        {
            return false;
        }
        let index = self.last_committed as usize - 1;
        let Some(receipt) = &self.stdout.committed else {
            return false;
        };
        self.boundaries[index].result_bits == capacity as u64
            && self.boundaries[index].fs_base == self.fs.after
            && self.boundaries[index + 1].fs_base == self.fs.after
            && receipt.correlation == self.reply_correlations[index]
            && follows_mapping(self.reply_correlations[index - 1], receipt.correlation, 1)
            && self.pending.as_ref().is_some_and(|authority| {
                authority.correlation_words() == self.reply_correlations[index + 1]
                    && follows_mapping(receipt.correlation, authority.correlation_words(), 1)
            })
    }

    pub(super) fn inspect_stream_close(&mut self, result: u64) -> bool {
        let already_closed = self.stdout.closed;
        if result != 0
            || self.sequence != sequence + already_closed + 1
            || !self.scratch_is_clear()
            || self.waiting.is_some()
            || !self.stage_bytes.iter().all(|byte| *byte == 0)
            || !match already_closed {
                0 => self.stdout_successor(),
                1 => self.stream_close_successor(),
                _ => false,
            }
        {
            return false;
        }
        let mut report = [0; 80];
        self.read_service_report(&mut report);
        closed_report_valid(&report, self.scenario, self.sequence, self.last_committed)
    }

    pub(super) fn stream_close_successor(&self) -> bool {
        if !closing(self.scenario, self.last_committed)
            || self.stdout.committed.is_none()
            || self.last_committed != sequence + self.stdout.closed
            || self.sequence != self.last_committed + 1
            || self.caller_returns != self.last_committed
            || self.raw_calls != self.sequence
            || !self.copy.is_clear()
        {
            return false;
        }
        let index = self.last_committed as usize - 1;
        let prior = self.reply_correlations[index - 1];
        let current = self.reply_correlations[index];
        self.boundaries[index].result_bits == 0
            && self.boundaries[index].fs_base == self.fs.after
            && self.boundaries[index + 1].fs_base == self.fs.after
            && self.path_copies[index].is_clear()
            && follows_mapping(prior, current, 1)
            && self.pending.as_ref().is_some_and(|authority| {
                authority.correlation_words() == self.reply_correlations[index + 1]
                    && follows_mapping(current, authority.correlation_words(), 1)
            })
    }

    pub(super) fn stdout_qualified(&self) -> bool {
        let stream = &self.stdout;
        if stream.closed != self.scenario.saturating_sub(29) {
            return false;
        }
        if !active(self.scenario, sequence) {
            return stream.committed.is_none()
                && stream.early_rejections == 0
                && stream.length_rejections == 0;
        }
        let Some(receipt) = stream.committed.as_ref() else {
            return false;
        };
        let index = receipt.index;
        let Some(copy) = self.path_copies.get(index) else {
            return false;
        };
        index == sequence as usize - 1
            && stream.early_rejections == 1
            && stream.length_rejections == 1
            && read_complete(copy, receipt.address)
            && receipt.bytes == copy.bytes[..capacity]
            && self.boundaries[index].arguments[1] == receipt.address
            && self.boundaries[index].arguments[2] == capacity as u64
            && self.boundaries[index].result_bits == capacity as u64
            && receipt.correlation == self.reply_correlations[index]
            && closed_report_valid(&receipt.report, self.scenario, sequence, sequence - 1)
    }
}

pub(super) fn emit(state: &mut runtime, serial: &mut serial_port) {
    let Some(receipt) = state.stdout.committed.as_mut() else {
        return;
    };
    let index = receipt.index;
    let _ = write!(
        serial,
        r#"{{"schema":1,"event":"kernel.linux_loader_entry_test.stdout_write","level":"info","scenario":{},"sequence":{},"next_sequence":{},"address":{},"length":{},"result_bits":{},"read_attempts":{},"early_rejections":{},"length_rejections":{}"#,
        state.scenario,
        sequence,
        sequence + 1,
        receipt.address,
        receipt.bytes.len(),
        state.boundaries[index].result_bits,
        state.path_copies[index].attempts,
        state.stdout.early_rejections,
        state.stdout.length_rejections
    );
    emit_field(serial, "bytes_hex", &receipt.bytes);
    emit_field(serial, "request_hex", &receipt.request);
    emit_field(serial, "service_before_hex", &receipt.report);
    for (key, words) in [
        (
            "previous_correlation_hex",
            &state.reply_correlations[index - 1],
        ),
        ("correlation_hex", &receipt.correlation),
        ("next_correlation_hex", &state.reply_correlations[index + 1]),
    ] {
        relro::emit_words(serial, key, words);
    }
    let _ = writeln!(serial, r#","committed":true,"readback_verified":true}}"#);
    for byte in &mut receipt.bytes {
        // SAFETY: The retired capture is exclusively held during emission.
        unsafe { ptr::write_volatile(byte, 0) };
    }
    state.stdout.committed = None;
}
