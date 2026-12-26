//! Immutable decoded text byte storage. Handles refer only to committed
//! bytes of this execution; locals/frames copy handles without copying owners.

use super::{error, maximum_text_bytes, value};
use crate::{decode_text, escaped_text};
#[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
use core::cmp::Ordering;

#[derive(Clone, Copy)]
pub(super) struct text_span {
    start: usize,
    length: usize,
}

impl text_span {
    #[cfg(any(not(target_os = "none"), feature = "native_setup"))]
    pub(super) fn new(start: usize, length: usize) -> Self {
        Self { start, length }
    }
}

// Most profiles retain the 64 KiB logical arena even in a baseline build.
// The larger physical storage is visible only during the scoped renderer run.
#[cfg(feature = "native_renderer_baseline")]
const renderer_text_bytes: usize = 512 * 1024;
#[cfg(feature = "native_renderer_baseline")]
pub(super) struct renderer_storage {
    bytes: [u8; renderer_text_bytes],
    limit: usize,
}

#[cfg(feature = "native_renderer_baseline")]
impl core::ops::Deref for renderer_storage {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.bytes[..self.limit]
    }
}

#[cfg(feature = "native_renderer_baseline")]
impl core::ops::DerefMut for renderer_storage {
    fn deref_mut(&mut self) -> &mut [u8] {
        &mut self.bytes[..self.limit]
    }
}

pub(super) struct text_arena {
    #[cfg(feature = "native_renderer_baseline")]
    pub(super) storage: renderer_storage,
    #[cfg(not(feature = "native_renderer_baseline"))]
    pub(super) storage: [u8; maximum_text_bytes],
    pub(super) used: usize,
}

impl text_arena {
    pub(super) const fn new() -> Self {
        Self {
            #[cfg(feature = "native_renderer_baseline")]
            storage: renderer_storage {
                bytes: [0; renderer_text_bytes],
                limit: maximum_text_bytes,
            },
            #[cfg(not(feature = "native_renderer_baseline"))]
            storage: [0; maximum_text_bytes],
            used: 0,
        }
    }

    #[cfg(feature = "native_renderer_baseline")]
    pub(super) fn enable_renderer_capacity(&mut self) {
        self.storage.limit = renderer_text_bytes;
    }

