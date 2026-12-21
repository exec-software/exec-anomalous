//! Bounded native implementation of the v55 conversation save contract in
//! antimatter.threads. Only the owner of the state grant publishes the result.
//! This module cannot read files, grant a workspace binding or perform I/O.

#[cfg(feature = "native_renderer_baseline")]
pub mod view;

use core::cmp::Ordering;
use update_error::{conflict, invalid, limit};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum update_error {
    invalid,
    conflict,
    limit,
}

type result<T> = Result<T, update_error>;

/// Canonical absent state. An unchanged first save needs no durable record.
pub const empty: &[u8] =
    br#"{"activeThreadId":null,"drafts":{},"pinned":[],"revision":0,"threads":[],"version":1}"#;
const maximum_revision: u64 = 9_007_199_254_740_990;
const document_bytes: usize = if cfg!(feature = "native_renderer_baseline") {
    crate::renderer_bridge::maximum_baseline_body_bytes + 1024
} else {
    9216
};
const maximum_nodes: usize = 1024;
const maximum_depth: usize = 32;

/// Missing state means an empty snapshot. A present, invalid snapshot fails
/// closed. Only the returned prefix is publishable, and only on success.
/// Reserve 21 bytes of the 3072-byte reply for the renderer envelope.
#[inline(never)]
pub fn reconcile(current: Option<&[u8]>, patch: &[u8], out: &mut [u8; 4096]) -> result<usize> {
    let current = current.unwrap_or(empty);
    if current.len() > 4096 || patch.len() > 3072 {
        return Err(limit);
    }
    let mut tree = document {
        bytes: &mut [0; document_bytes],
        used: 0,
        nodes: &mut [node::new(kind::null); 2 * maximum_nodes + 512],
        count: 1,
    };
    let stored = tree.parse(current)?;
    let request = tree.parse(patch)?;
    tree.update(stored, request)?;
    let mut reply = writer {
        output: &mut out[..3051],
        used: 0,
        nodes: 0,
    };
    reply.encode(&tree, stored)?;
    Ok(reply.used)
}

// Node zero denotes an absent field. When a missing value needs to be
// materialized (e.g. a cleared selection), its value is JSON null.
type index = u16;
const absent: index = 0;

#[derive(Clone, Copy, Eq, PartialEq)]
enum kind {
    null,
    boolean,
    integer,
    decimal,
    text,
    array,
    object,
}

#[derive(Clone, Copy)]
struct span(u16, u16);

#[derive(Clone, Copy)]
struct node {
    name: span,
    value: span,
    first: index,
    next: index,
    shape: kind,
}

impl node {
    const fn new(shape: kind) -> Self {
        Self {
            name: span(0, 0),
            value: span(0, 0),
            first: absent,
            next: absent,
            shape,
        }
    }
}

// Two input documents plus shallow copies for changed fields. No input or
// output may individually exceed the guest NILData reader's node budget.
struct document<'a> {
    bytes: &'a mut [u8],
    used: u16,
    nodes: &'a mut [node],
    count: index,
}

