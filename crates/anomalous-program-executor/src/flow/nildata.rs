//! Bounded implementation of selected NILData JSON operations. Scratch is
//! run-local and replies occupy ordinary execution arenas.

use super::{
    array_arena, array_handle, error, kind, maximum_text_bytes, text_arena, text_span, value,
};
use crate::escaped_text;

mod json;

const maximum_nodes: usize = 1024;
const maximum_work: usize = 1_048_576;
const maximum_diagnostic_bytes: usize = 4096;
const none: u16 = u16::MAX;

#[derive(Clone, Copy)]
struct span {
    start: usize,
    end: usize,
}

impl span {
    const fn empty() -> Self {
        Self { start: 0, end: 0 }
    }

    fn bytes(self, input: &[u8]) -> &[u8] {
        &input[self.start..self.end]
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum json_kind {
    null,
    boolean,
    integer,
    decimal,
    text,
    array,
    object,
}

impl json_kind {
    fn name(self) -> &'static [u8] {
        match self {
            Self::null => b"null",
            Self::boolean => b"boolean",
            Self::integer => b"integer",
            Self::decimal => b"decimal",
            Self::text => b"text",
            Self::array => b"array",
            Self::object => b"object",
        }
    }
}

#[derive(Clone, Copy)]
struct node {
    kind: json_kind,
    text: span,
    key: span,
    child: u16,
    next: u16,
    count: usize,
}

impl node {
    const fn empty() -> Self {
        Self {
            kind: json_kind::null,
            text: span::empty(),
            key: span::empty(),
            child: none,
            next: none,
            count: 0,
        }
    }
}

#[derive(Clone, Copy)]
enum diagnostic {
    plain(&'static str),
    offset(&'static str, usize),
    duplicate(span, usize),
    missing(span),
}

#[derive(Clone, Copy)]
enum failure {
    runtime(error),
    semantic(diagnostic),
}

impl From<error> for failure {
    fn from(error: error) -> Self {
        Self::runtime(error)
    }
}

impl From<diagnostic> for failure {
    fn from(diagnostic: diagnostic) -> Self {
        Self::semantic(diagnostic)
    }
}

struct work(usize);

impl work {
    fn charge(&mut self, amount: usize) -> Result<(), failure> {
        self.0 = self.0.checked_sub(amount).ok_or(error::nildata_limit)?;
        Ok(())
    }
}

enum reply {
    literal(&'static [u8]),
    canonical(u16),
    decoded(span),
    #[cfg(any(
        not(target_os = "none"),
        feature = "native_setup_completion",
        feature = "native_desktop_preferences"
    ))]
    quoted(span),
    size(usize),
}

pub(super) struct arguments<'a> {
    pub(super) operation: value<'a>,
    pub(super) source: value<'a>,
    pub(super) argument: value<'a>,
    pub(super) index: i64,
    pub(super) boolean: bool,
    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    pub(super) desktop: bool,
    #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
    pub(super) sidebar: bool,
    #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
    pub(super) conversation: bool,
}

pub(super) struct workspace {
    #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
    conversation_save: bool,
    input: [u8; maximum_text_bytes],
    nodes: [node; maximum_nodes],
    budget: work,
}

impl workspace {
    pub(super) const fn new() -> Self {
        Self {
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
            conversation_save: false,
            input: [0; maximum_text_bytes],
            nodes: [node::empty(); maximum_nodes],
            budget: work(maximum_work),
        }
    }

    pub(super) fn clear(&mut self) {
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
        {
            self.conversation_save = false;
        }
        self.input.fill(0);
        self.nodes.fill(node::empty());
        self.budget = work(maximum_work);
    }

    #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
    pub(super) fn enable_conversation_save(&mut self) {
        self.conversation_save = true;
        self.budget = work(16 * maximum_work);
    }

