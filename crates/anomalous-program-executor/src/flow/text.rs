//! Immutable decoded computed-text storage. Handles refer only to committed
//! bytes of this execution; locals/frames copy handles without copying owners.

use super::{error, maximum_text_bytes, value};
use crate::{decode_text, escaped_text};

#[derive(Clone, Copy)]
pub(super) struct text_span {
    start: usize,
    length: usize,
}

pub(super) struct text_arena {
    pub(super) storage: [u8; maximum_text_bytes],
    pub(super) used: usize,
}

impl text_arena {
    pub(super) const fn new() -> Self {
        Self {
            storage: [0; maximum_text_bytes],
            used: 0,
        }
    }

    pub(super) fn clear(&mut self) {
        self.storage.fill(0);
        self.used = 0;
    }

    pub(super) fn bytes(&self, span: text_span) -> Result<&[u8], error> {
        let end = span
            .start
            .checked_add(span.length)
            .ok_or(error::invalid_state)?;
        self.storage
            .get(..self.used)
            .and_then(|bytes| bytes.get(span.start..end))
            .ok_or(error::invalid_state)
    }

    pub(super) fn equal(&self, left: value<'_>, right: value<'_>) -> Result<bool, error> {
        match (left, right) {
            (value::text(left), value::text(right)) => {
                equal_decoded(escaped_text::new(left), escaped_text::new(right))
            }
            (value::computed_text(left), value::computed_text(right)) => {
                Ok(self.bytes(left)? == self.bytes(right)?)
            }
            (value::text(literal), value::computed_text(span))
            | (value::computed_text(span), value::text(literal)) => {
                let decoded =
                    core::str::from_utf8(self.bytes(span)?).map_err(|_| error::invalid_state)?;
                equal_decoded(escaped_text::new(literal), decoded.chars().map(Ok))
            }
            _ => Err(error::invalid_state),
        }
    }

    pub(super) fn integer(&mut self, number: i64) -> Result<text_span, error> {
        // Signed decimal needs at most 20 ASCII bytes. unsigned_abs preserves
        // i64::MIN without overflowing or using floating-point conversion.
        let negative = number < 0;
        let mut magnitude = number.unsigned_abs();
        let mut decimal = [0u8; 20];
        let mut cursor = decimal.len();
        loop {
            cursor -= 1;
            decimal[cursor] = b'0' + (magnitude % 10) as u8;
            magnitude /= 10;
            if magnitude == 0 {
                break;
            }
        }
        if negative {
            cursor -= 1;
            decimal[cursor] = b'-';
        }
        let length = decimal.len() - cursor;
        let start = self.used;
        let end = start.checked_add(length).ok_or(error::text_limit)?;
        if end > self.storage.len() {
            return Err(error::text_limit);
        }
        // Only complete, capacity-checked decoded bytes become visible.
        self.storage[start..end].copy_from_slice(&decimal[cursor..]);
        self.used = end;
        Ok(text_span { start, length })
    }

    pub(super) fn length(&self, item: value<'_>) -> Result<usize, error> {
        match item {
            value::integer(_)
            | value::boolean(_)
            | value::byte(_)
            | value::float(_)
            | value::array(_)
            | value::function(_)
            | value::record(_)
            | value::enumeration(_) => Err(error::invalid_state),
            value::computed_text(span) => Ok(self.bytes(span)?.len()),
            value::text(escaped) => {
                let mut length = 0usize;
                decode_text(escaped, |bytes| {
                    length = length.checked_add(bytes.len()).ok_or(error::text_limit)?;
                    Ok(())
                })?;
                Ok(length)
            }
        }
    }

    pub(super) fn byte_at(&self, item: value<'_>, index: i64) -> Result<i64, error> {
        let index = usize::try_from(index).ok();
        match item {
            value::computed_text(span) => {
                let bytes = self.bytes(span)?;
                Ok(index
                    .and_then(|index| bytes.get(index).copied())
                    .map_or(-1, i64::from))
            }
            value::text(escaped) => {
                let Some(mut index) = index else {
                    return Ok(-1);
                };
                let mut encoded = [0; 4];
                for ch in escaped_text::new(escaped) {
                    let bytes = ch?.encode_utf8(&mut encoded).as_bytes();
                    if let Some(&byte) = bytes.get(index) {
                        return Ok(i64::from(byte));
                    }
                    index -= bytes.len();
                }
                Ok(-1)
            }
            _ => Err(error::invalid_state),
        }
    }

    fn copy(&mut self, item: value<'_>, cursor: &mut usize) -> Result<(), error> {
        match item {
            value::integer(_)
            | value::boolean(_)
            | value::byte(_)
            | value::float(_)
            | value::array(_)
            | value::function(_)
            | value::record(_)
            | value::enumeration(_) => Err(error::invalid_state),
            value::computed_text(span) => {
                let length = self.bytes(span)?.len();
                let end = cursor.checked_add(length).ok_or(error::invalid_state)?;
                if end > self.storage.len() || *cursor < self.used {
                    return Err(error::invalid_state);
                }
                // The source is wholly inside committed storage; the destination
                // is wholly beyond it. A span cannot alias a pending allocation.
                self.storage
                    .copy_within(span.start..span.start + length, *cursor);
                *cursor = end;
                Ok(())
            }
            value::text(escaped) => decode_text(escaped, |bytes| {
                let end = cursor
                    .checked_add(bytes.len())
                    .ok_or(error::invalid_state)?;
                self.storage
                    .get_mut(*cursor..end)
                    .ok_or(error::invalid_state)?
                    .copy_from_slice(bytes);
                *cursor = end;
                Ok(())
            }),
        }
    }

    pub(super) fn concatenate(
        &mut self,
        left: value<'_>,
        right: value<'_>,
    ) -> Result<text_span, error> {
        // Measure both complete decoded operands and preflight capacity before
        // touching storage. Integer coercion is outside this language profile.
        let length = self
            .length(left)?
            .checked_add(self.length(right)?)
            .ok_or(error::text_limit)?;
        let start = self.used;
        let end = start.checked_add(length).ok_or(error::text_limit)?;
        if end > self.storage.len() {
            return Err(error::text_limit);
        }
        let mut cursor = start;
        let result = self
            .copy(left, &mut cursor)
            .and_then(|()| self.copy(right, &mut cursor));
        if let Err(failure) = result {
            self.storage[start..end].fill(0);
            return Err(failure);
        }
        if cursor != end {
            self.storage[start..end].fill(0);
            return Err(error::invalid_state);
        }
        self.used = end;
        Ok(text_span { start, length })
    }
}

fn equal_decoded(
    mut left: impl Iterator<Item = Result<char, error>>,
    mut right: impl Iterator<Item = Result<char, error>>,
) -> Result<bool, error> {
    loop {
        let left = left.next().transpose()?;
        let right = right.next().transpose()?;
        if left != right {
            return Ok(false);
        }
        if left.is_none() {
            return Ok(true);
        }
    }
}