impl document<'_> {
    fn node(&self, id: index) -> node {
        self.nodes[usize::from(id)]
    }

    fn allocate(&mut self, item: node) -> result<index> {
        let id = self.count;
        *self.nodes.get_mut(usize::from(id)).ok_or(limit)? = item;
        self.count += 1;
        Ok(id)
    }

    fn save(&mut self, bytes: &[u8]) -> result<span> {
        let start = self.used;
        let end = usize::from(start) + bytes.len();
        self.bytes
            .get_mut(usize::from(start)..end)
            .ok_or(limit)?
            .copy_from_slice(bytes);
        self.used = end as u16;
        Ok(span(start, self.used))
    }

    fn bytes(&self, span(start, end): span) -> &[u8] {
        &self.bytes[usize::from(start)..usize::from(end)]
    }

    fn value(&self, id: index) -> &[u8] {
        self.bytes(self.node(id).value)
    }

    fn children(&self, id: index) -> impl Iterator<Item = index> + '_ {
        let mut next = self.node(id).first;
        core::iter::from_fn(move || {
            if next == absent {
                return None;
            }
            let child = next;
            next = self.node(child).next;
            Some(child)
        })
    }

    fn get(&self, id: index, name: &[u8]) -> index {
        if self.node(id).shape != kind::object {
            return absent;
        }
        self.children(id)
            .find(|&child| self.bytes(self.node(child).name) == name)
            .unwrap_or(absent)
    }

    // Arrays retain insertion order. Object keys are ordered by decoded UTF-8
    // bytes, exactly as in NILData, including during duplicate detection.
    fn insert(&mut self, owner: index, item: node) -> result<()> {
        let id = self.allocate(item)?;
        self.link(owner, id)
    }

    fn link(&mut self, owner: index, id: index) -> result<()> {
        let item = self.node(id);
        let object = self.node(owner).shape == kind::object;
        let mut previous = absent;
        let mut next = self.node(owner).first;
        while next != absent {
            if object {
                match self.bytes(item.name).cmp(self.bytes(self.node(next).name)) {
                    Ordering::Less => break,
                    Ordering::Equal => return Err(invalid),
                    Ordering::Greater => {}
                }
            }
            previous = next;
            next = self.node(next).next;
        }
        self.nodes[usize::from(id)].next = next;
        if previous == absent {
            self.nodes[usize::from(owner)].first = id;
        } else {
            self.nodes[usize::from(previous)].next = id;
        }
        Ok(())
    }

    fn equal(&self, left: node, right: node, skip_revision: bool) -> bool {
        if left.shape != right.shape || self.bytes(left.value) != self.bytes(right.value) {
            return false;
        }
        let mut a = left.first;
        let mut b = right.first;
        loop {
            if skip_revision {
                if self.bytes(self.node(a).name) == b"revision" {
                    a = self.node(a).next;
                }
                if self.bytes(self.node(b).name) == b"revision" {
                    b = self.node(b).next;
                }
            }
            if a == absent || b == absent {
                return a == b;
            }
            let (x, y) = (self.node(a), self.node(b));
            if self.bytes(x.name) != self.bytes(y.name) || !self.equal(x, y, false) {
                return false;
            }
            a = x.next;
            b = y.next;
        }
    }

    fn set(&mut self, owner: index, name: &[u8], item: node) -> result<bool> {
        let old = self.get(owner, name);
        if old == absent {
            let name = self.save(name)?;
            self.insert(owner, node { name, ..item })?;
        } else {
            let previous = self.node(old);
            if self.equal(previous, item, false) {
                return Ok(false);
            }
            self.nodes[usize::from(old)] = node {
                name: previous.name,
                next: previous.next,
                ..item
            };
        }
        Ok(true)
    }

    fn revision(&self, owner: index) -> result<u64> {
        let field = self.get(owner, b"revision");
        if field == absent {
            return Ok(0);
        }
        if self.node(field).shape != kind::integer {
            return Err(invalid);
        }
        let value = self.value(field);
        if value == b"-0" {
            return Ok(0);
        }
        if value.starts_with(b"-") {
            return Err(invalid);
        }
        let mut revision = 0;
        for &digit in value {
            revision = revision * 10 + u64::from(digit - b'0');
            if revision > maximum_revision {
                return Err(invalid);
            }
        }
        Ok(revision)
    }

    fn set_revision(&mut self, owner: index, mut revision: u64) -> result<()> {
        if revision > maximum_revision {
            return Err(limit);
        }
        let mut digits = [0; 16];
        let mut start = digits.len();
        loop {
            start -= 1;
            digits[start] = b'0' + (revision % 10) as u8;
            revision /= 10;
            if revision == 0 {
                break;
            }
        }
        let mut number = node::new(kind::integer);
        number.value = self.save(&digits[start..])?;
        self.set(owner, b"revision", number)?;
        Ok(())
    }

    fn find_thread(&self, threads: index, id: index) -> index {
        if self.node(id).shape != kind::text {
            return absent;
        }
        self.children(threads)
            .find(|&entry| self.value(self.get(entry, b"id")) == self.value(id))
            .unwrap_or(absent)
    }

    fn validate_threads(&self, threads: index) -> result<()> {
        if self.node(threads).shape != kind::array {
            return Err(invalid);
        }
        for (offset, thread) in self.children(threads).enumerate() {
            let key = self.get(thread, b"id");
            let id = self.value(key);
            if offset >= 200 {
                return Err(limit);
            }
            if id.is_empty()
                || id.len() > 256
                || id.iter().any(|&byte| byte < 32)
                || self.find_thread(threads, key) != thread
                || self.node(self.get(thread, b"title")).shape != kind::text
                || self.node(self.get(thread, b"createdAt")).shape != kind::integer
                || self.node(self.get(thread, b"messages")).shape != kind::array
            {
                return Err(invalid);
            }
            self.revision(thread)?;
        }
        Ok(())
    }

    fn updated_thread(&mut self, old: index, requested: index) -> result<node> {
        let previous = self.revision(old)?;
        if self.revision(requested)? < previous {
            return Ok(self.node(old));
        }
        let candidate = self.allocate(node::new(kind::object))?;
        let mut field = self.node(requested).first;
        while field != absent {
            let item = self.node(field);
            if !matches!(self.bytes(item.name), b"revision" | b"workspaceBinding") {
                self.insert(candidate, item)?;
            }
            field = item.next;
        }
        // A renderer can select a path, but only the host can grant access.
        let binding = self.get(old, b"workspaceBinding");
        if binding != absent
            && self.equal(
                self.node(self.get(old, b"directory")),
                self.node(self.get(requested, b"directory")),
                false,
            )
        {
            self.insert(candidate, self.node(binding))?;
        }
        let changed = !self.equal(self.node(old), self.node(candidate), true);
        self.set_revision(candidate, previous + u64::from(changed))?;
        Ok(self.node(candidate))
    }

    fn threads(&mut self, previous: index, incoming: index, stale: bool) -> result<index> {
        self.validate_threads(previous)?;
        self.validate_threads(incoming)?;
        let live = self.allocate(node::new(kind::array))?;
        let mut request = self.node(incoming).first;
        while request != absent {
            let old = self.find_thread(previous, self.get(request, b"id"));
            let item = self.updated_thread(old, request)?;
            self.insert(live, item)?;
            request = self.node(request).next;
        }
        // A stale snapshot cannot delete conversations it has never seen.
        if stale {
            let mut old = self.node(previous).first;
            while old != absent {
                if self.find_thread(incoming, self.get(old, b"id")) == absent {
                    self.insert(live, self.node(old))?;
                }
                old = self.node(old).next;
            }
        }
        if self.children(live).count() > 200 {
            return Err(conflict);
        }
        Ok(live)
    }

    fn update(&mut self, current: index, patch: index) -> result<()> {
        let version = self.get(patch, b"version");
        if self.node(patch).shape != kind::object
            || self.value(self.get(current, b"version")) != b"1"
            || self.node(self.get(current, b"version")).shape != kind::integer
            || (version != absent
                && (self.node(version).shape != kind::integer || self.value(version) != b"1"))
            || self.node(self.get(current, b"pinned")).shape != kind::array
            || self.node(self.get(current, b"drafts")).shape != kind::object
        {
            return Err(invalid);
        }
        let revision = self.revision(current)?;
        let requested = if self.get(patch, b"revision") == absent {
            revision
        } else {
            self.revision(patch).map_err(|_| conflict)?
        };
        if requested > revision {
            return Err(conflict);
        }
        let field = |name: &[u8]| match self.get(patch, name) {
            absent => self.get(current, name),
            id => id,
        };
        let mut active = field(b"activeThreadId");
        let pins = field(b"pinned");
        let drafts = field(b"drafts");
        let incoming = field(b"threads");
        if self.node(pins).shape != kind::array || self.node(drafts).shape != kind::object {
            return Err(invalid);
        }
        let live = self.threads(
            self.get(current, b"threads"),
            incoming,
            requested < revision,
        )?;
        if self.find_thread(live, active) == absent {
            active = absent;
        }
        let safe_pins = self.allocate(node::new(kind::array))?;
        let mut pin = self.node(pins).first;
        while pin != absent {
            if self.find_thread(live, self.get(pin, b"threadId")) != absent {
                self.insert(safe_pins, self.node(pin))?;
            }
            pin = self.node(pin).next;
        }
        let safe_drafts = self.allocate(node::new(kind::object))?;
        let mut thread = self.node(live).first;
        while thread != absent {
            let draft = self.get(drafts, self.value(self.get(thread, b"id")));
            if draft != absent {
                self.insert(safe_drafts, self.node(draft))?;
            }
            thread = self.node(thread).next;
        }
        let mut changed = self.set(current, b"threads", self.node(live))?;
        changed |= self.set(current, b"activeThreadId", self.node(active))?;
        changed |= self.set(current, b"pinned", self.node(safe_pins))?;
        changed |= self.set(current, b"drafts", self.node(safe_drafts))?;
        if changed {
            self.set_revision(current, revision + 1)?;
        }
        Ok(())
    }
}