    pub(super) fn request<'a>(
        &mut self,
        arguments: arguments<'a>,
        text: &mut text_arena,
        arrays: &mut array_arena<'a>,
        #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))] completion: bool,
    ) -> Result<array_handle, error> {
        let result = self.read_reply(
            arguments,
            text,
            #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
            completion,
        );
        let start = text.used;
        let mut writer = writer {
            output: &mut text.storage[start..],
            used: 0,
            budget: &mut self.budget,
        };
        let cells = match result {
            Ok(reply) => writer
                .reply(reply, &self.input, &self.nodes)
                .map(|()| false),
            Err(failure::semantic(diagnostic)) => {
                writer.diagnostic(diagnostic, &self.input).map(|()| true)
            }
            Err(failure::runtime(failure)) => return Err(failure),
        }
        .and_then(|failed| {
            let message = if writer.used == 0 {
                value::text("")
            } else {
                value::computed_text(text_span::new(start, writer.used))
            };
            let empty = value::text("");
            arrays.allocate(
                &if failed {
                    [message, empty]
                } else {
                    [empty, message]
                },
                kind::text,
            )
        });
        match cells {
            Ok(handle) => {
                text.used += writer.used;
                Ok(handle)
            }
            Err(failure) => {
                writer.output[..writer.used].fill(0);
                Err(failure)
            }
        }
    }

    fn read_reply(
        &mut self,
        arguments: arguments<'_>,
        text: &text_arena,
        #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))] completion: bool,
    ) -> Result<reply, failure> {
        let mut end = 0;
        let source = self.stage(text, arguments.source, &mut end)?;
        let operation = self.stage(text, arguments.operation, &mut end)?;
        let argument = self.stage(text, arguments.argument, &mut end)?;
        self.budget.charge(end + 1)?;
        if self.input[..end].contains(&0) {
            return Err(diagnostic::plain(
                "runtime input contains raw NUL; encode it as a JSON Unicode escape",
            )
            .into());
        }
        #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
        let structured_content = completion;
        #[cfg(all(
            target_os = "none",
            not(feature = "native_setup_completion"),
            feature = "native_desktop_preferences"
        ))]
        let structured_content = false;
        #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
        let structured_content = structured_content || arguments.desktop;
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
        let structured_content = structured_content || self.conversation_save;
        #[cfg(any(
            not(target_os = "none"),
            feature = "native_setup_completion",
            feature = "native_desktop_preferences"
        ))]
        let serialized_text = structured_content;
        #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
        let serialized_text = serialized_text || arguments.sidebar;
        #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
        let numeric_text = arguments.desktop;
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
        let numeric_text = numeric_text || self.conversation_save;
        #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
        let numeric_text = numeric_text || arguments.sidebar;
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
        if arguments.conversation {
            // Loading reads the snapshot as a whole. The release constructs
            // an integer fallback for revision, but never edits the document.
            match operation.bytes(&self.input) {
                b"integer" => return self.construct(argument, false),
                b"from_json" | b"to_json" | b"number" | b"kind" | b"null" | b"get" | b"has" => {}
                _ => return Err(error::nildata_operation.into()),
            }
        }
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
        let numeric_text = numeric_text || arguments.conversation;
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
        let serialized_text = serialized_text || arguments.conversation;
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
        if self.conversation_save {
            match operation.bytes(&self.input) {
                b"integer" => return self.construct(argument, false),
                b"object" => return Ok(reply::literal(b"{}")),
                b"array" => return Ok(reply::literal(b"[]")),
                b"append" => return self.append_element(source, argument),
                b"from_json" | b"to_json" | b"number" | b"kind" | b"null" | b"get" | b"has"
                | b"text" | b"size" | b"at" | b"string" | b"set" | b"erase_key" => {}
                _ => return Err(error::nildata_operation.into()),
            }
        }
        match operation.bytes(&self.input) {
            b"null" => return Ok(reply::literal(b"null")),
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            b"object" if arguments.desktop => return Ok(reply::literal(b"{}")),
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            b"array" if arguments.desktop => return Ok(reply::literal(b"[]")),
            #[cfg(any(
                not(target_os = "none"),
                feature = "native_setup_completion",
                feature = "native_desktop_preferences"
            ))]
            b"string" if serialized_text => {
                require(
                    core::str::from_utf8(argument.bytes(&self.input)).is_ok(),
                    "JSON requires valid UTF-8",
                )?;
                return Ok(reply::quoted(argument));
            }
            #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
            b"integer" | b"flag" if completion => {
                return self.construct(argument, operation.bytes(&self.input) == b"flag");
            }
            #[cfg(any(
                not(target_os = "none"),
                feature = "native_setup_completion",
                feature = "native_desktop_preferences"
            ))]
            b"set" if structured_content => return self.set_member(source, argument),
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            b"append" if arguments.desktop => return self.append_element(source, argument),
            b"load"
            | b"legacy"
            | b"import_legacy_compiler"
            | b"legacy_compiler"
            | b"object"
            | b"array"
            | b"string"
            | b"integer"
            | b"decimal"
            | b"flag" => return Err(error::nildata_operation.into()),
            _ => {}
        }
        // Keeping JSON first makes the parser's locations relative to the
        // actual source. In-place decoding cannot overwrite operation or key.
        json::parser::parse(
            &mut self.input[..source.end],
            &mut self.nodes,
            &mut self.budget,
        )?;
        let root = self.nodes[0];
        match operation.bytes(&self.input) {
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
            b"erase_key" if self.conversation_save => {
                require(root.kind == json_kind::object, "expected object")?;
                require(
                    core::str::from_utf8(argument.bytes(&self.input)).is_ok(),
                    "JSON requires valid UTF-8",
                )?;
                let removed = self.find_member(root, argument)?;
                if removed != none {
                    let next = self.nodes[usize::from(removed)].next;
                    if root.child == removed {
                        self.nodes[0].child = next;
                    } else {
                        let mut previous = root.child;
                        while self.nodes[usize::from(previous)].next != removed {
                            self.budget.charge(1)?;
                            previous = self.nodes[usize::from(previous)].next;
                        }
                        self.nodes[usize::from(previous)].next = next;
                    }
                    self.nodes[0].count -= 1;
                }
                Ok(reply::canonical(0))
            }
            b"from_json" => Ok(reply::canonical(0)),
            #[cfg(any(
                not(target_os = "none"),
                feature = "native_setup_completion",
                feature = "native_desktop_preferences"
            ))]
            b"to_json" if serialized_text => Ok(reply::canonical(0)),
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            b"number" if numeric_text => {
                require(
                    matches!(root.kind, json_kind::integer | json_kind::decimal),
                    "expected number",
                )?;
                Ok(reply::decoded(root.text))
            }
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            b"key" if arguments.desktop => self.object_key(root, arguments.index),
            b"kind" => Ok(reply::literal(root.kind.name())),
            b"boolean" if arguments.boolean => {
                require(root.kind == json_kind::boolean, "expected boolean")?;
                Ok(reply::decoded(root.text))
            }
            b"text" => {
                require(root.kind == json_kind::text, "expected text")?;
                require(
                    !root.text.bytes(&self.input).contains(&0),
                    "text containing NUL cannot be extracted; use its JSON representation",
                )?;
                Ok(reply::decoded(root.text))
            }
            b"size" => {
                require(
                    matches!(root.kind, json_kind::array | json_kind::object),
                    "expected array or object",
                )?;
                Ok(reply::size(root.count))
            }
            b"get" | b"has" => {
                require(root.kind == json_kind::object, "expected object")?;
                let key = argument.bytes(&self.input);
                require(
                    core::str::from_utf8(key).is_ok(),
                    "JSON requires valid UTF-8",
                )?;
                let found = self.find_member(root, argument)?;
                if operation.bytes(&self.input) == b"has" {
                    Ok(reply::literal(if found == none {
                        b"false"
                    } else {
                        b"true"
                    }))
                } else if found == none {
                    Err(diagnostic::missing(argument).into())
                } else {
                    Ok(reply::canonical(found))
                }
            }
            b"at" => {
                require(root.kind == json_kind::array, "expected array")?;
                let index = usize::try_from(arguments.index).unwrap_or(usize::MAX);
                require(index < root.count, "array index out of range")?;
                self.budget.charge(index)?;
                let mut next = root.child;
                for _ in 0..index {
                    next = self.nodes[usize::from(next)].next;
                }
                Ok(reply::canonical(next))
            }
            b"to_json" | b"dump" | b"number" | b"boolean" | b"erase_key" | b"replace"
            | b"erase_at" | b"key" | b"set" | b"append" => Err(error::nildata_operation.into()),
            _ => Err(diagnostic::plain("unknown NILData operation").into()),
        }
    }

    #[cfg(any(
        not(target_os = "none"),
        feature = "native_setup_completion",
        feature = "native_conversation_preferences"
    ))]
    fn construct(&mut self, argument: span, flag: bool) -> Result<reply, failure> {
        json::parser::parse_at(
            &mut self.input[..argument.end],
            argument.start,
            &mut self.nodes,
            0,
            &mut self.budget,
        )?;
        let parsed = self.nodes[0];
        let exact = parsed.text.start == argument.start && parsed.text.end == argument.end;
        if flag {
            require(parsed.kind == json_kind::boolean, "expected true or false")?;
            require(exact, "boolean constructor requires exactly true or false")?;
        } else {
            require(
                matches!(parsed.kind, json_kind::integer | json_kind::decimal),
                "expected JSON number",
            )?;
            require(
                parsed.kind == json_kind::integer,
                "integer cannot contain a fraction or exponent",
            )?;
            require(exact, "number constructor requires one exact number lexeme")?;
        }
        Ok(reply::canonical(0))
    }

    #[cfg(any(
        not(target_os = "none"),
        feature = "native_setup_completion",
        feature = "native_desktop_preferences"
    ))]
    fn set_member(&mut self, source: span, argument: span) -> Result<reply, failure> {
        let node_count = json::parser::parse_at(
            &mut self.input[..source.end],
            0,
            &mut self.nodes,
            0,
            &mut self.budget,
        )?;
        let root = self.nodes[0];
        require(root.kind == json_kind::object, "expected object")?;
        json::parser::parse_at(
            &mut self.input[..argument.end],
            argument.start,
            &mut self.nodes,
            node_count,
            &mut self.budget,
        )?;
        let pair = self.nodes[node_count];
        require(pair.kind == json_kind::array, "expected [key, value] pair")?;
        require(pair.count == 2, "set requires [key, value]")?;
        let key = self.nodes[usize::from(pair.child)];
        require(key.kind == json_kind::text, "expected text member name")?;
        let value = key.next;
        let key_bytes = key.text.bytes(&self.input);
        let mut before = none;
        let mut next = root.child;
        let mut inserted = true;
        while next != none {
            let item = self.nodes[usize::from(next)];
            let candidate = item.key.bytes(&self.input);
            self.budget
                .charge(candidate.len().min(key_bytes.len()) + 1)?;
            match candidate.cmp(key_bytes) {
                core::cmp::Ordering::Less => {
                    before = next;
                    next = item.next;
                }
                core::cmp::Ordering::Equal => {
                    next = item.next;
                    inserted = false;
                    break;
                }
                core::cmp::Ordering::Greater => break,
            }
        }
        self.nodes[0].count += usize::from(inserted);
        self.nodes[usize::from(value)].key = key.text;
        self.nodes[usize::from(value)].next = next;
        if before == none {
            self.nodes[0].child = value;
        } else {
            self.nodes[usize::from(before)].next = value;
        }
        Ok(reply::canonical(0))
    }

    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    fn object_key(&mut self, root: node, index: i64) -> Result<reply, failure> {
        require(root.kind == json_kind::object, "expected object")?;
        let index = usize::try_from(index).unwrap_or(usize::MAX);
        require(index < root.count, "object key index out of range")?;
        self.budget.charge(index)?;
        let mut next = root.child;
        for _ in 0..index {
            next = self.nodes[usize::from(next)].next;
        }
        let key = self.nodes[usize::from(next)].key;
        require(
            !key.bytes(&self.input).contains(&0),
            "text containing NUL cannot be extracted; use its JSON representation",
        )?;
        Ok(reply::decoded(key))
    }

    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    fn append_element(&mut self, source: span, argument: span) -> Result<reply, failure> {
        let node_count = json::parser::parse_at(
            &mut self.input[..source.end],
            0,
            &mut self.nodes,
            0,
            &mut self.budget,
        )?;
        let root = self.nodes[0];
        require(root.kind == json_kind::array, "expected array")?;
        json::parser::parse_at(
            &mut self.input[..argument.end],
            argument.start,
            &mut self.nodes,
            node_count,
            &mut self.budget,
        )?;
        let element = node_count as u16;
        self.check_append_depth(element)?;
        let mut tail = root.child;
        if tail == none {
            self.nodes[0].child = element;
        } else {
            loop {
                self.budget.charge(1)?;
                let next = self.nodes[usize::from(tail)].next;
                if next == none {
                    break;
                }
                tail = next;
            }
            self.nodes[usize::from(tail)].next = element;
        }
        self.nodes[0].count += 1;
        Ok(reply::canonical(0))
    }

    /// The argument was parsed as a complete document. Attaching it to the
    /// array adds one level, so reject that extra level before serialization.
    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    fn check_append_depth(&mut self, mut next: u16) -> Result<(), failure> {
        let mut siblings = [none; json::maximum_depth];
        let mut depth = 0;
        loop {
            if next == none {
                if depth == 0 {
                    return Ok(());
                }
                depth -= 1;
                next = siblings[depth];
                continue;
            }
            self.budget.charge(1)?;
            require(
                depth < json::maximum_depth,
                "NILData nesting exceeds 32 levels",
            )?;
            let item = self.nodes[usize::from(next)];
            if item.child == none {
                next = item.next;
            } else {
                siblings[depth] = item.next;
                depth += 1;
                next = item.child;
            }
        }
    }

    fn stage(
        &mut self,
        text: &text_arena,
        item: value<'_>,
        end: &mut usize,
    ) -> Result<span, failure> {
        let start = *end;
        let mut append = |bytes: &[u8]| -> Result<(), failure> {
            let next = end.checked_add(bytes.len()).ok_or(error::nildata_limit)?;
            self.input
                .get_mut(*end..next)
                .ok_or(error::nildata_limit)?
                .copy_from_slice(bytes);
            *end = next;
            Ok(())
        };
        match item {
            value::text(literal) => {
                for ch in escaped_text::new(literal) {
                    append(ch?.encode_utf8(&mut [0; 4]).as_bytes())?;
                }
            }
            value::computed_text(span) => append(text.bytes(span)?)?,
            _ => return Err(error::invalid_state.into()),
        }
        Ok(span { start, end: *end })
    }

    fn find_member(&mut self, root: node, argument: span) -> Result<u16, failure> {
        let key = argument.bytes(&self.input);
        let mut next = root.child;
        while next != none {
            let item = self.nodes[usize::from(next)];
            let candidate = item.key.bytes(&self.input);
            self.budget.charge(candidate.len().min(key.len()) + 1)?;
            match candidate.cmp(key) {
                core::cmp::Ordering::Less => next = item.next,
                core::cmp::Ordering::Equal => return Ok(next),
                core::cmp::Ordering::Greater => break,
            }
        }
        Ok(none)
    }
}

