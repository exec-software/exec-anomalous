//! Bounded host inspection and explicit executable admission for binary NIL v3.
//! Inspection reports descriptive data. Executable admission derives a witness
//! from the smaller, versioned execution profile.

use core::fmt;

use crate::binary_framing::{cursor, framing, section, version};
use crate::{error, identifier, sha256, unsigned};

mod admission;
mod instructions;

/// Profile-28 v3 admission with byte-preserving substring.
pub mod byte_substring;

/// Profile-29 v3 admission with the bounded SSE event Option.
pub mod event_option;

/// Profile-25 v3 admission with immutable integer and text arrays.
pub mod immutable_arrays;

/// Profile-23 v3 admission with bounded integer-to-text interop.
pub mod integer_text;

/// Profile-31 v3 admission with the bounded SSE process-line Result.
pub mod sse_process_line;

/// Profile-32 v3 admission with the bounded SSE event batch Result.
pub mod sse_feed;

/// Profile-33 v3 admission for the SSE batch Result helpers.
pub mod sse_batch_helpers;

/// Profile-34 v3 admission for the SSE stream conditions.
pub mod accept_stream_conditions;

/// Profile-35 v3 admission for the nominal chat event array field.
pub mod chat_event_arrays;

/// Profile-36 v3 admission for the nominal chat packet Result.
pub mod chat_packet_results;

/// Profile-37 v3 admission for the bounded NILData request intrinsic.
pub mod nildata_request;

/// Profile-38 v3 admission for the retained chat JSON decoder.
pub mod chat_json_decoder;

/// Profile-39 v3 admission for the composed JSON and SSE pipeline.
pub mod genuine_json_sse;

/// Profile-40 v3 admission for a caller-granted monotonic clock read.
pub mod monotonic_clock;

/// Profile-26 v3 admission with bounded text-array append.
pub mod text_array_append;

/// Profile-24 v3 admission with read-only text byte operations.
pub mod text_bytes;

/// Profile-30 v3 admission with bounded text-byte construction.
pub mod text_from_byte;

/// Profile-27 v3 admission with typed record fields.
pub mod typed_record_fields;

pub use admission::{admit, derivation_profile, encode, maximum_decoded_bytes};

#[cfg(test)]
mod tests;

pub const maximum_inspection_bytes: usize = 3 * 1024 * 1024;
const maximum_functions: usize = 2048;
const maximum_instructions: usize = 131_072;
const maximum_types: usize = 1024;
const maximum_members: usize = 256;
const maximum_constants: usize = 4096;
const maximum_parameters: usize = 64;
const maximum_operands: usize = 64;
const maximum_annotations: usize = 64;
const maximum_metadata_bytes: usize = 4096;
const maximum_type_depth: usize = 32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum type_kind {
    structure,
    enumeration,
}

