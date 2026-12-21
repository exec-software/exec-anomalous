//! Request staging and controller-only publication for the opt-in v4 session.

use super::super::super::super::native_conversation_store as store;
use super::*;
use renderer_bridge::{request, request_bytes};

pub(super) struct proposal {
    frame: [u8; request_bytes + reply_capacity],
    length: usize,
    pub(super) commits: u64,
}

impl proposal {
    pub(super) fn new() -> Self {
        Self {
            frame: [0; request_bytes + reply_capacity],
            length: 0,
            commits: 0,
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
            request::frame_length_v4(&header)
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

    pub(super) fn bytes(&self) -> &[u8] {
        &self.frame[request_bytes..self.length]
    }

    pub(super) fn clear(&mut self) {
        scrub(&mut self.frame[..self.length]);
        self.length = 0;
    }
}

pub(super) fn commit(
    serial: &mut serial_port,
    id: u64,
    device: &mut device,
    reply: &[u8],
    was_absent: bool,
) -> bool {
    // Only the admitted reader's complete success envelope is publishable.
    let payload = reply
        .strip_prefix(br#"{"ok":true,"result":"#)
        .and_then(|bytes| bytes.strip_suffix(b"}"))
        .filter(|bytes| bytes.starts_with(b"{") && bytes.ends_with(b"}"))
        .unwrap_or_else(|| fail("conversation_update_envelope"));
    let before = device.counters();
    // A read of missing state still returns the canonical empty document.
    // Preserve absence when the first request makes no effective change.
    let changed = !(was_absent && payload == anomalous_native_runtime::conversation_update::empty)
        && store::commit(device, payload).unwrap_or_else(|_| fail("conversation_commit"));
    let after = device.counters();
    if after.sectors_written != before.sectors_written + 7 * u64::from(changed)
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