fn require(condition: bool, message: &'static str) -> Result<(), failure> {
    if condition {
        Ok(())
    } else {
        Err(diagnostic::plain(message).into())
    }
}

struct writer<'a> {
    output: &'a mut [u8],
    used: usize,
    budget: &'a mut work,
}

impl writer<'_> {
    fn append(&mut self, bytes: &[u8]) -> Result<(), error> {
        self.budget
            .charge(bytes.len())
            .map_err(|_| error::nildata_limit)?;
        let end = self
            .used
            .checked_add(bytes.len())
            .ok_or(error::text_limit)?;
        self.output
            .get_mut(self.used..end)
            .ok_or(error::text_limit)?
            .copy_from_slice(bytes);
        self.used = end;
        Ok(())
    }

    fn quote(&mut self, bytes: &[u8]) -> Result<(), error> {
        self.append(b"\"")?;
        for &byte in bytes {
            self.append(quote_byte(byte, &mut [0; 6]))?;
        }
        self.append(b"\"")
    }

    fn reply(&mut self, reply: reply, input: &[u8], nodes: &[node]) -> Result<(), error> {
        match reply {
            reply::literal(bytes) => self.append(bytes),
            reply::decoded(span) => self.append(span.bytes(input)),
            #[cfg(any(
                not(target_os = "none"),
                feature = "native_setup_completion",
                feature = "native_desktop_preferences"
            ))]
            reply::quoted(span) => self.quote(span.bytes(input)),
            reply::size(number) => self.append(decimal(number, &mut [0; 20])),
            reply::canonical(index) => self.canonical(index, input, nodes),
        }
    }

    fn canonical(&mut self, index: u16, input: &[u8], nodes: &[node]) -> Result<(), error> {
        #[derive(Clone, Copy)]
        struct frame {
            next: u16,
            object: bool,
            comma: bool,
        }
        // A depth-32 empty container is valid, so the root plus all 32
        // descendants may each require a serialization frame.
        let mut frames = [frame {
            next: none,
            object: false,
            comma: false,
        }; 33];
        let mut depth = 0;
        let mut next = index;
        loop {
            let item = nodes[usize::from(next)];
            match item.kind {
                json_kind::null => self.append(b"null")?,
                json_kind::boolean | json_kind::integer | json_kind::decimal => {
                    self.append(item.text.bytes(input))?;
                }
                json_kind::text => self.quote(item.text.bytes(input))?,
                json_kind::array | json_kind::object => {
                    let object = item.kind == json_kind::object;
                    self.append(if object { b"{" } else { b"[" })?;
                    frames[depth] = frame {
                        next: item.child,
                        object,
                        comma: false,
                    };
                    depth += 1;
                }
            }
            loop {
                if depth == 0 {
                    return Ok(());
                }
                let parent = &mut frames[depth - 1];
                if parent.next == none {
                    self.append(if parent.object { b"}" } else { b"]" })?;
                    depth -= 1;
                    continue;
                }
                if parent.comma {
                    self.append(b",")?;
                }
                next = parent.next;
                let child = &nodes[usize::from(next)];
                parent.next = child.next;
                parent.comma = true;
                if parent.object {
                    self.quote(child.key.bytes(input))?;
                    self.append(b":")?;
                }
                break;
            }
        }
    }

    fn diagnostic(&mut self, diagnostic: diagnostic, input: &[u8]) -> Result<(), error> {
        match diagnostic {
            diagnostic::plain(message) => self.append(message.as_bytes())?,
            diagnostic::offset(message, position) => {
                self.append(message.as_bytes())?;
                self.append(b" at JSON byte ")?;
                self.append(decimal(position, &mut [0; 20]))?;
            }
            diagnostic::duplicate(key, position) => {
                self.append(b"duplicate JSON field: ")?;
                let key = key.bytes(input);
                if let Some(end) = key.iter().position(|byte| *byte == 0) {
                    // The SDK treats the exception message as a C string
                    // before escaping diagnostic controls.
                    self.safe_diagnostic(&key[..end])?;
                } else {
                    self.safe_diagnostic(key)?;
                    self.safe_diagnostic(b" at JSON byte ")?;
                    self.safe_diagnostic(decimal(position, &mut [0; 20]))?;
                }
            }
            diagnostic::missing(key) => {
                self.append(b"missing object member \"")?;
                for &byte in key.bytes(input) {
                    if self.used > maximum_diagnostic_bytes {
                        break;
                    }
                    self.safe_diagnostic(quote_byte(byte, &mut [0; 6]))?;
                }
                self.safe_diagnostic(b"\"")?;
            }
        }
        if let Err(error) = core::str::from_utf8(&self.output[..self.used]) {
            self.output[error.valid_up_to()..self.used].fill(0);
            self.used = error.valid_up_to();
        }
        Ok(())
    }

    fn safe_diagnostic(&mut self, bytes: &[u8]) -> Result<(), error> {
        for &byte in bytes {
            if self.used > maximum_diagnostic_bytes {
                break;
            }
            if byte < 32 || byte == 127 {
                self.append(&unicode_escape(byte))?;
            } else {
                self.append(&[byte])?;
            }
        }
        Ok(())
    }
}