/// Receives borrowed records in wire order within each section. Operands are
/// valid for the current callback. Rows are provisional until inspection returns
/// success, so callers should defer publishing a report until then.
pub trait observer<'a> {
    fn structure(&mut self, _name: &'a str) {}
    fn field(&mut self, _structure: &'a str, _name: &'a str, _kind: &'a str) {}
    fn enumeration(&mut self, _name: &'a str) {}
    fn variant(&mut self, _enumeration: &'a str, _name: &'a str, _payload: &'a str) {}
    fn type_annotation(&mut self, _kind: type_kind, _owner: &'a str, _annotation: &'a str) {}
    fn function(&mut self, _name: &'a str) {}
    fn function_annotation(&mut self, _function: &'a str, _annotation: &'a str) {}
    fn instruction(
        &mut self,
        _function: &'a str,
        _index: u32,
        _opcode: &'a str,
        _operands: &[&'a str],
        _line: u32,
    ) {
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct summary<'a> {
    pub module: &'a str,
    pub functions: u32,
    pub instructions: u32,
    pub constants: u32,
    pub structs: u32,
    pub fields: u32,
    pub enums: u32,
    pub variants: u32,
    pub type_annotations: u32,
    pub function_annotations: u32,
    pub ai_context_annotations: u32,
    pub tests: u32,
    pub annotates_types: bool,
    pub identity: [u8; 32],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct inspection_error {
    pub section: &'static str,
    /// Bytes consumed within the indicated section before refusal.
    pub offset: usize,
    pub reason: error,
}

impl fmt::Display for inspection_error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "NIL v3 {} at byte {} ({})",
            self.section,
            self.offset,
            self.reason.as_str()
        )
    }
}

impl core::error::Error for inspection_error {}

/// Inspect the exact edition with a caller-selected limit up to 3 MiB.
/// The reader keeps bounded name tables and visits one instruction at a time.
/// The returned SHA-256 identifies the original edition bytes.
pub fn inspect<'a>(
    edition: &'a [u8],
    max_bytes: usize,
    observer: &mut impl observer<'a>,
) -> Result<summary<'a>, inspection_error> {
    let header_error = |reason| inspection_error {
        section: "header",
        offset: 0,
        reason,
    };
    if !(1..=maximum_inspection_bytes).contains(&max_bytes) {
        return Err(header_error(error::limit));
    }
    let framed = framing::parse(edition, max_bytes).map_err(header_error)?;
    if framed.version != version::v3 {
        return Err(header_error(error::version));
    }
    let mut report = summary {
        annotates_types: framed.annotates_types,
        ..summary::default()
    };
    read_section(&framed, section::module, "module", |rows| {
        report.module = metadata(rows)?;
        let count = bounded_count(rows, maximum_functions)?;
        for _ in 0..count {
            metadata(rows)?;
        }
        report.tests = count as u32;
        Ok(())
    })?;
    read_section(&framed, section::symbols, "symbols", |rows| {
        if rows.u32()? != 0 {
            return Err(error::unsupported);
        }
        Ok(())
    })?;
    read_section(&framed, section::constants, "constants", |rows| {
        report.constants = read_constants(rows)?;
        Ok(())
    })?;
    read_section(&framed, section::types, "types", |rows| {
        read_types(rows, &mut report, observer)
    })?;
    read_section(&framed, section::functions, "functions", |rows| {
        read_functions(rows, &mut report, observer)
    })?;
    report.identity = sha256(edition);
    Ok(report)
}

fn read_section<'a>(
    framed: &framing<'a>,
    id: section,
    name: &'static str,
    read: impl FnOnce(&mut cursor<'a>) -> Result<(), error>,
) -> Result<(), inspection_error> {
    let located = |offset, reason| inspection_error {
        section: name,
        offset,
        reason,
    };
    let mut rows = framed.section(id).map_err(|reason| located(0, reason))?;
    let result = read(&mut rows);
    let offset = rows.position();
    result
        .and_then(|()| rows.finish())
        .map_err(|reason| located(offset, reason))
}

fn bounded_count(rows: &mut cursor<'_>, limit: usize) -> Result<usize, error> {
    let count = usize::try_from(rows.u32()?).map_err(|_| error::limit)?;
    if count > limit {
        return Err(error::limit);
    }
    Ok(count)
}

fn spelling(value: &str) -> Result<(), error> {
    if value.len() > maximum_metadata_bytes {
        return Err(error::limit);
    }
    if value.chars().any(char::is_control) {
        return Err(error::syntax);
    }
    Ok(())
}

fn metadata<'a>(rows: &mut cursor<'a>) -> Result<&'a str, error> {
    let value = rows.string()?;
    spelling(value)?;
    if value.trim().is_empty() {
        return Err(error::syntax);
    }
    Ok(value)
}

fn annotation<'a>(rows: &mut cursor<'a>) -> Result<&'a str, error> {
    let value = metadata(rows)?;
    if !value.strip_prefix('@').is_some_and(|body| !body.is_empty()) {
        return Err(error::syntax);
    }
    Ok(value)
}

