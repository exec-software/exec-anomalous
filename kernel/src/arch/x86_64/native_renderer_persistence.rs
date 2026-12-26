//! Private staging and controller-only publication for v4 and v5 sessions.

use super::super::super::super::native_conversation_store as store;
use super::*;
use renderer_bridge::{request, request_bytes};
#[cfg(feature = "native_renderer_baseline_test")]
pub(super) const save_length: u64 = 129328;
#[cfg(feature = "native_renderer_baseline_test")]
pub(super) const save_name: &[u8] = b"opt/anomalous-renderer-save";
#[cfg(feature = "native_renderer_baseline_test")]
pub(super) const save_fnv: u64 = 0xaef5261ca818d2c7;
pub(super) const save_ceiling: u64 = if cfg!(feature = "native_renderer_baseline_test") {
    1
} else {
    conversation::full_ceiling
};
pub(super) const denied_ceiling: u64 = if cfg!(feature = "native_renderer_baseline_test") {
    0
} else {
    conversation::denied_ceiling
};
pub(super) const save_fuel: u64 = if cfg!(feature = "native_renderer_baseline_test") {
    anomalous_native_runtime::execution_report::save_fuel
} else {
    anomalous_native_runtime::execution_report::conversation_fuel
};

pub(super) struct proposal {
    #[cfg(not(feature = "native_renderer_baseline_test"))]
    frame: [u8; request_bytes + reply_capacity],
    #[cfg(feature = "native_renderer_baseline_test")]
    frame: &'static mut [u8; request_bytes + reply_capacity],
    length: usize,
    pub(super) commits: u64,
    #[cfg(feature = "native_renderer_baseline_test")]
    pub(super) page_commits: u64,
}

impl proposal {
    pub(super) fn new(
        #[cfg(feature = "native_renderer_baseline_test")] frame: &'static mut [u8; request_bytes
                         + reply_capacity],
    ) -> Self {
        Self {
            #[cfg(feature = "native_renderer_baseline_test")]
            frame,
            #[cfg(not(feature = "native_renderer_baseline_test"))]
            frame: [0; request_bytes + reply_capacity],
            length: 0,
            commits: 0,
            #[cfg(feature = "native_renderer_baseline_test")]
            page_commits: 0,
        }
    }

    pub(super) fn receive(
        &mut self,
        bridge: &mut serial_port,
        format: reply_format,
        header: [u8; request_bytes],
    ) -> &[u8] {
        self.length = if format == reply_format::persistent {
            // An untrusted size outside this frame cannot be resynchronized.
            if cfg!(feature = "native_renderer_baseline_test") {
                request::frame_length_v5(&header)
            } else {
                request::frame_length_v4(&header)
            }
            .unwrap_or_else(|_| fail("conversation_request_framing"))
        } else {
            request_bytes
        };
        self.frame[..request_bytes].copy_from_slice(&header);
        if self.length > request_bytes {
            bridge
                .receive_raw(&mut self.frame[request_bytes..self.length])
                .unwrap_or_else(|error| fail(error));
        }
        &self.frame[..self.length]
    }

    #[cfg(feature = "native_renderer_baseline_test")]
    pub(super) fn local_update(
        &mut self,
        window: &mut window::presenter,
        method: u32,
        disk: Option<&mut device>,
    ) -> bool {
        let output = &mut self.frame[request_bytes..];
        let length = self.length - request_bytes;
        self.length = request_bytes;
        let update = if method == renderer_bridge::assistant_reply {
            // Only text crosses this boundary. The window copies it before
            // replacing the frame with its own conditional Matrix proposal.
            window.assistant_proposal(length, output)
        } else if length == 0 {
            let patch = window.wait_for_draft(output, method);
            if method == renderer_bridge::thread_chat && window.continuing() {
                disk.and_then(|disk| continuation(window, disk, output))
            } else {
                patch
            }
        } else {
            None
        };
        match update {
            Some(n) if (1..=output.len()).contains(&n) => {
                self.length += n;
                true
            }
            _ => {
                scrub(output);
                false
            }
        }
    }

    /// Keep the existing eight-frame session budget. One bodyless method
    /// owns this bounded subexchange, with no live task or storage grant.
    #[cfg(feature = "native_renderer_baseline_test")]
    pub(super) fn receive_stream(
        &mut self,
        bridge: &mut serial_port,
        window: &mut window::presenter,
        id: u64,
    ) -> bool {
        use renderer_bridge::stream::{action, outcome, receiver, record_bytes};
        let mut turn = receiver::new(id);
        let mut record = [0; record_bytes];
        let mut status = if window.stream_cancelled() {
            outcome::cancelled
        } else {
            outcome::continuing
        };
        loop {
            bridge
                .send_raw(&turn.acknowledgement(status))
                .unwrap_or_else(|error| fail(error));
            if status != outcome::continuing {
                return status == outcome::finished;
            }
            bridge
                .receive_progress(&mut record, || window.poll())
                .unwrap_or_else(|error| fail(error));
            // Also service Esc when the peer sends records back to back.
            window.poll();
            let cancelled = window.stream_cancelled();
            status = match turn.accept(&record, cancelled) {
                action::progress(chunk) if chunk.is_empty() || window.preview_chunk(chunk) => {
                    outcome::continuing
                }
                action::finish => {
                    let output = &mut self.frame[request_bytes..];
                    if let Some(length) = window.finish_stream(output) {
                        self.length = request_bytes + length;
                        outcome::finished
                    } else {
                        scrub(output);
                        outcome::refused
                    }
                }
                _ if cancelled => outcome::cancelled,
                _ => outcome::refused,
            };
            scrub(&mut record);
        }
    }

    pub(super) fn bytes(&self) -> &[u8] {
        &self.frame[request_bytes..self.length]
    }

    pub(super) fn clear(&mut self) {
        scrub(&mut self.frame[..self.length]);
        self.length = 0;
    }
}