    pub(super) fn clear(&mut self) {
        self.storage.fill(0);
        #[cfg(feature = "native_renderer_baseline")]
        {
            self.storage.limit = maximum_text_bytes;
        }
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

    #[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
    pub(super) fn copy_bytes(&mut self, bytes: &[u8]) -> Result<text_span, error> {
        let start = self.used;
        let length = bytes.len();
        let end = start.checked_add(length).ok_or(error::text_limit)?;
        let available = self.storage.get_mut(start..end).ok_or(error::text_limit)?;
        available.copy_from_slice(bytes);
        self.used = end;
        Ok(text_span::new(start, length))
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
                literal_matches_bytes(literal, self.bytes(span)?)
            }
            _ => Err(error::invalid_state),
        }
    }

    /// The VM compares byte strings including embedded NUL and incomplete
    /// UTF-8. Decode borrowed literals lazily without charging the text arena.
    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    pub(super) fn desktop_order(
        &self,
        left: value<'_>,
        right: value<'_>,
    ) -> Result<Ordering, error> {
        match (left, right) {
            (value::computed_text(a), value::computed_text(b)) => {
                Ok(self.bytes(a)?.cmp(self.bytes(b)?))
            }
            (value::text(a), value::computed_text(b)) => compare_literal_bytes(a, self.bytes(b)?),
            (value::computed_text(a), value::text(b)) => {
                Ok(compare_literal_bytes(b, self.bytes(a)?)?.reverse())
            }
            (value::text(a), value::text(b)) => {
                // UTF-8 preserves scalar order for two decoded literals.
                let mut a = escaped_text::new(a);
                let mut b = escaped_text::new(b);
                loop {
                    let x = a.next().transpose()?;
                    let y = b.next().transpose()?;
                    if x != y || x.is_none() {
                        return Ok(x.cmp(&y));
                    }
                }
            }
            _ => Err(error::invalid_state),
        }
    }

    #[cfg(not(target_os = "none"))]
    pub(super) fn matches_bytes(&self, item: value<'_>, bytes: &[u8]) -> Result<bool, error> {
        match item {
            value::text(literal) => literal_matches_bytes(literal, bytes),
            value::computed_text(span) => Ok(self.bytes(span)? == bytes),
            _ => Err(error::invalid_state),
        }
    }

    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    pub(super) fn try_to_i64(&self, item: value<'_>) -> Result<Result<i64, &'static str>, error> {
        match item {
            value::text(literal) => parse_decimal(
                escaped_text::new(literal)
                    .map(|ch| ch.map(|ch| u8::try_from(ch).unwrap_or(u8::MAX))),
            ),
            value::computed_text(span) => parse_decimal(self.bytes(span)?.iter().copied().map(Ok)),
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
            value::computed_text(span) => Ok(self.bytes(span)?.len()),
            value::text(escaped) => {
                let mut length = 0usize;
                decode_text(escaped, |bytes| {
                    length = length.checked_add(bytes.len()).ok_or(error::text_limit)?;
                    Ok(())
                })?;
                Ok(length)
            }
            _ => Err(error::invalid_state),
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

    pub(super) fn byte(&mut self, number: i64) -> Result<text_span, error> {
        let start = self.used;
        let Ok(byte) = u8::try_from(number) else {
            return Ok(text_span { start, length: 0 });
        };
        *self.storage.get_mut(start).ok_or(error::text_limit)? = byte;
        self.used += 1;
        Ok(text_span { start, length: 1 })
    }

    // The desktop SDK's runtime helpers consume and return a single raw
    // byte. An empty input returns zero, and conversion keeps the low byte.
    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    pub(super) fn desktop_char_code(&self, item: value<'_>) -> Result<i64, error> {
        Ok(self.byte_at(item, 0)?.max(0))
    }

    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    pub(super) fn desktop_char_from_code(&mut self, number: i64) -> Result<text_span, error> {
        self.byte(number & 0xff)
    }

    #[cfg(not(target_os = "none"))]
    pub(super) fn scalar(&mut self, number: i64) -> Result<text_span, error> {
        // The authenticated caller already performs the SDK's signed i32 cast.
        let scalar = u32::try_from(number)
            .ok()
            .and_then(char::from_u32)
            .ok_or(error::scalar_conversion)?;
        let mut encoded = [0; 4];
        let bytes = scalar.encode_utf8(&mut encoded).as_bytes();
        let start = self.used;
        let end = start.checked_add(bytes.len()).ok_or(error::text_limit)?;
        self.storage
            .get_mut(start..end)
            .ok_or(error::text_limit)?
            .copy_from_slice(bytes);
        self.used = end;
        Ok(text_span {
            start,
            length: bytes.len(),
        })
    }

    pub(super) fn substring(
        &mut self,
        item: value<'_>,
        start: i64,
        length: i64,
    ) -> Result<text_span, error> {
        let available = self.length(item)?;
        // The pinned VM clamps signed byte bounds before taking the slice.
        // Clamp the length against the remaining bytes without adding i64s.
        let offset = usize::try_from(start.max(0))
            .unwrap_or(usize::MAX)
            .min(available);
        let length = usize::try_from(length.max(0))
            .unwrap_or(usize::MAX)
            .min(available - offset);
        match item {
            value::computed_text(span) => {
                // length() validated the full committed span. A subspan
                // aliases immutable bytes for the rest of this execution.
                Ok(text_span {
                    start: span.start + offset,
                    length,
                })
            }
            value::text(escaped) => {
                let start = self.used;
                let end = start
                    .checked_add(length)
                    .filter(|end| *end <= self.storage.len())
                    .ok_or(error::text_limit)?;
                if length > 0 {
                    let mut skip = offset;
                    let mut cursor = start;
                    let result = decode_text(escaped, |bytes| {
                        let skipped = skip.min(bytes.len());
                        skip -= skipped;
                        let bytes = &bytes[skipped..];
                        let count = bytes.len().min(end - cursor);
                        let next = cursor + count;
                        self.storage[cursor..next].copy_from_slice(&bytes[..count]);
                        cursor = next;
                        Ok(())
                    });
                    if result.is_err() || cursor != end {
                        self.storage[start..end].fill(0);
                        return Err(error::invalid_state);
                    }
                }
                self.used = end;
                Ok(text_span { start, length })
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
            #[cfg(not(target_os = "none"))]
            value::memory(_) => Err(error::invalid_state),
            value::computed_text(span) => {
                let length = self.bytes(span)?.len();
                let end = cursor.checked_add(length).ok_or(error::invalid_state)?;
                if end > self.storage.len() || *cursor < self.used {
                    return Err(error::invalid_state);
                }
                // The source is wholly inside committed storage; the destination
                // is wholly beyond it. A span cannot alias a pending allocation.
                let (committed, available) = self.storage.split_at_mut(self.used);
                available[*cursor - self.used..end - self.used]
                    .copy_from_slice(&committed[span.start..span.start + length]);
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

#[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
fn compare_literal_bytes(literal: &str, bytes: &[u8]) -> Result<Ordering, error> {
    let mut remaining = bytes.iter();
    for ch in escaped_text::new(literal) {
        for byte in ch?.encode_utf8(&mut [0; 4]).as_bytes() {
            let order = Some(byte).cmp(&remaining.next());
            if order != Ordering::Equal {
                return Ok(order);
            }
        }
    }
    Ok(0.cmp(&remaining.len()))
}

fn literal_matches_bytes(literal: &str, mut bytes: &[u8]) -> Result<bool, error> {
    for ch in escaped_text::new(literal) {
        let mut encoded = [0; 4];
        let Some(rest) = bytes.strip_prefix(ch?.encode_utf8(&mut encoded).as_bytes()) else {
            return Ok(false);
        };
        bytes = rest;
    }
    Ok(bytes.is_empty())
}

#[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
fn parse_decimal(
    mut bytes: impl Iterator<Item = Result<u8, error>>,
) -> Result<Result<i64, &'static str>, error> {
    let Some(first) = bytes.next().transpose()? else {
        return Ok(Err("convert.try_to_i64: value is empty"));
    };
    let negative = first == b'-';
    let first_digit = if matches!(first, b'+' | b'-') {
        let Some(digit) = bytes.next().transpose()? else {
            return Ok(Err("convert.try_to_i64: value has no digits"));
        };
        digit
    } else {
        first
    };
    let mut value = 0i64;
    for byte in core::iter::once(Ok(first_digit)).chain(bytes) {
        let byte = byte?;
        if !byte.is_ascii_digit() {
            return Ok(Err(
                "convert.try_to_i64: value contains a digit outside the requested base",
            ));
        }
        let digit = i64::from(byte - b'0');
        let digit = if negative { -digit } else { digit };
        // Accumulate negative inputs as negative values to preserve i64::MIN.
        // Stop at the first invalid digit or overflowing decimal prefix.
        let Some(next) = value
            .checked_mul(10)
            .and_then(|value| value.checked_add(digit))
        else {
            return Ok(Err("convert.try_to_i64: value is outside the i64 range"));
        };
        value = next;
    }
    Ok(Ok(value))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_os = "none"))]
    #[test]
    fn character_conversion_writes_complete_utf8_and_preserves_arena_on_refusal() {
        let mut arena = text_arena::new();
        for (number, expected) in [
            (0, b"\0".as_slice()),
            (0x7f, b"\x7f"),
            (0x80, b"\xc2\x80"),
            (0x7ff, b"\xdf\xbf"),
            (0x800, b"\xe0\xa0\x80"),
            (0xd7ff, b"\xed\x9f\xbf"),
            (0xe000, b"\xee\x80\x80"),
            (0x10000, b"\xf0\x90\x80\x80"),
            (0x10ffff, b"\xf4\x8f\xbf\xbf"),
        ] {
            let span = arena.scalar(number).unwrap();
            assert_eq!(arena.bytes(span), Ok(expected));
        }
        let used = arena.used;
        for invalid in [-1, 0xd800, 0xdfff, 0x110000, 0x1_0000_0041, i64::MAX] {
            assert!(matches!(
                arena.scalar(invalid),
                Err(error::scalar_conversion)
            ));
        }
        assert_eq!(arena.used, used);

        arena.used = maximum_text_bytes - 3;
        let octet = arena.byte(0xff).unwrap();
        assert!(matches!(arena.scalar(0x10ffff), Err(error::text_limit)));
        assert_eq!(arena.used, maximum_text_bytes - 2);
        assert_eq!(arena.bytes(octet), Ok(b"\xff".as_slice()));
        let letter = arena.scalar(0xe9).unwrap();
        assert_eq!(arena.bytes(letter), Ok(b"\xc3\xa9".as_slice()));
        assert_eq!(arena.used, maximum_text_bytes);
    }

    #[cfg(not(target_os = "none"))]
    #[test]
    fn desktop_order_decodes_literals_and_compares_raw_bytes_and_prefixes() {
        let mut arena = text_arena::new();
        let cases = [
            (value::text(""), b"".as_slice()),
            (value::text(r"\n"), b"\n"),
            (value::text("é"), "é".as_bytes()),
            (value::computed_text(arena.copy_bytes(b"a").unwrap()), b"a"),
            (
                value::computed_text(arena.copy_bytes(b"a\0x").unwrap()),
                b"a\0x",
            ),
            (
                value::computed_text(arena.copy_bytes(b"a\0y").unwrap()),
                b"a\0y",
            ),
            (
                value::computed_text(arena.copy_bytes(b"\xc3").unwrap()),
                b"\xc3",
            ),
            (
                value::computed_text(arena.copy_bytes(b"\xc3\xa9").unwrap()),
                b"\xc3\xa9",
            ),
            (
                value::computed_text(arena.copy_bytes(b"\xff").unwrap()),
                b"\xff",
            ),
        ];
        let before = arena.used;
        for (left, a) in cases {
            for (right, b) in cases {
                assert_eq!(arena.desktop_order(left, right), Ok(a.cmp(b)));
            }
        }
        assert_eq!(arena.used, before);
    }

    #[cfg(not(target_os = "none"))]
    #[test]
    fn desktop_char_helpers_follow_sdk_byte_semantics() {
        let mut arena = text_arena::new();
        assert_eq!(arena.desktop_char_code(value::text("")), Ok(0));
        assert_eq!(arena.desktop_char_code(value::text("é")), Ok(0xc3));
        assert_eq!(arena.desktop_char_code(value::text(r"\n")), Ok(10));
        for number in -256..=511 {
            let span = arena.desktop_char_from_code(number).unwrap();
            let byte = number as u8;
            assert_eq!(arena.bytes(span), Ok([byte].as_slice()));
            assert_eq!(
                arena.desktop_char_code(value::computed_text(span)),
                Ok(i64::from(byte))
            );
        }
        assert_eq!(arena.used, 768);
        arena.used = maximum_text_bytes;
        assert!(matches!(
            arena.desktop_char_from_code(256),
            Err(error::text_limit)
        ));
    }

    #[test]
    fn byte_preserves_every_octet_and_charges_only_valid_bytes() {
        let mut arena = text_arena::new();
        for byte in 0..=u8::MAX {
            let span = arena.byte(i64::from(byte)).unwrap();
            assert_eq!(arena.bytes(span), Ok(&[byte][..]));
        }
        for number in [i64::MIN, -1, 256, i64::MAX] {
            let span = arena.byte(number).unwrap();
            assert_eq!(arena.bytes(span), Ok(&[][..]));
        }
        assert_eq!(arena.used, 256);
    }

    #[test]
    fn byte_rejects_a_full_arena_without_changing_committed_bytes() {
        let mut arena = text_arena::new();
        arena.used = maximum_text_bytes - 1;
        let last = arena.byte(255).unwrap();
        assert!(matches!(arena.byte(0), Err(error::text_limit)));
        let empty = arena.byte(256).unwrap();
        assert_eq!(arena.bytes(empty), Ok(&[][..]));
        assert_eq!(arena.bytes(last), Ok(&[255][..]));
        assert_eq!(arena.used, maximum_text_bytes);
    }

    #[test]
    fn substring_preserves_raw_bytes_across_decoding_and_rejoining() {
        let mut arena = text_arena::new();
        let literal = value::text(r"\né🙂");
        let left = arena.substring(literal, 1, 1).unwrap();
        let right = arena.substring(literal, 2, i64::MAX).unwrap();
        assert_eq!(arena.bytes(left), Ok(&[0xc3][..]));
        assert_eq!(arena.bytes(right), Ok(&[0xa9, 0xf0, 0x9f, 0x99, 0x82][..]));
        assert_eq!(arena.byte_at(value::computed_text(right), 0), Ok(0xa9));
        assert_eq!(arena.byte_at(value::computed_text(right), 5), Ok(-1));
        assert_eq!(arena.length(value::computed_text(right)), Ok(5));
        assert_eq!(
            arena.equal(value::text("é"), value::computed_text(left)),
            Ok(false)
        );
        assert_eq!(
            arena.equal(value::computed_text(right), value::text("🙂")),
            Ok(false)
        );

        let joined = arena
            .concatenate(value::computed_text(left), value::computed_text(right))
            .unwrap();
        assert_eq!(
            arena.equal(value::computed_text(joined), value::text("é🙂")),
            Ok(true)
        );
        assert_eq!(arena.used, 12);
    }

    #[test]
    fn substring_clamps_signed_bounds_and_preflights_only_new_bytes() {
        let mut arena = text_arena::new();
        let literal = value::text(r"a\né");
        let original = arena.substring(literal, i64::MIN, i64::MAX).unwrap();
        assert_eq!(arena.bytes(original), Ok("a\né".as_bytes()));
        for (start, length) in [(0, i64::MIN), (4, i64::MAX), (i64::MAX, 1)] {
            let empty = arena.substring(literal, start, length).unwrap();
            assert_eq!(arena.bytes(empty), Ok(&[][..]));
        }
        assert_eq!(arena.used, 4);

        arena.used = maximum_text_bytes - 1;
        assert!(matches!(
            arena.substring(literal, 2, 2),
            Err(error::text_limit)
        ));
        assert_eq!(arena.used, maximum_text_bytes - 1);
        assert_eq!(arena.storage[arena.used], 0);
        let final_byte = arena.substring(literal, 3, 1).unwrap();
        assert_eq!(arena.bytes(final_byte), Ok(&[0xa9][..]));
        let alias = arena
            .substring(value::computed_text(original), 3, i64::MAX)
            .unwrap();
        assert_eq!(
            arena.equal(
                value::computed_text(alias),
                value::computed_text(final_byte)
            ),
            Ok(true)
        );
        assert_eq!(arena.used, maximum_text_bytes);
    }
}
