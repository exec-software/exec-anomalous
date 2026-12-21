//! Continue one selected conversation on a virgin page. The controller
//! checks absence separately. No source page edits or grants are needed.

use super::*;
use crate::renderer_bridge::history_pages;

const max_context: usize = 15; // Leave one message for the next question.
const max_context_bytes: usize = 3072;
const chat: &str = "anomalous-chat-1";

fn positive(bytes: &[u8]) -> Option<u64> {
    if bytes.is_empty() || bytes[0] == b'0' || bytes.len() > 16 {
        return None;
    }
    let mut number = 0;
    for &byte in bytes {
        if !byte.is_ascii_digit() {
            return None;
        }
        number = 10 * number + u64::from(byte - b'0');
    }
    (number <= maximum_revision).then_some(number)
}

fn number(out: &mut writer<'_>, value: usize) -> result<()> {
    let mut digits = [0; 16];
    let start = change::decimal(value as u64, &mut digits);
    out.append(&digits[start..])
}

impl reader<'_> {
    /// Return the zero-based parent page only for a complete, forward-only
    /// link whose destination matches the current page.
    pub fn continued_from(&self, current: usize) -> Option<usize> {
        let tree = &self.tree;
        let link = tree.get(self.selected, b"anomalousContinuation");
        let page = |key| {
            let id = tree.get(link, key);
            let value = positive(tree.value(id))?;
            (tree.node(id).shape == kind::integer && value <= history_pages as u64)
                .then(|| value as usize - 1)
        };
        let from = page(b"page")?;
        let to = page(b"destination")?;
        let thread = self.text(tree.get(link, b"threadId"))?;
        (from < to
            && to == current
            && self.selected_id() == Some(chat)
            && tree.children(link).count() == 4
            && tree.revision(link).ok()? > 0
            && (1..=256).contains(&thread.len())
            && !thread.bytes().any(|b| b < 32))
        .then_some(from)
    }

    // Carry a contiguous recent suffix. An unexpected record is a boundary,
    // never a reason to skip over it and splice two conversations together.
    fn context_start(&self, source: usize) -> result<index> {
        let tree = &self.tree;
        let messages = tree.get(self.selected, b"messages");
        let id = |message| tree.value(tree.get(message, b"id"));
        let mut upper = tree.revision(self.root)?;
        if upper == 0 {
            return Err(invalid);
        }
        let prefix = if self.continued_from(source).is_some() {
            tree.children(messages)
                .take(max_context)
                .enumerate()
                .take_while(|&(i, item)| {
                    id(item)
                        .strip_prefix(b"anomalous-context-")
                        .and_then(positive)
                        == Some(i as u64 + 1)
                })
                .count()
        } else {
            0
        };
        // Nodes are singly linked. Keep only the last 15 indices, then
        // check their IDs in reverse against this page's revision.
        let mut recent = [absent; max_context];
        let mut count = 0;
        for message in tree.children(messages) {
            recent[count % max_context] = message;
            count += 1;
        }
        let mut first = absent;
        let mut remaining = max_context_bytes;
        for position in (0..count).rev().take(max_context) {
            let message = recent[position % max_context];
            if position >= prefix {
                let Some(n) = id(message)
                    .strip_prefix(b"anomalous-local-")
                    .and_then(positive)
                else {
                    break;
                };
                if n > upper {
                    break;
                }
                upper = n - 1;
            }
            let Some(text) = self.text(tree.get(message, b"content")) else {
                break;
            };
            if tree.children(message).count() != 3
                || !matches!(
                    self.text(tree.get(message, b"role")),
                    Some("user" | "assistant")
                )
                || text.len() > remaining
                || text.trim().is_empty()
                || text
                    .chars()
                    .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
            {
                break;
            }
            first = message;
            remaining -= text.len();
        }
        (first != absent).then_some(first).ok_or(invalid)
    }

    /// Encode the proposal or predict the exact canonical NILData publication
    /// from the original selection. Only Matrix adds the two revision values.
    fn continuation(
        &self,
        source: usize,
        target: usize,
        output: &mut [u8],
        published: bool,
    ) -> result<usize> {
        let tree = &self.tree;
        if target >= history_pages
            || source >= target
            || !self.can_post()
            || tree.get(self.selected, b"workspaceBinding") != absent
            || tree.get(self.selected, b"directory") != absent
        {
            return Err(invalid);
        }
        let mut item = self.context_start(source)?;
        Self::encode_patch(output, |out| {
            if published {
                out.append(br#"{"ok":true,"result":"#)?;
            }
            out.append(br#"{"activeThreadId":"anomalous-chat-1","drafts":{"#)?;
            if let Some(draft) = self.draft() {
                out.append(br#""anomalous-chat-1":{"attachments":[],"text":"#)?;
                out.quote(draft.as_bytes())?;
                out.append(b"}")?;
            }
            out.append(br#"},"pinned":[],"revision":"#)?;
            out.append(if published { b"1" } else { b"0" })?;
            out.append(br#","threads":[{"anomalousContinuation":{"destination":"#)?;
            number(out, target + 1)?;
            out.append(br#","page":"#)?;
            number(out, source + 1)?;
            out.append(br#","revision":"#)?;
            out.append(self.revision().as_bytes())?;
            out.append(br#","threadId":"#)?;
            out.quote(self.selected_id().ok_or(invalid)?.as_bytes())?;
            out.append(br#"},"createdAt":1,"id":"anomalous-chat-1","messages":["#)?;
            let mut ordinal = 1;
            while item != absent {
                if ordinal > 1 {
                    out.append(b",")?;
                }
                out.append(br#"{"content":"#)?;
                out.quote(tree.value(tree.get(item, b"content")))?;
                out.append(br#","id":"anomalous-context-"#)?;
                number(out, ordinal)?;
                out.append(br#"","role":"#)?;
                out.quote(tree.value(tree.get(item, b"role")))?;
                out.append(b"}")?;
                item = tree.node(item).next;
                ordinal += 1;
            }
            if published {
                out.append(br#"],"revision":1,"title":"#)?;
            } else {
                out.append(br#"],"title":"#)?;
            }
            out.quote(self.selected_title().ok_or(invalid)?.as_bytes())?;
            out.append(br#"}],"version":1}"#)?;
            if published {
                out.append(b"}")?;
            }
            Ok(())
        })
    }

    pub fn continuation_patch(
        &self,
        source: usize,
        target: usize,
        output: &mut [u8],
    ) -> result<usize> {
        self.continuation(source, target, output, false)
    }

    pub fn verify_continuation(
        &self,
        source: usize,
        target: usize,
        reply: &[u8],
        scratch: &mut storage,
    ) -> bool {
        let verified = self
            .continuation(source, target, &mut scratch.bytes, true)
            .is_ok_and(|size| &scratch.bytes[..size] == reply);
        scratch.reader().clear();
        verified
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use crate::conversation_update::reconcile;
    use std::{format, string::String, vec::Vec};

    fn envelope(payload: &str) -> String {
        [r#"{"ok":true,"result":"#, payload, "}"].concat()
    }

    fn seed(messages: &str) -> String {
        envelope(&r#"{"version":1,"revision":45,"activeThreadId":"other","drafts":{"other":{"text":"secret"},"picked":{"text":"my draft","attachments":[]}},"pinned":[{"threadId":"picked"}],"threads":[{"id":"other","revision":3,"createdAt":2,"title":"private","messages":[],"workspaceBinding":{"grant":42}},{"id":"picked","revision":9,"createdAt":1,"title":"Trip \"one\"","messages":[MESSAGES],"opaque":"omit me"}]}"#.replace("MESSAGES", messages))
    }

    fn message(n: usize, text: &str) -> String {
        format!(r#"{{"id":"anomalous-local-{n}","role":"user","content":"{text}"}}"#)
    }

    fn open<'a>(snapshot: &str, source: &'a mut storage) -> reader<'a> {
        let mut view = source.reader();
        view.load(snapshot.as_bytes()).unwrap();
        assert!(view.select(1));
        view
    }

    fn continue_chat(view: &reader<'_>, source: usize, target: usize) -> String {
        let mut out = [0xa5; 4096];
        let size = view.continuation_patch(source, target, &mut out).unwrap();
        let mut published = [0; 4096];
        let size = reconcile(None, &out[..size], &mut published).unwrap();
        let reply = envelope(str::from_utf8(&published[..size]).unwrap());
        let mut scratch = storage::empty;
        assert!(view.verify_continuation(source, target, reply.as_bytes(), &mut scratch));
        assert!(scratch.bytes.iter().all(|&v| v == 0));
        reply
    }

    #[test]
    fn carry_only_the_selection_and_verify_its_exact_fresh_publication() {
        let messages = [
            message(4, "old question"),
            message(5, "answer\\nwith café").replace("user", "assistant"),
        ];
        let mut source = storage::empty;
        let view = open(&seed(&messages.join(",")), &mut source);
        let reply = continue_chat(&view, 2, 24);
        let mut scratch = storage::empty;
        for (key, altered) in [
            (r#""page":3"#, r#""page":1"#),
            (r#""destination":25"#, r#""destination":24"#),
            (r#""revision":45"#, r#""revision":46"#),
            (r#""revision":1"#, r#""revision":2"#),
            ("picked", "other"),
            ("my draft", "changed"),
            ("old question", "new question"),
            ("Trip", "Travel"),
            ("anomalous-context-2", "anomalous-local-2"),
            ("assistant", "system"),
            (r#""createdAt":1"#, r#""workspaceBinding":{},"createdAt":1"#),
        ] {
            let altered = reply.replacen(key, altered, 1);
            assert_ne!(reply, altered);
            assert!(!view.verify_continuation(2, 24, altered.as_bytes(), &mut scratch));
            assert!(scratch.bytes.iter().all(|&v| v == 0));
        }
        assert!(!reply.contains("secret") && !reply.contains("other") && !reply.contains("opaque"));
        assert_eq!(view.selected_id(), Some("picked"));
        assert_eq!(view.draft(), Some("my draft"));
        assert_eq!(view.revision(), "45");
        let mut next = scratch.reader();
        next.load(reply.as_bytes()).unwrap();
        assert_eq!(next.continued_from(24), Some(2));
        assert_eq!(next.continued_from(23), None);
        assert_eq!(next.selected_title(), Some("Trip \"one\""));
        assert_eq!(next.draft(), view.draft());
        assert!(next.messages().eq(view.messages()));
        assert!(next.can_post());
        assert!(next.message_patch("follow up", &mut [0; 4096]).is_ok());
    }

    #[test]
    fn local_and_carried_ids_cannot_bridge_bad_records_or_stale_origins() {
        let mut storage = storage::empty;
        let mut view = open(
            &seed(&[message(2, "one"), message(4, "two")].join(",")),
            &mut storage,
        );
        let reply = continue_chat(&view, 0, 1);
        view.load(reply.as_bytes()).unwrap();
        assert!(view.continuation_patch(2, 3, &mut [0; 4096]).is_err());
        for (from, to) in [
            ("anomalous-context-1", "anomalous-context-2"),
            ("anomalous-context-2", "anomalous-context-02"),
            (r#""page":1"#, r#""page":0"#),
            (r#""page":1"#, r#""page":2"#),
            (r#""page":1"#, r#""page":"1""#),
            (r#""revision":45"#, r#""revision":0"#),
            ("picked", ""),
            (r#""threadId":"#, r#""extra":1,"threadId":"#),
            ("anomalous-chat-1", "other-id"),
        ] {
            view.load(reply.replace(from, to).as_bytes()).unwrap();
            assert!(view.continuation_patch(1, 2, &mut [0; 4096]).is_err());
        }
        view.load(reply.as_bytes()).unwrap();
        let mut patch = [0; 4096];
        let n = view.message_patch("new", &mut patch).unwrap();
        let mut result = [0; 4096];
        let current = reply
            .strip_prefix(r#"{"ok":true,"result":"#)
            .unwrap()
            .strip_suffix('}')
            .unwrap();
        let n = reconcile(Some(current.as_bytes()), &patch[..n], &mut result).unwrap();
        view.load(envelope(str::from_utf8(&result[..n]).unwrap()).as_bytes())
            .unwrap();
        let next = continue_chat(&view, 1, 3);
        assert!(next.contains("anomalous-context-3"));
        assert!(next.contains("one") && next.contains("two") && next.contains("new"));
        let wrong_page = continue_chat(&view, 2, 3);
        assert!(!wrong_page.contains("anomalous-context-2"));
        assert!(wrong_page.contains("new"));
    }

    #[test]
    fn retain_the_newest_fifteen_and_count_utf8_bytes_before_escaping() {
        let rows = (1..=40)
            .map(|n| message(n, &format!("row {n}")))
            .collect::<Vec<_>>();
        let mut storage = storage::empty;
        let view = open(&seed(&rows.join(",")), &mut storage);
        let reply = continue_chat(&view, 3, 4);
        assert!(!reply.contains("row 25"));
        assert!(reply.contains("row 26") && reply.contains("anomalous-context-15"));
        assert!(reply.contains("row 40") && !reply.contains("anomalous-context-16"));
        let mut view = storage.reader();
        for (count, accepted) in [(1536, true), (1537, false)] {
            view.load(
                seed(&[message(1, "excess"), message(2, &"é".repeat(count))].join(",")).as_bytes(),
            )
            .unwrap();
            view.select(1);
            let mut out = [0; 4096];
            let result = view.continuation_patch(0, 1, &mut out);
            assert_eq!(result.is_ok(), accepted);
            if let Ok(n) = result {
                assert!(!str::from_utf8(&out[..n]).unwrap().contains("excess"));
            }
        }
    }

    #[test]
    fn reject_unsafe_drafts_bound_chats_and_ineligible_tails_without_mutation() {
        let mut storage = storage::empty;
        let first = message(3, "older");
        let tail = message(5, "last");
        let valid = seed(&tail);
        let view = open(&valid, &mut storage);
        for (source, target) in [(0, 0), (1, 0), (0, history_pages), (usize::MAX, usize::MAX)] {
            assert!(
                view.continuation_patch(source, target, &mut [0; 4096])
                    .is_err()
            );
        }
        let mut short = [0xa5; 192];
        assert_eq!(view.continuation_patch(0, 1, &mut short), Err(limit));
        assert!(short.iter().all(|&b| b == 0 || b == 0xa5));
        for snapshot in [
            seed(""),
            valid.replace(r#""attachments":[]"#, r#""attachments":[{}]"#),
            valid.replace(r#""attachments":[]"#, r#""opaque":false"#),
            valid.replace("opaque", "workspaceBinding"),
            valid.replace("opaque", "directory"),
            valid.replace(r#""revision":45"#, r#""revision":0"#),
        ] {
            let view = open(&snapshot, &mut storage);
            assert!(view.continuation_patch(0, 1, &mut [0; 4096]).is_err());
        }
        for bad in [
            tail.replace("user", "system"),
            tail.replace("user", "tool"),
            tail.replace("last", " "),
            tail.replace("last", r#"bad\u0000"#),
            tail.replace(r#""last""#, "[]"),
            tail.replace(r#""last""#, r#""last","opaque":2"#),
            tail.replace("local-5", "local-05"),
            tail.replace("local-5", "local-46"),
            tail.replace("local-5", "context-2"),
            tail.replace("local-5", "local-18446744073709551615"),
        ] {
            let before = seed(&[&first[..], &bad].join(","));
            let view = open(&before, &mut storage);
            assert!(view.continuation_patch(0, 1, &mut [0; 4096]).is_err());
            let middle = seed(&[&first[..], &bad, &message(7, "safe")].join(","));
            let view = open(&middle, &mut storage);
            let reply = continue_chat(&view, 0, 1);
            assert!(!reply.contains("older") && reply.contains("safe"));
        }
        for n in [5, 6] {
            let view = open(
                &seed(&[message(n, "excluded"), tail.clone()].join(",")),
                &mut storage,
            );
            assert!(!continue_chat(&view, 0, 1).contains("excluded"));
        }
    }
}
