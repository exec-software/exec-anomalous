//! A single method-12 exchange. Every record has a fixed extent so even a
//! malformed inner length can be consumed without losing the next v5 header.
//! Only an admitted finish can hand off text for independent publication.

use super::maximum_assistant_bytes;

const header: usize = 24;
const chunk_bytes: usize = 128;
pub const record_bytes: usize = header + chunk_bytes;
const record_limit: u16 = 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum action<'a> {
    progress(&'a str),
    finish,
    abort,
}

/// Every terminal acknowledgement precedes the ordinary v5 result.
/// Even "finished" only accepts the text for validation, never a disk commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum outcome {
    continuing = 0,
    cancelled = 1,
    refused = 2,
    finished = 3,
}

pub struct receiver {
    request: u64,
    sequence: u16,
    used: u16,
}

impl receiver {
    pub const fn new(request: u64) -> Self {
        Self {
            request,
            sequence: 0,
            used: 0,
        }
    }

    pub fn acknowledgement(&self, status: outcome) -> [u8; header] {
        let mut bytes = [0; header];
        bytes[..8].copy_from_slice(b"ANMSA001");
        bytes[8..16].copy_from_slice(&self.request.to_le_bytes());
        bytes[16..18].copy_from_slice(&self.sequence.to_le_bytes());
        bytes[18..20].copy_from_slice(&self.used.to_le_bytes());
        bytes[20..22].copy_from_slice(&(status as u16).to_le_bytes());
        bytes
    }

    /// The caller ends the exchange on the first abort, cancellation or
    /// finish. A heartbeat spends a record even though it advances no bytes.
    pub fn accept<'a>(&mut self, frame: &'a [u8; record_bytes], cancelled: bool) -> action<'a> {
        self.sequence = self.sequence.saturating_add(1);
        let word = |i: usize| u16::from_le_bytes([frame[i], frame[i + 1]]);
        let length = usize::from(word(22));
        let opcode = word(20);
        if cancelled
            || self.sequence > record_limit
            || &frame[..8] != b"ANMST001"
            || frame[8..16] != self.request.to_le_bytes()
            || word(16) != self.sequence
            || word(18) != self.used
            || length > chunk_bytes
            || frame[header + length..].iter().any(|&byte| byte != 0)
        {
            return action::abort;
        }
        if opcode == 1 && length == 0 && self.used > 0 {
            return action::finish;
        }
        // Opcode 2 ends the stream without publication. Treat unknown
        // opcodes, malformed terminals and exhausted budgets the same way.
        if opcode != 0
            || self.sequence == record_limit
            || usize::from(self.used) + length > maximum_assistant_bytes
        {
            return action::abort;
        }
        let Ok(chunk) = core::str::from_utf8(&frame[header..header + length]) else {
            return action::abort;
        };
        if chunk
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\t' | '\n'))
        {
            return action::abort;
        }
        self.used += length as u16;
        action::progress(chunk)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer_bridge::{
        assistant_stream, error, open_session, request, session, session_action, status,
    };

    fn record(seq: u16, offset: u16, code: u16, text: &[u8]) -> [u8; record_bytes] {
        let mut frame = [0; record_bytes];
        frame[..8].copy_from_slice(b"ANMST001");
        frame[8..16].copy_from_slice(&7u64.to_le_bytes());
        frame[16..18].copy_from_slice(&seq.to_le_bytes());
        frame[18..20].copy_from_slice(&offset.to_le_bytes());
        frame[20..22].copy_from_slice(&code.to_le_bytes());
        frame[22..24].copy_from_slice(&(text.len() as u16).to_le_bytes());
        frame[24..24 + text.len()].copy_from_slice(text);
        frame
    }

    #[test]
    fn stream_is_bodyless_and_exclusive_to_v5() {
        let opening = request::try_new(1, open_session).unwrap();
        let start = request::try_new(7, assistant_stream).unwrap();
        assert_eq!(start.encode_v5_header(1), Err(error::body));
        let mut legacy = session::open_persistence(opening).unwrap();
        assert_eq!(
            legacy.accept(&start.encode_v4()),
            Some(session_action::reply {
                id: 7,
                status: status::unsupported
            })
        );
        let mut current = session::open_baseline(opening).unwrap();
        let frame = start.encode_v5_header(0).unwrap();
        assert_eq!(
            current.accept(&frame),
            Some(session_action::assistant_stream { id: 7 })
        );
        assert_eq!(
            current.accept(&frame),
            Some(session_action::reply {
                id: 7,
                status: status::stale_request
            })
        );
    }

    #[test]
    fn accepts_contiguous_text_and_an_explicit_terminal() {
        let mut state = receiver::new(7);
        assert_eq!(
            state.accept(&record(1, 0, 0, b""), false),
            action::progress("")
        );
        assert_eq!(
            state.accept(&record(2, 0, 0, "é\n".as_bytes()), false),
            action::progress("é\n")
        );
        assert_eq!(state.accept(&record(3, 3, 1, b""), false), action::finish);
        let ack = state.acknowledgement(outcome::finished);
        assert_eq!(&ack[..8], b"ANMSA001");
        assert_eq!(&ack[8..16], &7u64.to_le_bytes());
        assert_eq!(&ack[16..], &[3, 0, 3, 0, 3, 0, 0, 0]);
    }

    #[test]
    fn rejection_never_advances_the_content_offset() {
        let good = record(1, 0, 0, b"x");
        for position in [0, 8, 16, 18, 20, 23, 25, record_bytes - 1] {
            let mut bad = good;
            bad[position] ^= 1;
            let mut state = receiver::new(7);
            assert_eq!(state.accept(&bad, false), action::abort);
            assert_eq!(state.used, 0);
        }
        for bad in [
            record(2, 1, 0, &[0xf0, 0x9f]),
            record(2, 1, 0, b"\r"),
            record(2, 1, 1, b"x"),
            record(2, 1, 2, b""),
            record(2, 1, 3, b""),
            record(2, 0, 1, b""),
            good,
        ] {
            let mut state = receiver::new(7);
            assert_eq!(state.accept(&good, false), action::progress("x"));
            assert_eq!(state.accept(&bad, false), action::abort);
            assert_eq!(state.used, 1);
        }
        let mut state = receiver::new(7);
        assert_eq!(state.accept(&good, false), action::progress("x"));
        assert_eq!(state.accept(&record(2, 1, 1, b""), true), action::abort);
        assert_eq!(state.used, 1);
    }

    #[test]
    fn both_bytes_and_heartbeats_are_bounded() {
        for finish in [true, false] {
            let mut state = receiver::new(7);
            for n in 0..16 {
                assert!(matches!(
                    state.accept(&record(n + 1, n * 128, 0, &[b'x'; 128]), false),
                    action::progress(_)
                ));
            }
            for n in 17..record_limit - 1 {
                assert_eq!(
                    state.accept(&record(n, 2048, 0, b""), false),
                    action::progress("")
                );
            }
            if finish {
                assert_eq!(
                    state.accept(&record(record_limit - 1, 2048, 0, b""), false),
                    action::progress("")
                );
                assert_eq!(
                    state.accept(&record(record_limit, 2048, 1, b""), false),
                    action::finish
                );
            } else {
                assert_eq!(
                    state.accept(&record(record_limit - 1, 2048, 0, b"x"), false),
                    action::abort
                );
            }
        }
        let mut state = receiver::new(7);
        for n in 1..record_limit {
            assert_eq!(
                state.accept(&record(n, 0, 0, b""), false),
                action::progress("")
            );
        }
        assert_eq!(
            state.accept(&record(record_limit, 0, 0, b""), false),
            action::abort
        );
    }
}