// Decode once before comparing names, IDs, grants or content. Nesting is
// checked before descent, so all later tree walks have the same depth bound.
struct parser<'a, 'storage> {
    rest: &'a [u8],
    tree: &'a mut document<'storage>,
    start: index,
}

impl document<'_> {
    fn parse(&mut self, bytes: &[u8]) -> result<index> {
        core::str::from_utf8(bytes).map_err(|_| invalid)?;
        let mut parser = parser {
            rest: bytes,
            start: self.count,
            tree: self,
        };
        let root = parser.value(0)?;
        parser.space();
        if !parser.rest.is_empty() {
            return Err(invalid);
        }
        Ok(root)
    }
}

impl parser<'_, '_> {
    fn space(&mut self) {
        while matches!(self.rest.first(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.rest = &self.rest[1..];
        }
    }

    fn consume(&mut self, prefix: &[u8]) -> bool {
        if let Some(tail) = self.rest.strip_prefix(prefix) {
            self.rest = tail;
            true
        } else {
            false
        }
    }

    fn byte(&mut self) -> result<u8> {
        let (&byte, rest) = self.rest.split_first().ok_or(invalid)?;
        self.rest = rest;
        Ok(byte)
    }

    fn hex(&mut self) -> result<u32> {
        let mut value = 0;
        for _ in 0..4 {
            let digit = char::from(self.byte()?).to_digit(16).ok_or(invalid)?;
            value = value * 16 + digit;
        }
        Ok(value)
    }

    fn string(&mut self) -> result<span> {
        if !self.consume(b"\"") {
            return Err(invalid);
        }
        let start = self.tree.used;
        loop {
            let byte = match self.byte()? {
                b'"' => return Ok(span(start, self.tree.used)),
                0..=31 => return Err(invalid),
                b'\\' => match self.byte()? {
                    byte @ (b'"' | b'\\' | b'/') => byte,
                    b'b' => 8,
                    b'f' => 12,
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    b'u' => {
                        let mut scalar = self.hex()?;
                        if (0xd800..=0xdbff).contains(&scalar) {
                            if !self.consume(br"\u") {
                                return Err(invalid);
                            }
                            let low = self.hex()?;
                            if !(0xdc00..=0xdfff).contains(&low) {
                                return Err(invalid);
                            }
                            scalar = 0x10000 + ((scalar - 0xd800) << 10) + (low - 0xdc00);
                        }
                        let ch = char::from_u32(scalar).ok_or(invalid)?;
                        self.tree.save(ch.encode_utf8(&mut [0; 4]).as_bytes())?;
                        continue;
                    }
                    _ => return Err(invalid),
                },
                byte => byte,
            };
            self.tree.save(&[byte])?;
        }
    }

    fn digits(&mut self) -> result<()> {
        let old = self.rest.len();
        while matches!(self.rest.first(), Some(b'0'..=b'9')) {
            self.rest = &self.rest[1..];
        }
        if self.rest.len() == old {
            return Err(invalid);
        }
        Ok(())
    }

    fn number(&mut self) -> result<kind> {
        self.consume(b"-");
        if !self.consume(b"0") {
            self.digits()?;
        }
        let fraction = self.consume(b".");
        if fraction {
            self.digits()?;
        }
        let exponent = self.consume(b"e") || self.consume(b"E");
        if exponent {
            if !self.consume(b"+") {
                self.consume(b"-");
            }
            self.digits()?;
        }
        Ok(if fraction || exponent {
            kind::decimal
        } else {
            kind::integer
        })
    }

    fn value(&mut self, depth: usize) -> result<index> {
        if depth > maximum_depth || usize::from(self.tree.count - self.start) >= maximum_nodes {
            return Err(limit);
        }
        self.space();
        let object = self.consume(b"{");
        if object || self.consume(b"[") {
            let (shape, close) = if object {
                (kind::object, b"}")
            } else {
                (kind::array, b"]")
            };
            let parent = self.tree.allocate(node::new(shape))?;
            self.space();
            if self.consume(close) {
                return Ok(parent);
            }
            loop {
                let mut name = span(0, 0);
                if object {
                    self.space();
                    name = self.string()?;
                    self.space();
                    if !self.consume(b":") {
                        return Err(invalid);
                    }
                }
                let child = self.value(depth + 1)?;
                self.tree.nodes[usize::from(child)].name = name;
                self.tree.link(parent, child)?;
                self.space();
                if self.consume(close) {
                    return Ok(parent);
                }
                if !self.consume(b",") {
                    return Err(invalid);
                }
            }
        }
        let mut item = node::new(kind::null);
        if self.rest.starts_with(b"\"") {
            item.shape = kind::text;
            item.value = self.string()?;
        } else if !self.consume(b"null") {
            let before = self.rest;
            item.shape = if self.consume(b"true") || self.consume(b"false") {
                kind::boolean
            } else {
                self.number()?
            };
            item.value = self.tree.save(&before[..before.len() - self.rest.len()])?;
        }
        self.tree.allocate(item)
    }
}

struct writer<'a> {
    output: &'a mut [u8],
    used: usize,
    nodes: usize,
}

