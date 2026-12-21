//! Read-only, bounded projection of a completed conversation reply. The
//! presenter sees titles, message text and drafts. Selecting a row here never
//! builds a save proposal, exposes workspace bindings or mutates the JSON.

use super::{absent, document, document_bytes, index, invalid, kind, maximum_nodes, node, result};
use core::str;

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
            revision: absent,
        }
    }
}

pub struct reader<'a> {
    tree: document<'a>,
    threads: index,
    drafts: index,
    selected: index,
    revision: index,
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
        self.revision = self.tree.get(root, b"revision");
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
        self.revision = absent;
    }

    fn text(&self, id: index) -> Option<&str> {
        if self.tree.node(id).shape != kind::text {
            return None;
        }
        str::from_utf8(self.tree.value(id)).ok()
    }

    pub fn revision(&self) -> &str {
        if self.revision == absent {
            "0"
        } else {
            str::from_utf8(self.tree.value(self.revision)).unwrap_or("0")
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

    pub fn draft(&self) -> Option<&str> {
        let id = self.text(self.tree.get(self.selected, b"id"))?;
        let draft = self.tree.get(self.drafts, id.as_bytes());
        self.text(self.tree.get(draft, b"text"))
            .filter(|s| !s.is_empty())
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
