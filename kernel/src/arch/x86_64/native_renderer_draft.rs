//! Reuse the scrubbed draft buffer for a pending UTF-8 assistant reply.
//! The bootstrap keyboard and bitmap font can
//! represent printable US ASCII. Leave all other saved text intact and refuse
//! to edit it instead of replacing characters with the display fallback.
use crate::input::key_event;

use anomalous_native_runtime::{
    conversation_update::view::maximum_title_bytes, renderer_bridge::maximum_assistant_bytes,
};

const capacity: usize = 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum mode {
    reader,
    ready,
    unavailable,
    editing,
    full,
    creating,
    saving,
    saved,
    posting,
    posted,
    waiting,
    stopping,
    cancelled,
    replying,
    answered,
    no_reply,
    retry,
    interrupted,
    exhausted,
    refused,
    page_failed,
    continuing,
    continuation_failed,
}

impl mode {
    pub(super) fn chat_idle(self) -> bool {
        matches!(
            self,
            Self::ready
                | Self::unavailable
                | Self::saved
                | Self::answered
                | Self::cancelled
                | Self::no_reply
                | Self::refused
                | Self::page_failed
                | Self::continuation_failed
        )
    }

    pub(super) fn typing(self) -> bool {
        matches!(
            self,
            Self::editing | Self::full | Self::retry | Self::interrupted
        )
    }
}

pub(super) enum action {
    ignore,
    changed,
    cancel,
    submit,
}

pub(super) struct editor {
    pub(super) mode: mode,
    bytes: [u8; maximum_assistant_bytes],
    used: usize,
    pub(super) cursor: usize,
    pub(super) selected: bool,
    pub(super) chat: bool,
    pub(super) inference: bool,
    pub(super) streaming: bool,
    pub(super) managing: bool,
    pub(super) renaming: bool,
    pub(super) draft_only: bool,
}

impl editor {
    pub(super) const fn new() -> Self {
        Self {
            mode: mode::reader,
            bytes: [0; maximum_assistant_bytes],
            used: 0,
            cursor: 0,
            selected: false,
            chat: false,
            inference: false,
            streaming: false,
            managing: false,
            renaming: false,
            draft_only: false,
        }
    }

    pub(super) fn reset(&mut self, next: mode) {
        self.bytes.fill(0);
        core::hint::black_box(&mut self.bytes);
        self.used = 0;
        self.cursor = 0;
        self.selected = false;
        self.renaming = false;
        self.draft_only = false;
        self.mode = next;
    }

    fn limit(&self) -> usize {
        if self.renaming {
            maximum_title_bytes
        } else {
            capacity
        }
    }

    pub(super) fn start(&mut self, value: Option<&str>, renaming: bool) {
        self.reset(mode::unavailable);
        self.renaming = renaming;
        if let Some(text) = value {
            // Long or Unicode titles can still be replaced explicitly. The
            // saved title stays in the header and blank input cannot submit.
            let text = if text.len() <= self.limit() && text.bytes().all(printable) {
                text
            } else if renaming {
                ""
            } else {
                return;
            };
            self.bytes[..text.len()].copy_from_slice(text.as_bytes());
            self.used = text.len();
            self.cursor = self.used;
            self.mode = mode::editing;
        }
    }

    // Reuse the scrubbed editor buffer after posting. Model text is never
    // exposed to the ASCII cursor or draft-editing operations.
    pub(super) fn stage_reply(&mut self, bytes: &[u8]) -> bool {
        if self.mode != mode::waiting
            || self.streaming
            || bytes.is_empty()
            || bytes.len() > self.bytes.len()
            || core::str::from_utf8(bytes).is_err()
        {
            return false;
        }
        self.bytes[..bytes.len()].copy_from_slice(bytes);
        self.used = bytes.len();
        self.mode = mode::replying;
        true
    }

    pub(super) fn append_preview(&mut self, chunk: &str) -> bool {
        if self.mode != mode::waiting
            || !self.streaming
            || chunk.is_empty()
            || chunk.len() > self.bytes.len() - self.used
        {
            return false;
        }
        let end = self.used + chunk.len();
        self.bytes[self.used..end].copy_from_slice(chunk.as_bytes());
        self.used = end;
        true
    }

    pub(super) fn preview(&self) -> Option<&str> {
        (self.mode == mode::waiting && self.streaming && self.used > 0).then(|| self.text())
    }

