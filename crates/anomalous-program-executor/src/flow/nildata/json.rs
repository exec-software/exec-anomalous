//! Bounded JSON parsing for the pinned NILData request contract.

use core::cmp::Ordering;

use super::{diagnostic, failure, json_kind, node, none, span, work};
use crate::error;

pub(super) const maximum_depth: usize = 32;

#[derive(Clone, Copy)]
struct frame {
    owner: usize,
    tail: u16,
    pending: Option<u16>,
}

impl frame {
    const fn new(owner: usize) -> Self {
        Self {
            owner,
            tail: none,
            pending: None,
        }
    }
}

pub(super) struct parser<'a, 'w> {
    input: &'a mut [u8],
    nodes: &'a mut [node],
    budget: &'w mut work,
    position: usize,
    #[cfg(any(
        not(target_os = "none"),
        feature = "native_setup_completion",
        feature = "native_desktop_preferences"
    ))]
    document_start: usize,
    used: usize,
}

impl<'a, 'w> parser<'a, 'w> {
    pub(super) fn parse(
        input: &'a mut [u8],
        nodes: &'a mut [node],
        budget: &'w mut work,
    ) -> Result<(), failure> {
        budget.charge(input.len())?;
        core::str::from_utf8(input)
            .map_err(|_| failure::semantic(diagnostic::plain("JSON requires valid UTF-8")))?;
        // Scan forwards through the original source. Strings only overwrite
        // bytes already scanned, so byte offsets and other lexemes stay intact.
        budget.charge(input.len())?;
        Self {
            input,
            nodes,
            budget,
            position: 0,
            #[cfg(any(
                not(target_os = "none"),
                feature = "native_setup_completion",
                feature = "native_desktop_preferences"
            ))]
            document_start: 0,
            used: 0,
        }
        .document()
    }

    /// Parse a second disjoint document without invalidating existing nodes.
    /// Stored spans address the full scratch, while diagnostics stay relative
    /// to the individual JSON argument.
    #[cfg(any(
        not(target_os = "none"),
        feature = "native_setup_completion",
        feature = "native_desktop_preferences"
    ))]
    pub(super) fn parse_at(
        input: &'a mut [u8],
        document_start: usize,
        nodes: &'a mut [node],
        node_start: usize,
        budget: &'w mut work,
    ) -> Result<usize, failure> {
        let document = &input[document_start..];
        budget.charge(document.len())?;
        core::str::from_utf8(document)
            .map_err(|_| failure::semantic(diagnostic::plain("JSON requires valid UTF-8")))?;
        // Scan forwards through the original source. Strings only overwrite
        // bytes already scanned, so byte offsets and other lexemes stay intact.
        budget.charge(document.len())?;
        let mut parser = Self {
            input,
            nodes,
            budget,
            position: document_start,
            document_start,
            used: node_start,
        };
        parser.document()?;
        Ok(parser.used)
    }

    fn document(&mut self) -> Result<(), failure> {
        #[cfg(any(
            not(target_os = "none"),
            feature = "native_setup_completion",
            feature = "native_desktop_preferences"
        ))]
        let initial_node = self.used;
        #[cfg(all(
            target_os = "none",
            not(any(
                feature = "native_setup_completion",
                feature = "native_desktop_preferences"
            ))
        ))]
        let initial_node = 0;
        let mut stack = [frame::new(initial_node); maximum_depth + 1];
        let (_, container) = self.value()?;
        let mut depth = usize::from(container);
        while depth != 0 {
            let current = &mut stack[depth - 1];
            let object = self.nodes[current.owner].kind == json_kind::object;
            let closer = if object { b'}' } else { b']' };
            if let Some(child) = current.pending.take() {
                self.link(current, child, object)?;
                self.space();
                if self.consume(closer) {
                    depth -= 1;
                    continue;
                }
                if !self.consume(b',') {
                    return Err(self.at(if object {
                        "expected ',' or '}'"
                    } else {
                        "expected ',' or ']'"
                    }));
                }
            } else {
                self.space();
                if self.consume(closer) {
                    depth -= 1;
                    continue;
                }
            }
            let key = if object {
                self.space();
                let key = self.string()?;
                self.space();
                if !self.consume(b':') {
                    return Err(self.at("expected ':'"));
                }
                key
            } else {
                span::empty()
            };
            if depth > maximum_depth {
                return Err(self.at("JSON nesting exceeds 32 levels"));
            }
            let (child, container) = self.value()?;
            self.nodes[usize::from(child)].key = key;
            current.pending = Some(child);
            if container {
                stack[depth] = frame::new(usize::from(child));
                depth += 1;
            }
        }
        self.space();
        if self.position != self.input.len() {
            return Err(self.at("unexpected trailing JSON data"));
        }
        Ok(())
    }

    fn link(&mut self, current: &mut frame, child: u16, object: bool) -> Result<(), failure> {
        let (previous, next) = if object {
            let key = self.nodes[usize::from(child)].key;
            let mut previous = none;
            let mut next = self.nodes[current.owner].child;
            while next != none {
                let entry = self.nodes[usize::from(next)];
                let other = entry.key;
                self.budget
                    .charge(1 + (key.end - key.start).min(other.end - other.start))?;
                match key.bytes(self.input).cmp(other.bytes(self.input)) {
                    Ordering::Less => break,
                    Ordering::Equal => {
                        return Err(failure::semantic(diagnostic::duplicate(
                            key,
                            self.relative_position(),
                        )));
                    }
                    Ordering::Greater => {
                        previous = next;
                        next = entry.next;
                    }
                }
            }
            (previous, next)
        } else {
            let previous = current.tail;
            current.tail = child;
            (previous, none)
        };
        self.nodes[usize::from(child)].next = next;
        if previous == none {
            self.nodes[current.owner].child = child;
        } else {
            self.nodes[usize::from(previous)].next = child;
        }
        self.nodes[current.owner].count += 1;
        Ok(())
    }

    fn value(&mut self) -> Result<(u16, bool), failure> {
        self.space();
        let mut item = node::empty();
        let start = self.position;
        match self.peek() {
            Some(b'"') => {
                item.kind = json_kind::text;
                item.text = self.string()?;
            }
            Some(b'{' | b'[') => {
                item.kind = if self.take() == Some(b'{') {
                    json_kind::object
                } else {
                    json_kind::array
                };
            }
            _ => {
                item.kind = if self.consume_word(b"true") || self.consume_word(b"false") {
                    json_kind::boolean
                } else if self.consume_word(b"null") {
                    json_kind::null
                } else {
                    self.number()?
                };
                item.text = span {
                    start,
                    end: self.position,
                };
            }
        }
        let container = matches!(item.kind, json_kind::array | json_kind::object);
        let index = u16::try_from(self.used)
            .ok()
            .filter(|index| *index != none)
            .ok_or(failure::runtime(error::nildata_limit))?;
        self.budget.charge(1)?;
        let slot = self
            .nodes
            .get_mut(self.used)
            .ok_or(failure::runtime(error::nildata_limit))?;
        *slot = item;
        self.used += 1;
        Ok((index, container))
    }

    fn number(&mut self) -> Result<json_kind, failure> {
        self.consume(b'-');
        if !self.consume(b'0') {
            self.digits("expected JSON value")?;
        }
        let fraction = self.consume(b'.');
        if fraction {
            self.digits("missing decimal digits")?;
        }
        let exponent = self.consume(b'e') || self.consume(b'E');
        if exponent {
            if !self.consume(b'+') {
                self.consume(b'-');
            }
            self.digits("missing exponent digits")?;
        }
        Ok(if fraction || exponent {
            json_kind::decimal
        } else {
            json_kind::integer
        })
    }

    fn digits(&mut self, missing: &'static str) -> Result<(), failure> {
        let start = self.position;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.position += 1;
        }
        if self.position == start {
            return Err(self.at(missing));
        }
        Ok(())
    }

    fn string(&mut self) -> Result<span, failure> {
        if !self.consume(b'"') {
            return Err(self.at("expected JSON string"));
        }
        let start = self.position;
        let mut end = start;
        while let Some(byte) = self.take() {
            let byte = match byte {
                b'"' => return Ok(span { start, end }),
                0..=31 => return Err(self.at("unescaped control character")),
                b'\\' => match self.take() {
                    Some(byte @ (b'"' | b'\\' | b'/')) => byte,
                    Some(b'b') => 8,
                    Some(b'f') => 12,
                    Some(b'n') => b'\n',
                    Some(b'r') => b'\r',
                    Some(b't') => b'\t',
                    Some(b'u') => {
                        let scalar = self.unicode_escape()?;
                        let mut utf8 = [0; 4];
                        let encoded = scalar.encode_utf8(&mut utf8).as_bytes();
                        self.input[end..end + encoded.len()].copy_from_slice(encoded);
                        end += encoded.len();
                        continue;
                    }
                    Some(_) => return Err(self.at("invalid string escape")),
                    None => return Err(self.at("incomplete escape")),
                },
                byte => byte,
            };
            self.input[end] = byte;
            end += 1;
        }
        Err(self.at("unterminated JSON string"))
    }

    fn unicode_escape(&mut self) -> Result<char, failure> {
        let high = self.hex4()?;
        let scalar = match high {
            0xd800..=0xdbff => {
                if !self.consume(b'\\') || !self.consume(b'u') {
                    return Err(self.at("missing low surrogate"));
                }
                let low = self.hex4()?;
                if !(0xdc00..=0xdfff).contains(&low) {
                    return Err(self.at("invalid low surrogate"));
                }
                0x10000 + ((high - 0xd800) << 10) + low - 0xdc00
            }
            0xdc00..=0xdfff => return Err(self.at("unpaired low surrogate")),
            other => other,
        };
        char::from_u32(scalar).ok_or_else(|| self.at("invalid Unicode escape"))
    }

    fn hex4(&mut self) -> Result<u32, failure> {
        let mut value = 0;
        for _ in 0..4 {
            let digit = match self.take() {
                Some(byte @ b'0'..=b'9') => byte - b'0',
                Some(byte @ b'a'..=b'f') => byte - b'a' + 10,
                Some(byte @ b'A'..=b'F') => byte - b'A' + 10,
                Some(_) => return Err(self.at("invalid Unicode escape")),
                None => return Err(self.at("incomplete Unicode escape")),
            };
            value = value * 16 + u32::from(digit);
        }
        Ok(value)
    }

    fn space(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.position += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.input.get(self.position).copied()
    }

    fn take(&mut self) -> Option<u8> {
        let byte = self.peek()?;
        self.position += 1;
        Some(byte)
    }

    fn consume(&mut self, expected: u8) -> bool {
        if self.peek() == Some(expected) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn consume_word(&mut self, expected: &[u8]) -> bool {
        if self.input[self.position..].starts_with(expected) {
            self.position += expected.len();
            true
        } else {
            false
        }
    }

    fn at(&self, message: &'static str) -> failure {
        failure::semantic(diagnostic::offset(message, self.relative_position()))
    }

    #[inline(always)]
    fn relative_position(&self) -> usize {
        #[cfg(any(
            not(target_os = "none"),
            feature = "native_setup_completion",
            feature = "native_desktop_preferences"
        ))]
        {
            self.position - self.document_start
        }
        #[cfg(all(
            target_os = "none",
            not(any(
                feature = "native_setup_completion",
                feature = "native_desktop_preferences"
            ))
        ))]
        {
            self.position
        }
    }
}