fn type_spelling(value: &str) -> Result<(), error> {
    spelling(value)?;
    if value.trim().is_empty() || value.trim_end().ends_with("->") {
        return Err(error::syntax);
    }
    let mut expected = [0; maximum_type_depth];
    let mut depth = 0;
    let mut previous = 0;
    for byte in value.bytes() {
        let close = match byte {
            b'(' => Some(b')'),
            b'[' => Some(b']'),
            b'<' => Some(b'>'),
            _ => None,
        };
        if let Some(close) = close {
            *expected.get_mut(depth).ok_or(error::limit)? = close;
            depth += 1;
        } else if matches!(byte, b')' | b']' | b'>') && !(byte == b'>' && previous == b'-') {
            depth = depth.checked_sub(1).ok_or(error::syntax)?;
            if expected[depth] != byte {
                return Err(error::syntax);
            }
        }
        previous = byte;
    }
    if depth != 0 {
        return Err(error::syntax);
    }
    Ok(())
}

fn unique(values: &mut [&str]) -> Result<(), error> {
    values.sort_unstable();
    if values.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err(error::syntax);
    }
    Ok(())
}

fn read_constants(rows: &mut cursor<'_>) -> Result<u32, error> {
    let count = bounded_count(rows, maximum_constants)?;
    let mut names = [""; maximum_constants];
    for name in &mut names[..count] {
        *name = metadata(rows)?;
        // Constant payloads are opaque NIL byte strings in this inventory.
        let length = bounded_count(rows, maximum_inspection_bytes)?;
        rows.take(length)?;
    }
    unique(&mut names[..count])?;
    Ok(count as u32)
}

fn tuple_element<'a>(remaining: &mut Option<&'a str>) -> Result<&'a str, error> {
    let elements = remaining.take().ok_or(error::syntax)?;
    let mut depth = 0usize;
    let mut previous = 0;
    for (index, byte) in elements.bytes().enumerate() {
        match byte {
            b'(' | b'[' | b'<' => depth += 1,
            b')' | b']' | b'>' if !(byte == b'>' && previous == b'-') => {
                depth = depth.checked_sub(1).ok_or(error::syntax)?;
            }
            b',' if depth == 0 => {
                *remaining = Some(&elements[index + 1..]);
                return Ok(elements[..index].trim());
            }
            _ => {}
        }
        previous = byte;
    }
    if depth != 0 {
        return Err(error::syntax);
    }
    Ok(elements.trim())
}

fn read_types<'a>(
    rows: &mut cursor<'a>,
    report: &mut summary<'a>,
    observer: &mut impl observer<'a>,
) -> Result<(), error> {
    #[derive(Clone, Copy)]
    struct declaration<'a> {
        name: &'a str,
        kind: type_kind,
        wire: &'a [u8],
    }

    let mut definitions = [declaration {
        name: "",
        kind: type_kind::structure,
        wire: &[],
    }; maximum_types];
    let mut count = 0;
    for kind in [type_kind::structure, type_kind::enumeration] {
        let declarations = bounded_count(rows, maximum_types - count)?;
        for definition in &mut definitions[count..count + declarations] {
            let start = rows.position();
            let name = metadata(rows)?;
            type_spelling(name)?;
            let tuple = kind == type_kind::structure && name.starts_with("tuple<");
            let mut tuple_elements = if tuple {
                Some(
                    name.strip_prefix("tuple<")
                        .and_then(|elements| elements.strip_suffix('>'))
                        .ok_or(error::syntax)?,
                )
            } else {
                None
            };
            let members = bounded_count(rows, maximum_members)?;
            match kind {
                type_kind::structure => {
                    report.structs += 1;
                    report.fields += members as u32;
                    observer.structure(name);
                }
                type_kind::enumeration => {
                    report.enums += 1;
                    report.variants += members as u32;
                    observer.enumeration(name);
                }
            }
            let mut member_names = [""; maximum_members];
            for (index, member) in member_names[..members].iter_mut().enumerate() {
                *member = rows.string()?;
                if tuple {
                    if unsigned(member)? != index || (member.len() > 1 && member.starts_with('0')) {
                        return Err(error::syntax);
                    }
                } else {
                    identifier(member)?;
                }
                let member_type = rows.string()?;
                if kind == type_kind::structure || !member_type.is_empty() {
                    type_spelling(member_type)?;
                }
                // The compiler emits the tuple name's ordered element types
                // into the field table without changing their spellings.
                if tuple && tuple_element(&mut tuple_elements)? != member_type {
                    return Err(error::syntax);
                }
                match kind {
                    type_kind::structure => observer.field(name, member, member_type),
                    type_kind::enumeration => observer.variant(name, member, member_type),
                }
            }
            unique(&mut member_names[..members])?;
            let mut tuple_annotation = false;
            if report.annotates_types {
                let annotations = bounded_count(rows, maximum_annotations)?;
                report.type_annotations += annotations as u32;
                for _ in 0..annotations {
                    let value = annotation(rows)?;
                    if value == "@nil_tuple" && core::mem::replace(&mut tuple_annotation, true) {
                        return Err(error::syntax);
                    }
                    observer.type_annotation(kind, name, value);
                }
            }
            if tuple != tuple_annotation || tuple_elements.is_some() {
                return Err(error::syntax);
            }
            *definition = declaration {
                name,
                kind,
                wire: rows.consumed_since(start)?,
            };
        }
        count += declarations;
    }
    let definitions = &mut definitions[..count];
    definitions.sort_unstable_by_key(|definition| definition.name);
    for pair in definitions.windows(2) {
        let left = &pair[0];
        let right = &pair[1];
        if left.name == right.name
            && (left.kind != type_kind::enumeration
                || left.kind != right.kind
                || left.wire != right.wire)
        {
            return Err(error::syntax);
        }
    }
    Ok(())
}