fn decimal(mut number: usize, digits: &mut [u8; 20]) -> &[u8] {
    let mut at = digits.len();
    loop {
        at -= 1;
        digits[at] = b'0' + (number % 10) as u8;
        number /= 10;
        if number == 0 {
            return &digits[at..];
        }
    }
}

fn unicode_escape(byte: u8) -> [u8; 6] {
    let hex = b"0123456789abcdef";
    [
        b'\\',
        b'u',
        b'0',
        b'0',
        hex[usize::from(byte >> 4)],
        hex[usize::from(byte & 15)],
    ]
}

fn quote_byte(byte: u8, output: &mut [u8; 6]) -> &[u8] {
    match byte {
        b'"' | b'\\' => {
            output[..2].copy_from_slice(&[b'\\', byte]);
            &output[..2]
        }
        0..=31 => {
            *output = unicode_escape(byte);
            output
        }
        _ => {
            output[0] = byte;
            &output[..1]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow::maximum_arrays;

    #[test]
    fn refused_reply_leaves_committed_text_and_arrays_intact() {
        let mut requests = workspace::new();
        let mut text = text_arena::new();
        let mut arrays = array_arena::new();
        let request = || arguments {
            operation: value::text("from_json"),
            source: value::text(r#"["abc"]"#),
            argument: value::text(""),
            index: 0,
            boolean: false,
            #[cfg(not(target_os = "none"))]
            desktop: false,
            #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
            sidebar: false,
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
            conversation: false,
        };

        text.used = maximum_text_bytes - 2;
        text.storage[text.used - 1] = 42;
        assert!(matches!(
            requests.request(request(), &mut text, &mut arrays, false),
            Err(error::text_limit)
        ));
        assert_eq!(text.used, maximum_text_bytes - 2);
        assert_eq!(text.storage[text.used - 1..], [42, 0, 0]);
        assert!(arrays.is_clear());

        text.clear();
        let first = arrays.allocate(&[value::text("keep")], kind::text).unwrap();
        for _ in 1..maximum_arrays {
            arrays.allocate(&[], kind::text).unwrap();
        }
        assert!(matches!(
            requests.request(request(), &mut text, &mut arrays, false),
            Err(error::array_limit)
        ));
        assert_eq!(text.used, 0);
        assert!(text.storage.iter().all(|byte| *byte == 0));
        assert!(matches!(arrays.get(first, 0), Ok(value::text("keep"))));
    }

    #[test]
    fn request_work_exhaustion_is_cumulative_and_resets_with_the_run() {
        let mut requests = workspace::new();
        let mut text = text_arena::new();
        let mut arrays = array_arena::new();
        let source_bytes = 16_384;
        text.storage[..source_bytes].fill(b'a');
        text.storage[0] = b'"';
        text.storage[source_bytes - 1] = b'"';
        text.used = source_bytes;
        let request = || arguments {
            operation: value::text("kind"),
            source: value::computed_text(text_span::new(0, source_bytes)),
            argument: value::text(""),
            index: 0,
            boolean: false,
            #[cfg(not(target_os = "none"))]
            desktop: false,
            #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
            sidebar: false,
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
            conversation: false,
        };
        let first = requests
            .request(request(), &mut text, &mut arrays, false)
            .unwrap();
        for _ in 1..21 {
            requests
                .request(request(), &mut text, &mut arrays, false)
                .unwrap();
        }
        assert!(matches!(
            requests.request(request(), &mut text, &mut arrays, false),
            Err(error::nildata_limit)
        ));
        assert_eq!(text.used, source_bytes + 21 * b"text".len());
        assert!(matches!(
            arrays.get(first, 1),
            Ok(value::computed_text(span)) if text.bytes(span) == Ok(&b"text"[..])
        ));

        requests.clear();
        assert_eq!(requests.budget.0, maximum_work);
        assert!(requests.input.iter().all(|byte| *byte == 0));
        assert!(requests.nodes.iter().all(|node| node.child == none));
        requests
            .request(request(), &mut text, &mut arrays, false)
            .unwrap();
    }

    #[test]
    fn boolean_replies_require_the_setup_profile() {
        let mut requests = workspace::new();
        let mut text = text_arena::new();
        let mut arrays = array_arena::new();
        let request = |source, boolean| arguments {
            operation: value::text("boolean"),
            source: value::text(source),
            argument: value::text(""),
            index: 0,
            boolean,
            #[cfg(not(target_os = "none"))]
            desktop: false,
            #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
            sidebar: false,
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
            conversation: false,
        };

        assert!(matches!(
            requests.request(request("true", false), &mut text, &mut arrays, false),
            Err(error::nildata_operation)
        ));
        assert!(arrays.is_clear());
        assert_eq!(text.used, 0);

        for (source, expected) in [(" true ", b"true".as_slice()), ("false", b"false")] {
            let reply = requests
                .request(request(source, true), &mut text, &mut arrays, false)
                .unwrap();
            assert!(matches!(arrays.get(reply, 0), Ok(value::text(""))));
            assert!(matches!(
                arrays.get(reply, 1),
                Ok(value::computed_text(span)) if text.bytes(span) == Ok(expected)
            ));
        }

        let reply = requests
            .request(request(r#"\"true\""#, true), &mut text, &mut arrays, false)
            .unwrap();
        assert!(matches!(
            arrays.get(reply, 0),
            Ok(value::computed_text(span)) if text.bytes(span) == Ok(&b"expected boolean"[..])
        ));
        assert!(matches!(arrays.get(reply, 1), Ok(value::text(""))));
    }

    #[cfg(not(target_os = "none"))]
    fn desktop_arguments<'a>(
        operation: &'a str,
        source: &'a str,
        argument: &'a str,
        index: i64,
    ) -> arguments<'a> {
        arguments {
            operation: value::text(operation),
            source: value::text(source),
            argument: value::text(argument),
            index,
            boolean: false,
            desktop: true,
            sidebar: false,
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
            conversation: false,
        }
    }

    #[cfg(not(target_os = "none"))]
    fn assert_reply(
        arrays: &array_arena,
        text: &text_arena,
        reply: array_handle,
        expected_error: &str,
        expected_reply: &str,
    ) {
        for (index, expected) in [expected_error, expected_reply].into_iter().enumerate() {
            match arrays.get(reply, index as i64).unwrap() {
                value::text("") => assert_eq!(expected, ""),
                value::computed_text(span) => assert_eq!(text.bytes(span), Ok(expected.as_bytes())),
                _ => panic!("invalid NILData reply"),
            }
        }
    }

    #[test]
    fn conversation_save_removes_only_the_requested_key_and_resets_access() {
        let mut requests = workspace::new();
        let mut text = text_arena::new();
        let mut arrays = array_arena::new();
        let erase = |key| arguments {
            desktop: false,
            ..desktop_arguments("erase_key", r#"{\"z\":3,\"middle\":[2],\"a\":1}"#, key, 0)
        };
        requests.enable_conversation_save();
        for (key, expected) in [
            ("a", r#"{"middle":[2],"z":3}"#),
            ("middle", r#"{"a":1,"z":3}"#),
            ("z", r#"{"a":1,"middle":[2]}"#),
            ("absent", r#"{"a":1,"middle":[2],"z":3}"#),
        ] {
            let reply = requests
                .request(erase(key), &mut text, &mut arrays, false)
                .unwrap();
            assert_reply(&arrays, &text, reply, "", expected);
        }
        requests.clear();
        assert!(matches!(
            requests.request(erase("a"), &mut text, &mut arrays, false),
            Err(error::nildata_operation)
        ));
    }

    #[cfg(not(target_os = "none"))]
    #[test]
    fn sidebar_quotes_and_serializes_with_read_only_nildata_operations() {
        let mut requests = workspace::new();
        let mut text = text_arena::new();
        let mut arrays = array_arena::new();
        for (operation, source, argument, expected) in [
            ("string", "", r#"é\t\"x\""#, r#""é\u0009\"x\"""#),
            (
                "to_json",
                r#"{"z":null,"a":2e+02}"#,
                "",
                r#"{"a":2e+02,"z":null}"#,
            ),
            ("number", " -1.2300E+4 ", "", "-1.2300E+4"),
        ] {
            let request = arguments {
                desktop: false,
                sidebar: true,
                ..desktop_arguments(operation, source, argument, 0)
            };
            let reply = requests
                .request(request, &mut text, &mut arrays, false)
                .unwrap();
            assert_reply(&arrays, &text, reply, "", expected);
        }
        for operation in ["array", "object", "set", "append", "key", "integer", "flag"] {
            let request = arguments {
                desktop: false,
                sidebar: true,
                ..desktop_arguments(operation, "{}", "", 0)
            };
            assert!(matches!(
                requests.request(request, &mut text, &mut arrays, false),
                Err(error::nildata_operation)
            ));
        }
    }

    #[cfg(not(target_os = "none"))]
    #[test]
    fn conversation_uses_only_snapshot_operations_and_exact_revision_numbers() {
        let mut requests = workspace::new();
        let mut text = text_arena::new();
        let mut arrays = array_arena::new();
        let request = |operation, source, argument| arguments {
            desktop: false,
            conversation: true,
            ..desktop_arguments(operation, source, argument, 0)
        };
        for (operation, source, argument, message, expected) in [
            ("from_json", " { } ", "", "", "{}"),
            ("to_json", r#"{"z":1,"a":[]}"#, "", "", r#"{"a":[],"z":1}"#),
            ("integer", "", "0", "", "0"),
            (
                "integer",
                "",
                "1.0",
                "integer cannot contain a fraction or exponent",
                "",
            ),
            ("number", "9007199254740990", "", "", "9007199254740990"),
            ("null", "", "", "", "null"),
            ("kind", "[]", "", "", "array"),
            ("has", "{}", "revision", "", "false"),
            ("get", r#"{"revision":0}"#, "revision", "", "0"),
        ] {
            let reply = requests
                .request(
                    request(operation, source, argument),
                    &mut text,
                    &mut arrays,
                    false,
                )
                .unwrap();
            assert_reply(&arrays, &text, reply, message, expected);
        }
        for operation in [
            "set",
            "append",
            "object",
            "array",
            "flag",
            "string",
            "key",
            "at",
            "size",
            "boolean",
            "text",
            "erase_key",
            "load",
        ] {
            assert!(
                matches!(
                    requests.request(request(operation, "{}", ""), &mut text, &mut arrays, false),
                    Err(error::nildata_operation)
                ),
                "{operation}"
            );
        }
    }

    #[cfg(not(target_os = "none"))]
    #[test]
    fn desktop_operations_preserve_sdk_values_and_diagnostics() {
        let mut requests = workspace::new();
        let mut text = text_arena::new();
        let mut arrays = array_arena::new();
        for (operation, source, argument, index, expected_error, expected_reply) in [
            ("object", "not JSON", "[invalid", 0, "", "{}"),
            ("array", "not JSON", "[invalid", 0, "", "[]"),
            ("number", " -1.2300E+4 ", "", 0, "", "-1.2300E+4"),
            ("number", " true ", "", 0, "expected number", ""),
            ("key", r#"{"z":false,"a":5,"é":null}"#, "", 0, "", "a"),
            ("key", r#"{"z":false,"a":5,"é":null}"#, "", 2, "", "é"),
            (
                "key",
                r#"{"a":1}"#,
                "",
                -1,
                "object key index out of range",
                "",
            ),
            (
                "key",
                r#"{"a":1}"#,
                "",
                1,
                "object key index out of range",
                "",
            ),
            ("key", "[]", "", 0, "expected object", ""),
            (
                "key",
                r#"{"\\u0000":1}"#,
                "",
                0,
                "text containing NUL cannot be extracted; use its JSON representation",
                "",
            ),
            ("append", "[]", "null", 0, "", "[null]"),
            (
                "append",
                r#"[1.00, "a"]"#,
                r#"{"z":true,"a":[2]}"#,
                0,
                "",
                r#"[1.00,"a",{"a":[2],"z":true}]"#,
            ),
            ("append", "{}", "[invalid", 0, "expected array", ""),
            (
                "append",
                "[]",
                "[1,]",
                0,
                "expected JSON value at JSON byte 3",
                "",
            ),
            (
                "set",
                r#"{"a":1,"z":0}"#,
                r#"["z",[ "x" ]]"#,
                0,
                "",
                r#"{"a":1,"z":["x"]}"#,
            ),
            (
                "to_json",
                r#"{"z":null,"a":2e+02}"#,
                "",
                0,
                "",
                r#"{"a":2e+02,"z":null}"#,
            ),
        ] {
            let reply = requests
                .request(
                    desktop_arguments(operation, source, argument, index),
                    &mut text,
                    &mut arrays,
                    false,
                )
                .unwrap();
            assert_reply(&arrays, &text, reply, expected_error, expected_reply);
        }
        for operation in [
            "object", "array", "number", "key", "append", "string", "set", "to_json",
        ] {
            let request = arguments {
                desktop: false,
                ..desktop_arguments(operation, "{}", "", 0)
            };
            assert!(matches!(
                requests.request(request, &mut text, &mut arrays, false),
                Err(error::nildata_operation)
            ));
        }
        for operation in ["integer", "flag", "decimal"] {
            assert!(matches!(
                requests.request(
                    desktop_arguments(operation, "", "1", 0),
                    &mut text,
                    &mut arrays,
                    false
                ),
                Err(error::nildata_operation)
            ));
        }
    }

    #[cfg(not(target_os = "none"))]
    #[test]
    fn desktop_append_bounds_nodes_and_added_nesting() {
        let mut requests = workspace::new();
        let mut text = text_arena::new();
        let width = json::maximum_depth + 1;
        let mut nested = [b']'; 2 * (json::maximum_depth + 1)];
        nested[..width].fill(b'[');
        let parsed_at_limit = core::str::from_utf8(&nested).unwrap();
        let nesting_limit = &parsed_at_limit[1..parsed_at_limit.len() - 1];
        let mut arrays = array_arena::new();
        let reply = requests
            .request(
                desktop_arguments("append", "[]", nesting_limit, 0),
                &mut text,
                &mut arrays,
                false,
            )
            .unwrap();
        assert_reply(&arrays, &text, reply, "", parsed_at_limit);
        let reply = requests
            .request(
                desktop_arguments("append", "[]", parsed_at_limit, 0),
                &mut text,
                &mut arrays,
                false,
            )
            .unwrap();
        assert_reply(
            &arrays,
            &text,
            reply,
            "NILData nesting exceeds 32 levels",
            "",
        );

        let mut wide = [b'0'; 2 * maximum_nodes - 1];
        wide[0] = b'[';
        wide[wide.len() - 1] = b']';
        for separator in wide[2..2 * maximum_nodes - 2].iter_mut().step_by(2) {
            *separator = b',';
        }
        let oversized = core::str::from_utf8(&wide).unwrap();
        let mut arrays = array_arena::new();
        let used = text.used;
        assert!(matches!(
            requests.request(
                desktop_arguments("append", oversized, "null", 0),
                &mut text,
                &mut arrays,
                false
            ),
            Err(error::nildata_limit)
        ));
        assert_eq!(text.used, used);
        assert!(arrays.is_clear());
    }

    #[test]
    fn completion_preserves_constructor_lexemes_and_ordered_object_members() {
        let mut requests = workspace::new();
        let mut text = text_arena::new();
        let mut arrays = array_arena::new();
        for (operation, source, argument, error_text, expected) in [
            ("integer", "invalid", "-0", "", "-0"),
            (
                "integer",
                "invalid",
                "1.00",
                "integer cannot contain a fraction or exponent",
                "",
            ),
            (
                "integer",
                "",
                " 42",
                "number constructor requires one exact number lexeme",
                "",
            ),
            ("flag", "invalid", "false", "", "false"),
            (
                "flag",
                "invalid",
                " true ",
                "boolean constructor requires exactly true or false",
                "",
            ),
            ("string", "invalid", "café\n", "", r#""café\u000a""#),
            (
                "set",
                r#"{"z":true,"a":{"old":1}}"#,
                r#"["a",{"new":[1,null]}]"#,
                "",
                r#"{"a":{"new":[1,null]},"z":true}"#,
            ),
            (
                "set",
                r#"{"z":true,"a":1}"#,
                r#"["m",false]"#,
                "",
                r#"{"a":1,"m":false,"z":true}"#,
            ),
            ("set", "{}", "[1]", "set requires [key, value]", ""),
            (
                "set",
                "{}",
                r#"["a",]"#,
                "expected JSON value at JSON byte 5",
                "",
            ),
            (
                "to_json",
                r#" {"z":true, "a": [ 1.00 ]} "#,
                "",
                "",
                r#"{"a":[1.00],"z":true}"#,
            ),
        ] {
            let request = || arguments {
                operation: value::text(operation),
                source: value::text(source),
                argument: value::text(argument),
                index: 0,
                boolean: true,
                #[cfg(not(target_os = "none"))]
                desktop: false,
                #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
                sidebar: false,
                #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
                conversation: false,
            };
            let reply = requests
                .request(request(), &mut text, &mut arrays, true)
                .unwrap();
            for (index, expected) in [error_text, expected].into_iter().enumerate() {
                let item = arrays.get(reply, index as i64).unwrap();
                match item {
                    value::text("") => assert_eq!(expected, ""),
                    value::computed_text(span) => {
                        assert_eq!(text.bytes(span), Ok(expected.as_bytes()))
                    }
                    _ => panic!("invalid NILData response"),
                }
            }
        }
        for operation in ["integer", "flag", "string", "set", "to_json"] {
            assert!(matches!(
                requests.request(
                    arguments {
                        operation: value::text(operation),
                        source: value::text("{}"),
                        argument: value::text(""),
                        index: 0,
                        boolean: true,
                        #[cfg(not(target_os = "none"))]
                        desktop: false,
                        #[cfg(any(
                            not(target_os = "none"),
                            feature = "native_sidebar_preferences"
                        ))]
                        sidebar: false,
                        #[cfg(any(
                            not(target_os = "none"),
                            feature = "native_conversation_preferences"
                        ))]
                        conversation: false,
                    },
                    &mut text,
                    &mut arrays,
                    false,
                ),
                Err(error::nildata_operation)
            ));
        }
    }
}
