//! Derive the proposed edit and independent readback requirements from the
//! old snapshot. Never copy a workspace binding into a renderer proposal.

use super::*;
use message::{author, post_text, title_limit};

pub(super) enum request<'a> {
    create,
    rename(&'a str),
    append(author, &'a str),
}

struct buffers {
    id: [u8; 32],
    time: [u8; 16],
    title: [u8; title_limit + 3],
}

impl buffers {
    const empty: Self = Self {
        id: [0; 32],
        time: [0; 16],
        title: [0; title_limit + 3],
    };
}

struct proposal<'a> {
    active: &'a [u8],
    title: &'a [u8],
    action: action<'a>,
}

#[derive(Clone, Copy)]
enum action<'a> {
    create {
        created_at: &'a [u8],
    },
    rename,
    append {
        role: author,
        text: &'a str,
        id: &'a [u8],
    },
}

// Only called with positive values bounded by maximum_revision (16 digits).
pub(super) fn decimal(mut number: u64, buffer: &mut [u8]) -> usize {
    let mut start = buffer.len();
    while number != 0 {
        start -= 1;
        buffer[start] = b'0' + (number % 10) as u8;
        number /= 10;
    }
    start
}

impl reader<'_> {
    /// Create a selected, empty chat at the start of the history.
    pub fn create_patch(&self, output: &mut [u8]) -> result<usize> {
        self.change_patch(request::create, output)
    }

    pub fn verify_create(&self, reply: &[u8], scratch: &mut storage) -> bool {
        self.verify_change(request::create, reply, scratch)
    }

    /// Select and retitle the current row without consuming any drafts.
    pub fn rename_patch(&self, title: &str, output: &mut [u8]) -> result<usize> {
        self.change_patch(request::rename(title), output)
    }

    pub fn verify_rename(&self, title: &str, reply: &[u8], scratch: &mut storage) -> bool {
        self.verify_change(request::rename(title), reply, scratch)
    }

    // Scope IDs to one serialized history. Also reject collisions with imports.
    pub(super) fn next_id<'a>(&self, prefix: &[u8], buf: &'a mut [u8; 32]) -> result<&'a [u8]> {
        let next = self.tree.revision(self.root)? + 1;
        let start = decimal(next, buf);
        let begin = start.checked_sub(prefix.len()).ok_or(limit)?;
        buf[begin..start].copy_from_slice(prefix);
        Ok(&buf[begin..])
    }

    fn prepare_create<'a>(&self, buf: &'a mut buffers) -> result<proposal<'a>> {
        let tree = &self.tree;
        self.check_snapshot()?;
        // The extra object has five fields including Matrix's revision.
        let extra = 6 + usize::from(tree.get(self.root, b"revision") == absent);
        if usize::from(tree.count) + extra > tree.nodes.len() {
            return Err(limit);
        }
        let active = self.next_id(b"anomalous-chat-", &mut buf.id)?;
        // A logical ordering value within this history, never a wall clock.
        let mut newest = 0;
        for thread in tree.children(self.threads) {
            if tree.value(tree.get(thread, b"id")) == active {
                return Err(invalid);
            }
            let raw = tree.value(tree.get(thread, b"createdAt"));
            let mut value = 0;
            for &digit in raw {
                if !digit.is_ascii_digit() {
                    return Err(invalid);
                }
                value = value * 10 + u64::from(digit - b'0');
                if value >= maximum_revision {
                    return Err(limit);
                }
            }
            newest = newest.max(value);
        }
        let start = decimal(newest + 1, &mut buf.time);
        Ok(proposal {
            active,
            title: b"New Conversation",
            action: action::create {
                created_at: &buf.time[start..],
            },
        })
    }

    fn prepare<'a>(&'a self, request: request<'a>, buf: &'a mut buffers) -> result<proposal<'a>> {
        let tree = &self.tree;
        if tree.revision(self.root)? == maximum_revision
            || (!matches!(request, request::create)
                && tree.revision(self.selected)? == maximum_revision)
        {
            return Err(limit);
        }
        match request {
            request::rename(title) => {
                self.check_snapshot()?;
                let title = post_text(title)?;
                if title.len() > maximum_title_bytes || self.selected_title() == Some(title) {
                    return Err(invalid);
                }
                Ok(proposal {
                    active: self.selected_id().ok_or(invalid)?.as_bytes(),
                    title: title.as_bytes(),
                    action: action::rename,
                })
            }
            request::append(role, text) => {
                let text = self.append_text(role, text)?;
                Ok(proposal {
                    active: self.selected_id().ok_or(invalid)?.as_bytes(),
                    title: self.post_title(text, &mut buf.title),
                    action: action::append {
                        role,
                        text,
                        id: self.post_id(&mut buf.id)?,
                    },
                })
            }
            request::create => self.prepare_create(buf),
        }
    }

    pub(super) fn change_patch(&self, request: request<'_>, output: &mut [u8]) -> result<usize> {
        let mut buf = buffers::empty;
        let edit = self.prepare(request, &mut buf)?;
        Self::encode_patch(output, |out| self.write_change(edit, out))
    }

    fn write_change(&self, edit: proposal<'_>, out: &mut writer<'_>) -> result<()> {
        let tree = &self.tree;
        out.append(br#"{"revision":"#)?;
        out.append(self.revision().as_bytes())?;
        out.append(br#","activeThreadId":"#)?;
        out.quote(edit.active)?;
        if matches!(edit.action, action::append { .. }) {
            out.append(br#","drafts":{"#)?;
            let mut first = true;
            for field in tree.children(self.drafts) {
                let name = tree.bytes(tree.node(field).name);
                if name != edit.active {
                    if !first {
                        out.append(b",")?;
                    }
                    first = false;
                    out.quote(name)?;
                    out.append(b":")?;
                    out.encode(tree, field)?;
                }
            }
            out.append(b"}")?;
        }
        out.append(br#","threads":["#)?;
        let creating = matches!(edit.action, action::create { .. });
        if let action::create { created_at } = edit.action {
            out.append(br#"{"id":"#)?;
            out.quote(edit.active)?;
            out.append(br#","title":"#)?;
            out.quote(edit.title)?;
            out.append(br#","messages":[],"createdAt":"#)?;
            out.append(created_at)?;
            out.append(b"}")?;
        }
        for (i, thread) in tree.children(self.threads).enumerate() {
            if creating || i != 0 {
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
                match (thread == self.selected, name, edit.action) {
                    (true, b"title", action::rename | action::append { .. }) => {
                        out.quote(edit.title)?
                    }
                    (true, b"messages", action::append { role, text, id }) => {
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

    pub(super) fn verify_change(
        &self,
        request: request<'_>,
        reply: &[u8],
        scratch: &mut storage,
    ) -> bool {
        let mut after = scratch.reader();
        let valid = after.load(reply).is_ok() && self.matches_change(request, &after).is_ok();
        after.clear();
        valid
    }

    fn matches_change(&self, request: request<'_>, after: &reader<'_>) -> result<()> {
        let mut buf = buffers::empty;
        let edit = self.prepare(request, &mut buf)?;
        let (old, new) = (&self.tree, &after.tree);
        if after.selected_id().map(str::as_bytes) != Some(edit.active)
            || after.selected_title().map(str::as_bytes) != Some(edit.title)
            || new.revision(after.root)? != old.revision(self.root)? + 1
            || !same_fields(
                old,
                self.root,
                new,
                after.root,
                &[b"threads", b"activeThreadId", b"revision", b"drafts"],
            )
        {
            return Err(invalid);
        }
        let mut others = new.children(after.threads);
        if let action::create { created_at } = edit.action {
            if others.next() != Some(after.selected)
                || new.children(after.selected).count() != 5
                || new.revision(after.selected)? != 1
                || new.value(new.get(after.selected, b"createdAt")) != created_at
                || after.messages().next().is_some()
            {
                return Err(invalid);
            }
        } else if new.revision(after.selected)? != old.revision(self.selected)? + 1 {
            return Err(invalid);
        }
        for a in old.children(self.threads) {
            let b = others.next().ok_or(invalid)?;
            let skip: &[&[u8]] = match (a == self.selected, edit.action) {
                (true, action::append { .. }) => &[b"messages", b"title", b"revision"],
                (true, action::rename) => &[b"title", b"revision"],
                _ => &[],
            };
            if !same_fields(old, a, new, b, skip) {
                return Err(invalid);
            }
        }
        if others.next().is_some() {
            return Err(invalid);
        }
        if let action::append { role, text, id } = edit.action {
            if new.get(after.drafts, edit.active) != absent
                || !same_fields(old, self.drafts, new, after.drafts, &[edit.active])
            {
                return Err(invalid);
            }
            self.check_append(role, text, id, after)
        } else if same_fields(old, self.drafts, new, after.drafts, &[]) {
            Ok(())
        } else {
            Err(invalid)
        }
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

pub(super) fn same_entry(a: &document<'_>, left: index, b: &document<'_>, right: index) -> bool {
    let x = a.node(left);
    let y = b.node(right);
    x.shape == y.shape
        && a.bytes(x.name) == b.bytes(y.name)
        && a.value(left) == b.value(right)
        && same_fields(a, left, b, right, &[])
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::conversation_update::{empty, reconcile};
    use std::string::String;

    const original: &str = r#"{"version":1,"revision":12,"activeThreadId":"a",
        "threads":[{"id":"a","title":"Keep","createdAt":99,"revision":1,"messages":[]},
            {"id":"b","title":"Second","revision":7,"directory":"work","workspaceBinding":{"grant":2},
            "createdAt":2,"messages":[{"role":"assistant","content":"earlier"}]}],
        "drafts":{"b":{"text":"stay","attachments":[{"file":1}]},"a":{"opaque":true}},
        "pinned":[{"threadId":"a"}],"extra":[1,2]}"#;

    fn envelope(document: &str) -> String {
        [r#"{"ok":true,"result":"#, document, "}"].concat()
    }

    fn saved(document: &str, patch: &[u8]) -> String {
        let mut candidate = [0; 4096];
        let n = reconcile(Some(document.as_bytes()), patch, &mut candidate).unwrap();
        envelope(str::from_utf8(&candidate[..n]).unwrap())
    }

    #[test]
    fn creation_requires_a_snapshot_but_no_existing_selection() {
        let mut source = storage::empty;
        let mut view = source.reader();
        let mut scratch = storage::empty;
        let mut out = [0xa5; 512];
        assert_eq!(view.create_patch(&mut out), Err(invalid));
        let initial = str::from_utf8(empty).unwrap();
        view.load(envelope(initial).as_bytes()).unwrap();
        assert_eq!(view.selected_title(), None);
        assert_eq!(view.rename_patch("hello", &mut out), Err(invalid));
        let n = view.create_patch(&mut out).unwrap();
        let reply = saved(initial, &out[..n]);
        assert!(view.verify_create(reply.as_bytes(), &mut scratch));
        assert_eq!(view.selection(), None);
        view.load(reply.as_bytes()).unwrap();
        assert_eq!(view.selection(), Some(0));
        assert_eq!(view.selected_title(), Some("New Conversation"));
        assert_eq!(view.selected_id(), Some("anomalous-chat-1"));
        assert!(view.messages().next().is_none());
        assert!(reply.contains(r#""createdAt":1"#));
        assert!(!view.verify_create(reply.as_bytes(), &mut scratch));
        let n = view.message_patch("First post", &mut out).unwrap();
        assert!(
            str::from_utf8(&out[..n])
                .unwrap()
                .contains(r#""title":"First post""#)
        );
    }

    #[test]
    fn check_every_retained_field_and_exactly_one_creation_or_rename() {
        let mut source = storage::empty;
        let mut view = source.reader();
        view.load(envelope(original).as_bytes()).unwrap();
        assert!(view.select(1));
        let mut scratch = storage::empty;
        let mut out = [0xa5; 1024];
        for create in [true, false] {
            let title = r#"  My "chat"  "#;
            let n = if create {
                view.create_patch(&mut out)
            } else {
                view.rename_patch(title, &mut out)
            }
            .unwrap();
            let patch = str::from_utf8(&out[..n]).unwrap();
            assert!(!patch.contains("workspaceBinding"));
            assert!(!patch.contains("drafts"));
            let reply = saved(original, &out[..n]);
            let mut verified = |body: &str| {
                if create {
                    view.verify_create(body.as_bytes(), &mut scratch)
                } else {
                    view.verify_rename(title, body.as_bytes(), &mut scratch)
                }
            };
            assert!(verified(&reply));
            assert!(!verified("{}"));
            for (from, to) in [
                ("stay", "lost"),
                ("earlier", "changed"),
                ("Keep", "modified"),
                (r#""grant":2"#, r#""grant":3"#),
                (r#""file":1"#, r#""file":2"#),
                (r#""threadId":"a""#, r#""threadId":"b""#),
                (r#""revision":13"#, r#""revision":12"#),
                (r#""extra":[1,2]"#, r#""extra":[2,1]"#),
            ] {
                assert!(reply.contains(from));
                assert!(!verified(&reply.replace(from, to)), "{from}");
            }
            if create {
                assert!(reply.contains(r#""activeThreadId":"anomalous-chat-13""#));
                for (from, to) in [
                    ("anomalous-chat-13", "other"),
                    ("New Conversation", "New"),
                    (r#""createdAt":100"#, r#""createdAt":3"#),
                    (r#""createdAt":100"#, r#""createdAt":100,"extra":true"#),
                    (r#""messages":[]"#, r#""messages":[{}]"#),
                    (
                        r#""revision":1,"title":"New"#,
                        r#""revision":0,"title":"New"#,
                    ),
                ] {
                    assert!(reply.contains(from));
                    assert!(!verified(&reply.replace(from, to)), "{from}");
                }
                assert!(!view.verify_rename(title, reply.as_bytes(), &mut scratch));
            } else {
                for (from, to) in [
                    (r#""activeThreadId":"b""#, r#""activeThreadId":"a""#),
                    (r#""revision":8"#, r#""revision":7"#),
                    (r#"My \"chat\""#, "other"),
                ] {
                    assert!(reply.contains(from));
                    assert!(!verified(&reply.replace(from, to)), "{from}");
                }
                assert!(!view.verify_create(reply.as_bytes(), &mut scratch));
            }
            assert!(scratch.bytes.iter().all(|&b| b == 0));
            assert_eq!(view.selected_title(), Some("Second"));
            assert_eq!(view.draft(), Some("stay"));
            assert_eq!(view.revision(), "12");
            out.fill(0xa5);
            let short = &mut out[..n - 1];
            let bad = if create {
                view.create_patch(short)
            } else {
                view.rename_patch(title, short)
            };
            assert_eq!(bad, Err(limit));
            assert_eq!(out[0], 0);
            assert_eq!(out[n - 1], 0xa5);
        }
    }

    #[test]
    fn refuse_lossy_or_oversized_management_actions() {
        let mut source = storage::empty;
        let mut view = source.reader();
        let mut out = [0; 1024];
        view.load(envelope(original).as_bytes()).unwrap();
        for title in ["", "  ", " Keep ", "café", "a\n", "\tx", &"x".repeat(65)] {
            assert_eq!(view.rename_patch(title, &mut out), Err(invalid));
        }
        assert!(view.rename_patch(&"x".repeat(64), &mut out).is_ok());
        for bad in [
            original.replace(r#""revision":12"#, r#""revision":9007199254740990"#),
            original.replace(r#""threadId":"a""#, r#""threadId":"missing""#),
            original.replace(r#""drafts":{"#, r#""drafts":{"orphan":{},"#),
            original.replace(r#""revision":7,"#, ""),
        ] {
            view.load(envelope(&bad).as_bytes()).unwrap();
            assert!(view.create_patch(&mut out).is_err());
            assert!(view.rename_patch("Rename", &mut out).is_err());
        }
        for bad in [
            original.replace(r#""b""#, r#""anomalous-chat-13""#),
            original.replace("99", "-1"),
            original.replace("99", "9007199254740990"),
            original.replace("99", &"9".repeat(64)),
        ] {
            view.load(envelope(&bad).as_bytes()).unwrap();
            assert!(view.create_patch(&mut out).is_err());
        }
        // Exercise exactly six free nodes and then one fewer. The complete
        // result must fit even after Matrix fills in the revision field.
        view.load(envelope(original).as_bytes()).unwrap();
        let free = view.tree.nodes.len() - usize::from(view.tree.count);
        for spare in [6, 5] {
            let padding = "0,".repeat(free - spare);
            let large = original.replace("[1,2]", &["[", &padding, "1,2]"].concat());
            view.load(envelope(&large).as_bytes()).unwrap();
            assert_eq!(view.create_patch(&mut out).is_ok(), spare == 6);
        }
        let full = original.replace(r#""revision":1,"#, r#""revision":9007199254740990,"#);
        view.load(envelope(&full).as_bytes()).unwrap();
        assert_eq!(view.rename_patch("New", &mut out), Err(limit));
        assert!(view.create_patch(&mut out).is_ok());
    }
}