/// F9 searches while the controller owns the disk and no task is live.
/// Do not strand a new segment behind a page that F8 cannot traverse.
/// The proposal frame is private scratch until the destination is chosen.
#[cfg(feature = "native_renderer_baseline_test")]
fn continuation(
    window: &mut window::presenter,
    disk: &mut device,
    output: &mut [u8],
) -> Option<usize> {
    const prefix: &[u8] = br#"{"ok":true,"result":"#;
    let end = output.len() - 1;
    for target in window.page() + 1..renderer_bridge::history_pages {
        match store::load_history(disk, target, &mut output[prefix.len()..end]) {
            Ok(None) => return window.continuation(target, output),
            Ok(Some(length)) => {
                output[..prefix.len()].copy_from_slice(prefix);
                let last = prefix.len() + length;
                output[last] = b'}';
                let valid = window.can_visit(&output[..=last]);
                scrub(&mut output[..=last]);
                if !valid {
                    break;
                }
            }
            Err(store::error::corrupt | store::error::invalid_size) => break,
            Err(_) => fail("conversation_recovery"),
        }
    }
    None
}

pub(super) fn commit(
    serial: &mut serial_port,
    id: u64,
    device: &mut device,
    reply: &[u8],
    was_absent: bool,
    #[cfg(feature = "native_renderer_baseline_test")] page: usize,
) -> bool {
    // Only the admitted reader's complete success envelope is publishable.
    let payload = reply
        .strip_prefix(br#"{"ok":true,"result":"#)
        .and_then(|bytes| bytes.strip_suffix(b"}"))
        .filter(|bytes| bytes.starts_with(b"{") && bytes.ends_with(b"}"))
        .unwrap_or_else(|| fail("conversation_update_envelope"));
    #[cfg(not(feature = "native_renderer_baseline_test"))]
    use store::commit as publish;
    #[cfg(feature = "native_renderer_baseline_test")]
    let publish = |disk: &mut device, bytes: &[u8]| store::commit_history(disk, page, bytes);
    #[cfg(feature = "native_renderer_baseline_test")]
    let writes = if page == 0 { 129 } else { 33 };
    #[cfg(not(feature = "native_renderer_baseline_test"))]
    let writes = 7;
    let before = device.counters();
    // A read of missing state still returns the canonical empty document.
    // Preserve absence when the first request makes no effective change.
    let changed = !(was_absent && payload == anomalous_native_runtime::conversation_update::empty)
        && publish(device, payload).unwrap_or_else(|error| {
            // Only kernel-defined error variants and counters cross COM1.
            // A failed flush can leave an uncertain publication. Never replay.
            let after = device.counters();
            let _ = writeln!(
                serial,
                r#"{{"schema":1,"event":"{event_prefix}.conversation_commit_failed","level":"error","request_id":{id},"error":"{error:?}","commands_issued":{},"commands_completed":{},"sector_writes":{},"sector_flushes":{}}}"#,
                after.commands_issued - before.commands_issued,
                after.commands_completed - before.commands_completed,
                after.sectors_written - before.sectors_written,
                after.flushes - before.flushes,
            );
            fail("conversation_commit")
        });
    let after = device.counters();
    if after.sectors_written != before.sectors_written + writes * u64::from(changed)
        || after.flushes != before.flushes + 2 * u64::from(changed)
    {
        fail("conversation_publication_evidence");
    }
    let _ = writeln!(
        serial,
        r#"{{"schema":1,"event":"{event_prefix}.conversation_commit","level":"info","request_id":{id},"changed":{changed},"bytes":{},"verified":true}}"#,
        payload.len()
    );
    changed
}

#[cfg(feature = "native_renderer_baseline_test")]
impl proposal {
    /// The update task has retired. Replace the untrusted request with its
    /// private candidate, retaining it until the independent reader returns.
    pub(super) fn stage_candidate(&mut self, data: &mut [u8]) {
        self.clear();
        self.length = request_bytes + data.len();
        self.frame[request_bytes..self.length].copy_from_slice(data);
        scrub(data);
    }

    pub(super) fn matches(&self, reply: &[u8]) -> bool {
        reply
            .strip_prefix(br#"{"ok":true,"result":"#)
            .and_then(|data| data.strip_suffix(b"}"))
            == Some(self.bytes())
    }
}

/// A refusal publishes nothing. In v5 malformed text can be refused before
/// the first NIL instruction, after the task has consumed both input grants.
pub(super) fn validate_failure(value: &report<'_>, seen: &snapshot::observation) -> bool {
    if !cfg!(feature = "native_renderer_baseline_test") {
        return conversation::validate_failure(value, seen)
            || (value.status() == status::execution_refused
                && matches!(value.reason(), reason::service | reason::nildata_limit)
                && (1..=save_fuel).contains(&value.instructions()));
    }
    match value.status() {
        status::returned => value.result() == Some(42),
        status::execution_refused => match value.reason() {
            reason::service => value.instructions() <= save_fuel,
            reason::instruction_limit => value.instructions() == save_fuel,
            reason::output_limit
            | reason::output_policy
            | reason::text_limit
            | reason::nildata_limit
            | reason::array_limit
            | reason::record_limit => (1..=save_fuel).contains(&value.instructions()),
            _ => false,
        },
        _ => false,
    }
}