impl writer<'_> {
    // The baseline guest shares this bounds check across many short JSON
    // literals so the kernel and embedded vessel fit Threshold's staging area.
    #[cfg_attr(feature = "native_renderer_baseline", inline(never))]
    fn append(&mut self, bytes: &[u8]) -> result<()> {
        let end = self.used + bytes.len();
        self.output
            .get_mut(self.used..end)
            .ok_or(limit)?
            .copy_from_slice(bytes);
        self.used = end;
        Ok(())
    }

    fn quote(&mut self, bytes: &[u8]) -> result<()> {
        let hex = b"0123456789abcdef";
        self.append(b"\"")?;
        for &byte in bytes {
            match byte {
                b'"' | b'\\' => self.append(&[b'\\', byte])?,
                0..=31 => self.append(&[
                    b'\\',
                    b'u',
                    b'0',
                    b'0',
                    hex[usize::from(byte >> 4)],
                    hex[usize::from(byte & 15)],
                ])?,
                _ => self.append(&[byte])?,
            }
        }
        self.append(b"\"")
    }

    fn encode(&mut self, tree: &document<'_>, id: index) -> result<()> {
        self.nodes += 1;
        if self.nodes > maximum_nodes {
            return Err(limit);
        }
        match tree.node(id).shape {
            kind::null => self.append(b"null"),
            kind::text => self.quote(tree.value(id)),
            kind::integer | kind::decimal | kind::boolean => self.append(tree.value(id)),
            kind::object | kind::array => {
                let object = tree.node(id).shape == kind::object;
                self.append(if object { b"{" } else { b"[" })?;
                for (offset, child) in tree.children(id).enumerate() {
                    if offset != 0 {
                        self.append(b",")?;
                    }
                    if object {
                        self.quote(tree.bytes(tree.node(child).name))?;
                        self.append(b":")?;
                    }
                    self.encode(tree, child)?;
                }
                self.append(if object { b"}" } else { b"]" })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expect(current: Option<&[u8]>, patch: &[u8], expected: &[u8]) {
        let mut out = [0xa5; 4096];
        let length = reconcile(current, patch, &mut out).unwrap();
        assert_eq!(&out[..length], expected);
        assert!(out[length..].iter().all(|&byte| byte == 0xa5));
    }

    #[test]
    fn missing_and_repeated_saves_preserve_revisions() {
        expect(None, b"{}", empty);
        let create = br#"{
            "threads":[{"id":"a","messages":[],"createdAt":12,"revision":42,
                "title":"New","workspace\u0042inding":"untrusted"}],
            "activeThreadId":"a","pinned":[{"threadId":"x"},{"threadId":"a"},1],
            "drafts":{"x":"ignore","a":{"text":"line\n\uD83D\uDE80","attachments":[]}},
            "unknown":"ignored"
        }"#;
        let saved = r#"{"activeThreadId":"a","drafts":{"a":{"attachments":[],"text":"line\u000a🚀"}},"pinned":[{"threadId":"a"}],"revision":1,"threads":[{"createdAt":12,"id":"a","messages":[],"revision":1,"title":"New"}],"version":1}"#.as_bytes();
        expect(None, create, saved);
        expect(Some(saved), create, saved);
        expect(Some(saved), br#"{"threads":[]}"#, br#"{"activeThreadId":null,"drafts":{},"pinned":[],"revision":2,"threads":[],"version":1}"#);
    }

    #[test]
    fn stale_saves_preserve_unseen_threads_and_newer_edits() {
        let current = br#"{"activeThreadId":"b","drafts":{},"pinned":[],"revision":5,"threads":[{"createdAt":1,"id":"a","messages":[],"revision":3,"title":"Keep"},{"createdAt":2,"id":"b","messages":[],"revision":1,"title":"Other"}],"version":1}"#;
        expect(Some(current), br#"{"revision":4,"threads":[{"id":"a","title":"stale","revision":2,"messages":[],"createdAt":1}]}"#, current);
        expect(Some(current), br#"{"revision":4,"threads":[{"id":"a","title":"edit","revision":3,"messages":[],"createdAt":1}]}"#,
            br#"{"activeThreadId":"b","drafts":{},"pinned":[],"revision":6,"threads":[{"createdAt":1,"id":"a","messages":[],"revision":4,"title":"edit"},{"createdAt":2,"id":"b","messages":[],"revision":1,"title":"Other"}],"version":1}"#);
        assert_eq!(
            reconcile(Some(current), br#"{"revision":6}"#, &mut [0; 4096]),
            Err(conflict)
        );
    }

    #[test]
    fn a_binding_survives_only_for_the_original_directory() {
        let current = br#"{"activeThreadId":null,"drafts":{},"host":true,"pinned":[],"revision":4,"threads":[{"createdAt":1,"directory":"/dir","id":"a","messages":[],"revision":2,"title":"A","workspaceBinding":{"grant":1}}],"version":1}"#;
        expect(Some(current),br#"{"threads":[{"directory":"\/dir","id":"\u0061","title":"A","messages":[],"createdAt":1,"revision":2,"workspaceBinding":{"grant":2}}]}"#,current);
        expect(Some(current),br#"{"threads":[{"directory":"/else","id":"a","title":"A","messages":[],"createdAt":1,"revision":2,"workspaceBinding":{"grant":2}}]}"#,
            br#"{"activeThreadId":null,"drafts":{},"host":true,"pinned":[],"revision":5,"threads":[{"createdAt":1,"directory":"/else","id":"a","messages":[],"revision":3,"title":"A"}],"version":1}"#);
    }

    #[test]
    fn corrupt_storage_ambiguous_json_and_invalid_threads_fail_closed() {
        for patch in [
            &b""[..], b"[]", b"{}x", b"{\"x\":\"\xff\"}", br#"{"version":"1"}"#,
            br#"{"version":1,"versi\u006fn":1}"#, br#"{"a":{"k":1,"k":2}}"#,
            br#"{"a":"\udc00"}"#, br#"{"a":"\ud800\u005a"}"#, br#"{"a":"\q"}"#,
            br#"{"a":01}"#, br#"{"a":-1e+}"#, br#"{"a":1.}"#, br#"{"a":[1,]}"#,
            br#"{"pinned":{}}"#, br#"{"drafts":[]}"#, br#"{"threads":{}}"#,
            br#"{"threads":[{"createdAt":1,"id":"x\n","messages":[],"title":"x"}]}"#,
            br#"{"threads":[{"createdAt":1,"id":"x","messages":[],"title":"x"},{"createdAt":2,"id":"\u0078","messages":[],"title":"y"}]}"#,
            br#"{"threads":[{"createdAt":1.0,"id":"x","messages":[],"title":""}]}"#,
            br#"{"threads":[{"createdAt":1,"id":1,"messages":[],"title":""}]}"#,
            br#"{"threads":[{"createdAt":1,"id":"x","messages":[],"title":"","revision":-1}]}"#,
        ] {
            assert_eq!(reconcile(None, patch, &mut [0; 4096]), Err(invalid), "{patch:?}");
        }
        for state in [
            &b""[..],
            b"{}",
            br#"{"version":1,"threads":[{}],"drafts":{},"pinned":[]}"#,
        ] {
            assert_eq!(reconcile(Some(state), b"{}", &mut [0; 4096]), Err(invalid));
        }
    }

    #[test]
    fn revision_exhaustion_cannot_publish_unreadable_state() {
        let current = br#"{"activeThreadId":"a","drafts":{},"pinned":[],"revision":9007199254740990,"threads":[{"createdAt":1,"id":"a","messages":[],"revision":1,"title":"A"}],"version":1}"#;
        expect(Some(current), b"{}", current);
        assert_eq!(
            reconcile(Some(current), br#"{"threads":[]}"#, &mut [0; 4096]),
            Err(limit)
        );
        let current = br#"{"activeThreadId":"a","drafts":{},"pinned":[],"revision":2,"threads":[{"createdAt":1,"id":"a","messages":[],"revision":9007199254740990,"title":"A"}],"version":1}"#;
        let patch = br#"{"threads":[{"createdAt":1,"id":"a","messages":[],"revision":9007199254740990,"title":"B"}]}"#;
        assert_eq!(reconcile(Some(current), patch, &mut [0; 4096]), Err(limit));
    }

    #[test]
    fn a_full_reply_fits_but_cannot_overrun_the_envelope() {
        let mut state = [b'x'; 3052];
        let prefix = br#"{"activeThreadId":null,"drafts":{},"pinned":[],"revision":0,"threads":[],"version":1,"x":""#;
        state[..prefix.len()].copy_from_slice(prefix);
        state[3049..3051].copy_from_slice(b"\"}");
        expect(Some(&state[..3051]), b"{}", &state[..3051]);
        state[3049..].copy_from_slice(b"x\"}");
        let mut out = [0xa5; 4096];
        assert_eq!(reconcile(Some(&state), b"{}", &mut out), Err(limit));
        assert!(out[3051..].iter().all(|&byte| byte == 0xa5));
        assert_eq!(reconcile(Some(&[0; 4097]), b"{}", &mut out), Err(limit));
        assert_eq!(reconcile(None, &[0; 3073], &mut out), Err(limit));
        assert_eq!(reconcile(None, &[b'['; 34], &mut out), Err(limit));
        let mut many = [b','; 2049];
        many[0] = b'[';
        for pair in many[1..].chunks_exact_mut(2) {
            pair[0] = b'0';
        }
        many[2048] = b']';
        assert_eq!(reconcile(None, &many, &mut out), Err(limit));
    }
}
