//! Bounded projection of a completed conversation reply. Local navigation is
//! read-only. An explicit edit produces a separate proposal for Matrix
//! without changing the loaded snapshot or exposing thread bindings.

use super::{
    absent, document, document_bytes, index, invalid, kind, limit, maximum_nodes, maximum_revision,
    node, result, writer,
};
use core::str;

mod change;
mod continuation;
mod message;

pub const maximum_title_bytes: usize = 64;

pub struct storage {
    bytes: [u8; document_bytes],
    nodes: [node; maximum_nodes + 1],
}

impl storage {
    pub const empty: Self = Self {
        bytes: [0; document_bytes],
        nodes: [node::new(kind::null); maximum_nodes + 1],
    };

    pub fn reader(&mut self) -> reader<'_> {
        reader {
            tree: document {
                bytes: &mut self.bytes,
                used: 0,
                nodes: &mut self.nodes,
                count: 1,
            },
            threads: absent,
            drafts: absent,
            selected: absent,
            root: absent,
        }
    }
}

pub struct reader<'a> {
    tree: document<'a>,
    threads: index,
    drafts: index,
    selected: index,
    root: index,
}

impl reader<'_> {
    /// Do not retain an old selection or a partially decoded body on error.
    pub fn load(&mut self, reply: &[u8]) -> result<()> {
        self.clear();
        let result = self.decode(reply);
        if result.is_err() {
            self.clear();
        }
        result
    }

    fn decode(&mut self, reply: &[u8]) -> result<()> {
        // The envelope is emitted by the admitted NIL reader. Strip it before
        // parsing so it cannot consume the snapshot's node or depth budget.
        let payload = reply
            .strip_prefix(br#"{"ok":true,"result":"#)
            .and_then(|tail| tail.strip_suffix(b"}"))
            .ok_or(invalid)?;
        let root = self.tree.parse(payload)?;
        let version = self.tree.get(root, b"version");
        let drafts = self.tree.get(root, b"drafts");
        let threads = self.tree.get(root, b"threads");
        if self.tree.node(version).shape != kind::integer
            || self.tree.value(version) != b"1"
            || self.tree.node(drafts).shape != kind::object
            || self.tree.node(self.tree.get(root, b"pinned")).shape != kind::array
        {
            return Err(invalid);
        }
        self.tree.validate_threads(threads)?;
        self.tree.revision(root)?;
        self.threads = threads;
        self.drafts = drafts;
        self.root = root;
        self.selected = self
            .tree
            .find_thread(threads, self.tree.get(root, b"activeThreadId"));
        Ok(())
    }

    pub fn clear(&mut self) {
        self.tree.bytes.fill(0);
        core::hint::black_box(&mut *self.tree.bytes);
        self.tree.nodes.fill(node::new(kind::null));
        self.tree.used = 0;
        self.tree.count = 1;
        self.threads = absent;
        self.drafts = absent;
        self.selected = absent;
        self.root = absent;
    }

    fn text(&self, id: index) -> Option<&str> {
        if self.tree.node(id).shape != kind::text {
            return None;
        }
        str::from_utf8(self.tree.value(id)).ok()
    }

    pub fn revision(&self) -> &str {
        let revision = self.tree.get(self.root, b"revision");
        if revision == absent {
            "0"
        } else {
            str::from_utf8(self.tree.value(revision)).unwrap_or("0")
        }
    }

    pub fn titles(&self) -> impl Iterator<Item = &str> {
        self.tree.children(self.threads).map(|id| {
            self.text(self.tree.get(id, b"title"))
                .filter(|title| !title.is_empty())
                .unwrap_or("Untitled")
        })
    }

    pub fn selection(&self) -> Option<usize> {
        self.tree
            .children(self.threads)
            .position(|id| id == self.selected)
    }

    /// Returns true only for a change to an existing row.
    pub fn select(&mut self, row: usize) -> bool {
        let Some(id) = self.tree.children(self.threads).nth(row) else {
            return false;
        };
        let changed = self.selected != id;
        self.selected = id;
        changed
    }

    pub fn selected_id(&self) -> Option<&str> {
        self.text(self.tree.get(self.selected, b"id"))
    }

    pub fn selected_title(&self) -> Option<&str> {
        self.text(self.tree.get(self.selected, b"title"))
    }

    pub fn draft(&self) -> Option<&str> {
        let id = self.selected_id()?;
        let draft = self.tree.get(self.drafts, id.as_bytes());
        self.text(self.tree.get(draft, b"text"))
            .filter(|s| !s.is_empty())
    }

    /// Missing drafts start empty. An opaque or lossy snapshot stays readable
    /// but cannot be used as the basis of an edit.
    pub fn editable_draft(&self) -> result<&str> {
        self.check_snapshot()?;
        if self.selected == absent {
            return Err(invalid);
        }
        let tree = &self.tree;
        let key = tree.value(tree.get(self.selected, b"id"));
        let draft = tree.get(self.drafts, key);
        if draft == absent {
            return Ok("");
        }
        let attachments = tree.get(draft, b"attachments");
        if attachments != absent && tree.node(attachments).shape != kind::array {
            return Err(invalid);
        }
        self.text(tree.get(draft, b"text")).ok_or(invalid)
    }

    fn check_snapshot(&self) -> result<()> {
        let tree = &self.tree;
        let active = tree.get(self.root, b"activeThreadId");
        let pins = tree.get(self.root, b"pinned");
        // Even a drafts-only patch makes Matrix reconcile existing threads,
        // remove orphaned pins/drafts and normalize the persistent selection.
        if self.root == absent
            || active == absent
            || (tree.node(active).shape != kind::null
                && tree.find_thread(self.threads, active) == absent)
            || tree
                .children(pins)
                .any(|pin| tree.find_thread(self.threads, tree.get(pin, b"threadId")) == absent)
            || tree
                .children(self.threads)
                .any(|thread| tree.get(thread, b"revision") == absent)
            || tree.children(self.drafts).any(|draft| {
                let key = tree.bytes(tree.node(draft).name);
                !tree
                    .children(self.threads)
                    .any(|thread| tree.value(tree.get(thread, b"id")) == key)
            })
        {
            return Err(invalid);
        }
        Ok(())
    }

    /// Build a drafts-only proposal against an exclusively owned snapshot.
    /// Matrix replaces the whole map, so replay every other entry and every
    /// non-text field verbatim in meaning. No persistent selection is requested.
    /// Only the returned prefix is publishable, and only on success.
    pub fn draft_patch(&self, text: &str, output: &mut [u8]) -> result<usize> {
        Self::encode_patch(output, |out| self.write_draft(text, out))
    }

    fn encode_patch(
        output: &mut [u8],
        write: impl FnOnce(&mut writer<'_>) -> result<()>,
    ) -> result<usize> {
        let end = output
            .len()
            .min(crate::renderer_bridge::maximum_baseline_body_bytes);
        let mut out = writer {
            output: &mut output[..end],
            used: 0,
            nodes: 0,
        };
        let result = write(&mut out).and_then(|()| {
            crate::validate_renderer_text(&out.output[..out.used]).map_err(|_| invalid)?;
            Ok(out.used)
        });
        if result.is_err() {
            out.output[..out.used].fill(0);
        }
        result
    }

    fn write_draft(&self, text: &str, out: &mut writer<'_>) -> result<()> {
        if self.editable_draft()? == text {
            return out.append(b"{}");
        }
        if self.tree.revision(self.root)? == maximum_revision {
            return Err(limit);
        }
        let key = self.tree.value(self.tree.get(self.selected, b"id"));
        let draft = self.tree.get(self.drafts, key);
        out.append(br#"{"drafts":{"#)?;
        out.quote(key)?;
        out.append(br#":{"text":"#)?;
        out.quote(text.as_bytes())?;
        if draft == absent {
            out.append(br#","attachments":[]"#)?;
        } else {
            self.other_fields(out, draft, b"text")?;
        }
        out.append(b"}")?;
        self.other_fields(out, self.drafts, key)?;
        out.append(b"}}")
    }

    fn other_fields(&self, out: &mut writer<'_>, parent: index, skip: &[u8]) -> result<()> {
        for child in self.tree.children(parent) {
            let name = self.tree.bytes(self.tree.node(child).name);
            if name != skip {
                out.append(b",")?;
                out.quote(name)?;
                out.append(b":")?;
                out.encode(&self.tree, child)?;
            }
        }
        Ok(())
    }

    /// Only known labels can speak as the user or assistant. Unknown
    /// structures and rich content are never rendered as their raw JSON.
    pub fn messages(&self) -> impl Iterator<Item = (&'static str, &str)> {
        let messages = self.tree.get(self.selected, b"messages");
        self.tree.children(messages).map(|id| {
            let role = match self.text(self.tree.get(id, b"role")) {
                Some("user") => "You",
                Some("assistant") => "Assistant",
                Some("system") => "System",
                Some("tool") => "Tool",
                _ => "Message",
            };
            let content = self
                .text(self.tree.get(id, b"content"))
                .unwrap_or("[Non-text message]");
            (role, content)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const reply: &[u8] = br#"{"ok":true,"result":{"version":1,"revision":5,"threads":[{"id":"a","createdAt":1,"title":"First","messages":[{"role":"user","content":"a\nb"},{"role":"assistant","content":"\uD83D\uDD0E"}]},{"id":"b","createdAt":2,"title":"S\u0065cond","messages":[{"role":"other","content":{"secret":"value"}}]}],"activeThreadId":"b","drafts":{"b":{"text":"a\"b"}},"pinned":[]}}"#;

    const editable: &str = r#"{"ok":true,"result":{"version":1,"revision":8,
        "activeThreadId":"a","pinned":[{"threadId":"a"}],
        "threads":[{"id":"a","createdAt":1,"messages":[],"revision":2,"title":"First"},
                   {"id":"b\"","createdAt":2,"messages":[],"revision":3,"title":"Second"}],
        "drafts":{"a":{"text":"other"},"b\"":{"text":"old","attachments":[{"id":9}],"x":[false,null,1.5]}}}}"#;

    #[test]
    fn selected_text_is_the_only_change_to_the_draft_map() {
        let mut storage = storage::empty;
        let mut view = storage.reader();
        view.load(editable.as_bytes()).unwrap();
        assert!(view.select(1));
        assert_eq!(view.selected_id(), Some("b\""));
        assert_eq!(view.editable_draft(), Ok("old"));
        let mut out = [0xa5; 512];
        let n = view.draft_patch("a\n\"\\🔎", &mut out).unwrap();
        let expected = r#"{"drafts":{"b\"":{"text":"a\u000a\"\\🔎","attachments":[{"id":9}],"x":[false,null,1.5]},"a":{"text":"other"}}}"#;
        assert_eq!(&out[..n], expected.as_bytes());
        assert_eq!(out[n], 0xa5);
        assert_eq!(view.draft_patch("old", &mut out), Ok(2));
        assert_eq!(&out[..2], b"{}");
        let n = view.draft_patch("", &mut out).unwrap();
        assert_eq!(&out[..n], br#"{"drafts":{"b\"":{"text":"","attachments":[{"id":9}],"x":[false,null,1.5]},"a":{"text":"other"}}}"#);
        assert_eq!(view.selection(), Some(1));
        assert_eq!(view.editable_draft(), Ok("old"));
        assert_eq!(view.revision(), "8");
    }

    #[test]
    fn empty_or_new_drafts_and_failed_encoding_do_not_mutate_the_view() {
        let mut storage = storage::empty;
        let mut view = storage.reader();
        let mut out = [0; 256];
        assert_eq!(view.selected_id(), None);
        assert_eq!(view.draft_patch("x", &mut out), Err(invalid));
        let missing = editable.replace(r#""a":{"text":"other"},"#, "");
        view.load(missing.as_bytes()).unwrap();
        assert_eq!(view.editable_draft(), Ok(""));
        let n = view.draft_patch("first", &mut out).unwrap();
        assert_eq!(&out[..n], br#"{"drafts":{"a":{"text":"first","attachments":[]},"b\"":{"attachments":[{"id":9}],"text":"old","x":[false,null,1.5]}}}"#);
        assert_eq!(view.draft_patch("first", &mut out[..n]), Ok(n));
        out.fill(0);
        assert_eq!(view.draft_patch("first", &mut out[..n - 1]), Err(limit));
        assert!(out.iter().all(|&b| b == 0));
        assert_eq!(view.draft_patch("\u{85}", &mut out), Err(invalid));
        assert!(out.iter().all(|&b| b == 0));
        assert_eq!(view.draft_patch("", &mut out), Ok(2));
        assert_eq!(&out[..2], b"{}");
        let cleared = editable.replace(r#""other""#, r#""""#);
        view.load(cleared.as_bytes()).unwrap();
        assert_eq!(view.editable_draft(), Ok(""));
        assert_eq!(view.draft(), None);
        assert_eq!(view.draft_patch("", &mut out), Ok(2));
        assert_eq!(&out[..2], b"{}");
    }

    #[test]
    fn reject_lossy_updates_but_keep_the_snapshot_readable() {
        let mut storage = storage::empty;
        let mut view = storage.reader();
        let mut out = [0; 256];
        for (old, replacement) in [
            (r#"{"text":"other"}"#, r#""opaque""#),
            (r#""other""#, "42"),
            (r#""other""#, r#""other","attachments":false"#),
            (r#""drafts":{"#, r#""drafts":{"gone":{},"#),
            (r#""threadId":"a""#, r#""threadId":"gone""#),
            (r#""activeThreadId":"a""#, r#""activeThreadId":"gone""#),
            (r#""revision":3,"#, ""),
        ] {
            let body = editable.replace(old, replacement);
            view.load(body.as_bytes()).unwrap();
            view.select(0);
            assert_eq!(view.selected_id(), Some("a"));
            assert_eq!(view.editable_draft(), Err(invalid));
            assert_eq!(view.draft_patch("x", &mut out), Err(invalid));
            assert_eq!(view.titles().count(), 2);
        }
        let exhausted = editable.replace(r#""revision":8"#, r#""revision":9007199254740990"#);
        view.load(exhausted.as_bytes()).unwrap();
        assert_eq!(view.draft_patch("x", &mut out), Err(limit));
    }

    #[test]
    fn local_navigation_never_changes_the_reply() {
        let mut storage = storage::empty;
        let mut view = storage.reader();
        view.load(reply).unwrap();
        assert!(view.titles().eq(["First", "Second"]));
        assert_eq!(view.selection(), Some(1));
        assert_eq!(view.draft(), Some("a\"b"));
        assert!(view.messages().eq([("Message", "[Non-text message]")]));
        assert!(!view.select(99));
        assert!(view.select(0));
        assert_eq!(view.draft(), None);
        assert!(view.messages().eq([("You", "a\nb"), ("Assistant", "🔎")]));
        assert_eq!(view.revision(), "5");
        view.load(reply).unwrap();
        assert_eq!(view.selection(), Some(1));
    }

    #[test]
    fn malformed_and_failed_replies_clear_previous_private_content() {
        let mut storage = storage::empty;
        let mut view = storage.reader();
        for bad in [
            b"{}".as_slice(),
            br#"{"ok":false,"result":{}}"#,
            br#"{"ok":true,"result":{"version":1,"version":2}}"#,
            br#"{"ok":true,"result":{"version":1,"threads":[{}],"drafts":{},"pinned":[]}}"#,
        ] {
            view.load(reply).unwrap();
            assert!(view.load(bad).is_err());
            assert_eq!(view.selection(), None);
            assert_eq!(view.titles().count(), 0);
            assert_eq!(view.messages().count(), 0);
            assert!(view.tree.bytes.iter().all(|b| *b == 0));
        }
    }
}