fn line(rows: &mut cursor<'_>) -> Result<u32, error> {
    let value = rows.u32()?;
    if value > i32::MAX as u32 {
        return Err(error::syntax);
    }
    Ok(value)
}

fn read_signature(rows: &mut cursor<'_>) -> Result<(), error> {
    let count = bounded_count(rows, maximum_parameters)?;
    let mut names = [""; maximum_parameters];
    for name in &mut names[..count] {
        let parameter = rows.string()?;
        if parameter.len() > maximum_metadata_bytes {
            return Err(error::limit);
        }
        let (spelling, kind) = parameter.split_once(':').ok_or(error::syntax)?;
        *name = spelling.trim_matches([' ', '\t']);
        let kind = kind.trim_matches([' ', '\t']);
        identifier(name)?;
        type_spelling(kind)?;
        if kind
            .bytes()
            .filter(|byte| !byte.is_ascii_whitespace())
            .map(|byte| byte.to_ascii_lowercase())
            .eq(*b"void")
        {
            return Err(error::syntax);
        }
    }
    unique(&mut names[..count])?;
    if rows.u32()? != 0 {
        return Err(error::unsupported);
    }
    let result = rows.string()?;
    if !result.is_empty() {
        type_spelling(result)?;
    }
    if rows.u32()? & !3 != 0 {
        return Err(error::unsupported);
    }
    line(rows)?;
    Ok(())
}

fn read_functions<'a>(
    rows: &mut cursor<'a>,
    report: &mut summary<'a>,
    observer: &mut impl observer<'a>,
) -> Result<(), error> {
    let count = bounded_count(rows, maximum_functions)?;
    report.functions = count as u32;
    let mut names = [""; maximum_functions];
    let mut total = 0;
    let mut operands = [""; maximum_operands];
    for name in &mut names[..count] {
        *name = metadata(rows)?;
        read_signature(rows)?;
        observer.function(name);
        let annotations = bounded_count(rows, maximum_annotations)?;
        report.function_annotations += annotations as u32;
        for _ in 0..annotations {
            let value = annotation(rows)?;
            if value.starts_with("@ai_context") {
                report.ai_context_annotations += 1;
            }
            observer.function_annotation(name, value);
        }
        let len = bounded_count(rows, maximum_instructions - total)?;
        total += len;
        for index in 0..len {
            let opcode = metadata(rows)?;
            let count = bounded_count(rows, maximum_operands)?;
            let args = &mut operands[..count];
            for arg in &mut *args {
                *arg = rows.string()?;
                spelling(arg)?;
            }
            instructions::validate(opcode, args)?;
            observer.instruction(name, index as u32, opcode, args, line(rows)?);
        }
    }
    report.instructions = total as u32;
    unique(&mut names[..count])
}