    pub(super) fn text(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.used]).expect("editor UTF-8")
    }

    fn erase(&mut self, start: usize, end: usize) {
        self.bytes.copy_within(end..self.used, start);
        let left = self.used - (end - start);
        self.bytes[left..self.used].fill(0);
        self.used = left;
        self.cursor = start;
        self.selected = false;
        self.mode = mode::editing;
    }

    pub(super) fn press(
        &mut self,
        extended: bool,
        code: u8,
        select_all: bool,
        mapped: Option<key_event>,
    ) -> action {
        if !self.mode.typing() {
            return action::ignore;
        }
        if extended {
            match code {
                0x47 => self.cursor = 0,
                0x4f => self.cursor = self.used,
                0x4b => {
                    self.cursor = if self.selected {
                        0
                    } else {
                        self.cursor.saturating_sub(1)
                    }
                }
                0x4d => {
                    self.cursor = if self.selected {
                        self.used
                    } else {
                        (self.cursor + 1).min(self.used)
                    }
                }
                0x53 if self.selected => self.erase(0, self.used),
                0x53 if self.cursor < self.used => self.erase(self.cursor, self.cursor + 1),
                _ => return action::ignore,
            }
            self.selected = false;
        } else if code == 0x01 {
            return action::cancel;
        } else if select_all {
            self.selected = self.used != 0;
            self.cursor = self.used;
        } else {
            match mapped {
                Some(key_event::enter) if self.mode == mode::editing => return action::submit,
                Some(key_event::backspace) if self.selected => self.erase(0, self.used),
                Some(key_event::backspace) if self.cursor > 0 => {
                    self.erase(self.cursor - 1, self.cursor)
                }
                Some(key_event::character(byte)) if printable(byte) => {
                    if self.selected {
                        self.erase(0, self.used);
                    }
                    if self.used == self.limit() {
                        // A dropped character must never turn into an apparently
                        // successful truncated save. Require deletion or cancel.
                        self.mode = mode::full;
                    } else {
                        self.bytes
                            .copy_within(self.cursor..self.used, self.cursor + 1);
                        self.bytes[self.cursor] = byte;
                        self.mode = mode::editing;
                        self.cursor += 1;
                        self.used += 1;
                    }
                }
                _ => return action::ignore,
            }
        }
        action::changed
    }
}

fn printable(byte: u8) -> bool {
    byte == b' ' || byte.is_ascii_graphic()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movement_replacement_and_erasure_keep_the_unused_tail_clean() {
        let mut edit = editor::new();
        edit.start(Some("ab"), false);
        edit.press(true, 0x4b, false, None);
        edit.press(false, 0, false, Some(key_event::character(b'x')));
        assert_eq!(edit.text(), "axb");
        edit.press(true, 0x47, false, None);
        edit.press(true, 0x53, false, None);
        assert_eq!(edit.text(), "xb");
        edit.press(true, 0x4f, false, None);
        edit.press(false, 0, false, Some(key_event::backspace));
        assert_eq!(edit.text(), "x");
        edit.press(false, 0, true, None);
        edit.press(false, 0, false, Some(key_event::character(b'!')));
        assert_eq!(edit.text(), "!");
        assert!(edit.bytes[1..].iter().all(|&b| b == 0));
        edit.reset(mode::ready);
        assert!(edit.bytes.iter().all(|&b| b == 0));
        assert!(matches!(
            edit.press(false, 0, false, Some(key_event::enter)),
            action::ignore
        ));
    }

    #[test]
    fn title_replacement_never_truncates_or_publishes_an_overflow() {
        let mut edit = editor::new();
        edit.start(Some("Long message…"), true);
        assert!(edit.mode == mode::editing && edit.text().is_empty());
        let full = [b'a'; maximum_title_bytes + 1];
        edit.start(core::str::from_utf8(&full).ok(), true);
        assert!(edit.mode == mode::editing && edit.text().is_empty());
        edit.start(
            core::str::from_utf8(&full[..maximum_title_bytes]).ok(),
            true,
        );
        edit.press(false, 0, false, Some(key_event::character(b'b')));
        assert!(edit.mode == mode::full);
        assert!(matches!(
            edit.press(false, 0, false, Some(key_event::enter)),
            action::ignore
        ));
        edit.press(false, 0, false, Some(key_event::backspace));
        assert!(edit.mode == mode::editing && edit.renaming);
        edit.reset(mode::ready);
        assert!(!edit.renaming && edit.bytes.iter().all(|&b| b == 0));
    }

    #[test]
    fn preview_is_separate_from_both_keyboard_and_complete_reply_paths() {
        let mut edit = editor::new();
        edit.reset(mode::waiting);
        assert!(!edit.append_preview("x"));
        edit.streaming = true;
        for _ in 0..(maximum_assistant_bytes / 2) {
            assert!(edit.append_preview("é"));
        }
        assert!(!edit.append_preview("x"));
        assert!(!edit.stage_reply(b"replacement"));
        assert_eq!(edit.preview().unwrap().len(), maximum_assistant_bytes);
        assert!(matches!(
            edit.press(false, 0, false, Some(key_event::backspace)),
            action::ignore
        ));
        edit.reset(mode::stopping);
        assert!(edit.preview().is_none());
        assert!(edit.bytes.iter().all(|&b| b == 0));
    }

    #[test]
    fn unrepresentable_drafts_and_dropped_input_cannot_be_submitted() {
        let mut edit = editor::new();
        for text in [None, Some("one\ntwo"), Some("café"), Some("a\tb")] {
            edit.start(text, false);
            assert!(edit.mode == mode::unavailable);
        }
        let full = [b'a'; capacity + 1];
        edit.start(core::str::from_utf8(&full).ok(), false);
        assert!(edit.mode == mode::unavailable);
        edit.start(core::str::from_utf8(&full[..capacity]).ok(), false);
        edit.press(false, 0, false, Some(key_event::character(b'b')));
        assert!(edit.mode == mode::full);
        assert!(matches!(
            edit.press(false, 0, false, Some(key_event::enter)),
            action::ignore
        ));
        edit.press(false, 0, false, Some(key_event::backspace));
        assert!(matches!(
            edit.press(false, 0, false, Some(key_event::enter)),
            action::submit
        ));
    }
}
