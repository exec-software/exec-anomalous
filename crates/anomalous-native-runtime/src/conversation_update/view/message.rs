//! One conditional append per durable user post or correlated assistant reply.
//! Model selection and execution stay outside the snapshot adapter.
use super::*;

const prefix: &[u8] = b"anomalous-local-";
const title_limit: usize = 42;

#[derive(Clone, Copy)]
enum author {
    user,
    assistant,
}

impl author {
    fn role(self) -> &'static str {
        match self {
            Self::user => "user",
            Self::assistant => "assistant",
        }
    }
}

impl reader<'_> {
    /// Consuming a draft is safe only when all of its fields are accounted for.
    /// Opaque drafts and files remain available to an attachment-aware client.
    pub fn can_post(&self) -> bool {
        let Some(id) = self.selected_id() else {
            return false;
        };
        let draft = self.tree.get(self.drafts, id.as_bytes());
        self.editable_draft().is_ok()
            && self.tree.children(draft).all(|field| {
                let node = self.tree.node(field);
                match self.tree.bytes(node.name) {
                    b"text" => true,
                    b"attachments" => node.shape == kind::array && node.first == absent,
                    _ => false,
                }
            })
    }

    // This profile owns a single serialized history. Scope identities to that
    // history, check imported IDs too, and never claim a globally unique UUID.
    fn post_id<'a>(&self, buf: &'a mut [u8; 32]) -> result<&'a [u8]> {
        let mut number = self.tree.revision(self.root)? + 1;
        if number > maximum_revision || self.tree.revision(self.selected)? >= maximum_revision {
            return Err(limit);
        }
        let mut start = buf.len();
        while number != 0 {
            start -= 1;
            buf[start] = b'0' + (number % 10) as u8;
            number /= 10;
        }
        let begin = start - prefix.len();
        buf[begin..start].copy_from_slice(prefix);
        let id = &buf[begin..];
        for thread in self.tree.children(self.threads) {
            if self
                .tree
                .children(self.tree.get(thread, b"messages"))
                .any(|m| self.tree.value(self.tree.get(m, b"id")) == id)
            {
                return Err(invalid);
            }
        }
        Ok(id)
    }

    fn post_title<'a>(&'a self, text: &'a str, short: &'a mut [u8; title_limit + 3]) -> &'a [u8] {
        let title = self.tree.value(self.tree.get(self.selected, b"title"));
        if title != b"New Conversation" || self.messages().next().is_some() {
            return title;
        }
        // Match titleAfterSend for the bootstrap editor's ASCII input.
        if text.len() <= title_limit {
            return text.as_bytes();
        }
        short[..title_limit].copy_from_slice(&text.as_bytes()[..title_limit]);
        short[title_limit..].copy_from_slice("…".as_bytes());
        short
    }

    /// Matrix treats threads and drafts as complete collections. Keep every
    /// sibling and its revision. Only Matrix can carry forward workspace grants.
    pub fn message_patch(&self, text: &str, output: &mut [u8]) -> result<usize> {
        Self::encode_patch(output, |out| self.write_message(author::user, text, out))
    }

    /// The caller must also require a live, single-use model request. A stored
    /// user message alone never grants permission to append a completion.
    pub fn assistant_patch(&self, text: &str, output: &mut [u8]) -> result<usize> {
        Self::encode_patch(output, |out| {
            self.write_message(author::assistant, text, out)
        })
    }

    fn append_text<'a>(&self, role: author, text: &'a str) -> result<&'a str> {
        if !self.can_post() {
            return Err(invalid);
        }
        if matches!(role, author::user) {
            return post_text(text);
        }
        let tree = &self.tree;
        let key = self.selected_id().ok_or(invalid)?.as_bytes();
        let tail = tree
            .children(tree.get(self.selected, b"messages"))
            .last()
            .ok_or(invalid)?;
        let id = tree.value(tree.get(tail, b"id"));
        let prompt = self.text(tree.get(tail, b"content")).ok_or(invalid)?;
        if tree.find_thread(self.threads, tree.get(self.root, b"activeThreadId")) != self.selected
            || tree.get(self.drafts, key) != absent
            || tree.children(tail).count() != 3
            || self.text(tree.get(tail, b"role")) != Some("user")
            || post_text(prompt)? != prompt
            || id.strip_prefix(prefix) != Some(self.revision().as_bytes())
            || text.len() > crate::renderer_bridge::maximum_assistant_bytes
            || text.trim().is_empty()
            || text
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
        {
            return Err(invalid);
        }
        Ok(text)
    }

    fn write_message(&self, role: author, text: &str, out: &mut writer<'_>) -> result<()> {
        let text = self.append_text(role, text)?;
        let mut buf = [0; 32];
        let id = self.post_id(&mut buf)?;
        let tree = &self.tree;
        let key = self.selected_id().ok_or(invalid)?.as_bytes();
        out.append(br#"{"revision":"#)?;
        out.append(self.revision().as_bytes())?;
        out.append(br#","activeThreadId":"#)?;
        out.quote(key)?;
        out.append(br#","drafts":{"#)?;
        let mut first = true;
        for field in tree.children(self.drafts) {
            let name = tree.bytes(tree.node(field).name);
            if name != key {
                if !first {
                    out.append(b",")?;
                }
                first = false;
                out.quote(name)?;
                out.append(b":")?;
                out.encode(tree, field)?;
            }
        }
        out.append(br#"},"threads":["#)?;
        for (i, thread) in tree.children(self.threads).enumerate() {
            if i != 0 {
                out.append(b",")?;
            }
            out.append(b"{")?;
            let mut first = true;
            for field in tree.children(thread) {
                let name = tree.bytes(tree.node(field).name);
                if name == b"workspaceBinding" {
                    continue;
                }
                if !first {
                    out.append(b",")?;
                }
                first = false;
                out.quote(name)?;
                out.append(b":")?;
                match name {
                    b"title" if thread == self.selected => {
                        out.quote(self.post_title(text, &mut [0; title_limit + 3]))?
                    }
                    b"messages" if thread == self.selected => {
                        out.append(b"[")?;
                        for message in tree.children(field) {
                            out.encode(tree, message)?;
                            out.append(b",")?;
                        }
                        out.append(br#"{"id":"#)?;
                        out.quote(id)?;
                        out.append(br#","role":"#)?;
                        out.quote(role.role().as_bytes())?;
                        out.append(br#","content":"#)?;
                        out.quote(text.as_bytes())?;
                        out.append(b"}]")?;
                    }
                    _ => out.encode(tree, field)?,
                }
            }
            out.append(b"}")?;
        }
        out.append(b"]}")
    }

    /// The independent reader must have recovered exactly one append, the
    /// matching draft removal and the two revision increments. Compare decoded
    /// fields so JSON ordering and escaping do not affect the check.
    pub fn verify_message(&self, text: &str, reply: &[u8], scratch: &mut storage) -> bool {
        self.verify_append(author::user, text, reply, scratch)
    }

    pub fn verify_assistant(&self, text: &str, reply: &[u8], scratch: &mut storage) -> bool {
        self.verify_append(author::assistant, text, reply, scratch)
    }

    fn verify_append(&self, role: author, text: &str, reply: &[u8], scratch: &mut storage) -> bool {
        let mut after = scratch.reader();
        let valid = after.load(reply).is_ok() && self.matches_post(role, text, &after).is_ok();
        after.clear();
        valid
    }

    fn matches_post(&self, role: author, text: &str, after: &reader<'_>) -> result<()> {
        let text = self.append_text(role, text)?;
        let key = self.selected_id().ok_or(invalid)?.as_bytes();
        let (old, new) = (&self.tree, &after.tree);
        if self.selection() != after.selection()
            || self.selected_id() != after.selected_id()
            || new.revision(after.root)? != old.revision(self.root)? + 1
            || new.revision(after.selected)? != old.revision(self.selected)? + 1
            || new.get(after.drafts, key) != absent
            || !same_fields(
                old,
                self.root,
                new,
                after.root,
                &[b"threads", b"activeThreadId", b"revision", b"drafts"],
            )
            || !same_fields(old, self.drafts, new, after.drafts, &[key])
            || old.children(self.threads).count() != new.children(after.threads).count()
        {
            return Err(invalid);
        }
        for (a, b) in old.children(self.threads).zip(new.children(after.threads)) {
            let skip: &[&[u8]] = if a == self.selected {
                &[b"messages", b"title", b"revision"]
            } else {
                &[]
            };
            if !same_fields(old, a, new, b, skip) {
                return Err(invalid);
            }
        }
        if new.value(new.get(after.selected, b"title"))
            != self.post_title(text, &mut [0; title_limit + 3])
        {
            return Err(invalid);
        }
        let mut messages = new.children(new.get(after.selected, b"messages"));
        for a in old.children(old.get(self.selected, b"messages")) {
            let b = messages.next().ok_or(invalid)?;
            if !same_entry(old, a, new, b) {
                return Err(invalid);
            }
        }
        let last = messages.next().ok_or(invalid)?;
        if messages.next().is_some()
            || new.children(last).count() != 3
            || after.text(new.get(last, b"role")) != Some(role.role())
            || after.text(new.get(last, b"content")) != Some(text)
            || after.text(new.get(last, b"id")).map(str::as_bytes)
                != Some(self.post_id(&mut [0; 32])?)
        {
            return Err(invalid);
        }
        Ok(())
    }
}

fn post_text(text: &str) -> result<&str> {
    let trimmed = text.trim_matches(' ');
    if trimmed.is_empty() || !text.bytes().all(|c| c == b' ' || c.is_ascii_graphic()) {
        Err(invalid)
    } else {
        Ok(trimmed)
    }
}

// Object fields are sorted and unique at decode time. Arrays retain order.
fn same_fields(
    a: &document<'_>,
    left: index,
    b: &document<'_>,
    right: index,
    skip: &[&[u8]],
) -> bool {
    let mut other = b
        .children(right)
        .filter(|&i| !skip.contains(&b.bytes(b.node(i).name)));
    a.children(left)
        .filter(|&i| !skip.contains(&a.bytes(a.node(i).name)))
        .all(|i| other.next().is_some_and(|j| same_entry(a, i, b, j)))
        && other.next().is_none()
}

fn same_entry(a: &document<'_>, left: index, b: &document<'_>, right: index) -> bool {
    let x = a.node(left);
    let y = b.node(right);
    x.shape == y.shape
        && a.bytes(x.name) == b.bytes(y.name)
        && a.value(left) == b.value(right)
        && same_fields(a, left, b, right, &[])
}

#[cfg(test)]
mod tests {
    use super::*;

    const before: &str = r#"{"ok":true,"result":{"version":1,"revision":7,"activeThreadId":"a",
        "pinned":[{"threadId":"b"}],"drafts":{"a":{"text":"stay"},"b":{"text":"keep","attachments":[]}},
        "threads":[{"id":"a","title":"One","createdAt":1,"revision":2,"messages":[]},
        {"id":"b","title":"Two","createdAt":2,"revision":4,"directory":"work","workspaceBinding":{"grant":3},
        "messages":[{"id":"old","role":"assistant","content":"earlier"}]}]}}"#;
    const after: &str = r#"{"ok":true,"result":{"version":1,"revision":8,"activeThreadId":"b",
        "pinned":[{"threadId":"b"}],"drafts":{"a":{"text":"stay"}},
        "threads":[{"id":"a","title":"One","createdAt":1,"revision":2,"messages":[]},
        {"id":"b","title":"Two","createdAt":2,"revision":5,"directory":"work","workspaceBinding":{"grant":3},
        "messages":[{"id":"old","role":"assistant","content":"earlier"},
        {"id":"anomalous-local-8","content":"hello!","role":"user"}]}]}}"#;

    #[test]
    fn post_is_a_single_local_append_and_a_scoped_draft_removal() {
        let mut source = storage::empty;
        let mut scratch = storage::empty;
        let mut view = source.reader();
        view.load(before.as_bytes()).unwrap();
        assert!(view.select(1));
        let mut out = [0xa5; 1024];
        let n = view.message_patch(" hello!  ", &mut out).unwrap();
        let patch = str::from_utf8(&out[..n]).unwrap();
        assert!(patch.starts_with(
            r#"{"revision":7,"activeThreadId":"b","drafts":{"a":{"text":"stay"}},"threads":["#
        ));
        assert!(patch.ends_with(r#"{"id":"anomalous-local-8","role":"user","content":"hello!"}],"revision":4,"title":"Two"}]}"#));
        assert!(!patch.contains("workspaceBinding"));
        assert_eq!(out[n], 0xa5);
        assert!(view.verify_message(" hello!  ", after.as_bytes(), &mut scratch));
        for (from, to) in [
            ("anomalous-local-8", "duplicate"),
            ("hello!", "different"),
            ("earlier", "changed"),
            (r#""user""#, r#""assistant""#),
            ("stay", ""),
            ("One", "Other"),
            (r#""revision":8"#, r#""revision":7"#),
            (r#""revision":5"#, r#""revision":4"#),
            (r#""grant":3"#, r#""grant":4"#),
            (r#""threadId":"b""#, r#""threadId":"a""#),
            (r#""activeThreadId":"b""#, r#""activeThreadId":"a""#),
            (r#""drafts":{"a""#, r#""drafts":{"b":{"text":""},"a""#),
            (r#""role":"user""#, r#""role":"user","meta":{}"#),
            (
                r#""role":"user"}]"#,
                r#""role":"user"},{"role":"assistant"}]"#,
            ),
        ] {
            let altered = after.replace(from, to);
            assert_ne!(altered, after);
            assert!(
                !view.verify_message("hello!", altered.as_bytes(), &mut scratch),
                "{from}"
            );
        }
        assert!(scratch.bytes.iter().all(|&b| b == 0));
        assert_eq!(view.draft(), Some("keep"));
        assert_eq!(view.revision(), "7");
    }

    #[test]
    fn refuse_lossy_posts_and_scrub_incomplete_output() {
        let mut source = storage::empty;
        let mut view = source.reader();
        let mut out = [0xa5; 1024];
        for snapshot in [
            before.replace(r#""attachments":[]"#, r#""attachments":[{"path":"doc"}]"#),
            before.replace(r#""attachments":[]"#, r#""opaque":1"#),
            before.replace("old", "anomalous-local-8"),
            before.replace(r#""revision":4"#, r#""revision":9007199254740990"#),
            before.replace(r#""revision":7"#, r#""revision":9007199254740990"#),
        ] {
            view.load(snapshot.as_bytes()).unwrap();
            assert!(view.select(1));
            assert!(view.message_patch("hello!", &mut out).is_err());
        }
        view.load(before.as_bytes()).unwrap();
        for text in ["", "   ", "two\nlines", "café"] {
            assert!(view.message_patch(text, &mut out).is_err());
        }
        assert_eq!(view.message_patch("hello!", &mut out[..20]), Err(limit));
        assert_eq!(&out[..12], &[0; 12]);
        assert_eq!(out[20], 0xa5);
    }

    #[test]
    fn assistant_requires_the_durable_user_tail_and_preserves_all_other_data() {
        let mut source = storage::empty;
        let mut scratch = storage::empty;
        let mut view = source.reader();
        let mut out = [0; 4096];
        view.load(after.as_bytes()).unwrap();
        let text = "First line\n\t\"café\"";
        let n = view.assistant_patch(text, &mut out).unwrap();
        let tail = r#"{"id":"anomalous-local-9","role":"assistant","content":"First line\u000a\u0009\"café\""}"#;
        assert!(str::from_utf8(&out[..n]).unwrap().contains(tail));
        let candidate = after
            .replace(r#""revision":8"#, r#""revision":9"#)
            .replace(r#""revision":5"#, r#""revision":6"#)
            .replace(
                r#""role":"user"}]"#,
                &[r#""role":"user"},"#, tail, "]"].concat(),
            );
        assert!(view.verify_assistant(text, candidate.as_bytes(), &mut scratch));
        for (from, to) in [
            ("café", "edited"),
            ("stay", "changed"),
            ("hello!", "other"),
            ("local-9", "local-8"),
            ("Two", "title"),
        ] {
            assert!(!view.verify_assistant(
                text,
                candidate.replace(from, to).as_bytes(),
                &mut scratch
            ));
        }
        assert!(!view.verify_message(text, candidate.as_bytes(), &mut scratch));
        for bad in [
            "",
            " \t\n",
            "a\r",
            "\0",
            "\u{7f}",
            "\u{85}",
            &"é".repeat(1025),
        ] {
            assert!(view.assistant_patch(bad, &mut out).is_err());
        }
        assert!(view.assistant_patch(&"é".repeat(1024), &mut out).is_ok());
        for altered in [
            after.replace("local-8", "local-7"),
            after.replace(r#""user""#, r#""assistant""#),
            after.replace("hello!", "  "),
            after.replace(r#""drafts":{"a""#, r#""drafts":{"b":{"text":""},"a""#),
            after.replace(r#""activeThreadId":"b""#, r#""activeThreadId":"a""#),
        ] {
            view.load(altered.as_bytes()).unwrap();
            view.select(1);
            assert!(view.assistant_patch("ok", &mut out).is_err());
        }
    }

    #[test]
    fn first_post_names_only_an_untitled_empty_chat() {
        let mut source = storage::empty;
        let mut view = source.reader();
        let mut out = [0; 1024];
        view.load(before.replace("One", "New Conversation").as_bytes())
            .unwrap();
        let n = view.message_patch(&"x".repeat(43), &mut out).unwrap();
        assert!(
            str::from_utf8(&out[..n])
                .unwrap()
                .contains(&("x".repeat(42) + "…"))
        );
        assert!(view.select(1));
        let n = view.message_patch("z", &mut out).unwrap();
        assert!(
            str::from_utf8(&out[..n])
                .unwrap()
                .contains(r#""title":"Two""#)
        );
    }
}
