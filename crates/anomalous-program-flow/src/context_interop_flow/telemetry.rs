//! Checked compiler metadata for the unbundled telemetry relay route.

use super::{
    assembly_text, book_matches, check_context, console_annotation, context_declarations,
    debug_line, error, indexed_line, lookup_constant, maximum_constants, next_instruction,
    registration, registration_prefix, require_end, scan_console, scan_registration,
    string_constant, trim,
};

pub(super) fn scan<'a>(text: &'a str, book: &'a str) -> Result<context_declarations<'a>, error> {
    let mut checked = context_declarations {
        telemetry: true,
        ..context_declarations::new()
    };
    let mut lines = text
        .split('\n')
        .enumerate()
        .skip(2)
        .map(|(index, line)| (index, trim(line)))
        .filter(|(_, line)| !line.is_empty());
    let mut constants = [("", ""); maximum_constants];
    let mut constant_count = 0;
    let mut declaration = None;
    let mut annotations = [None; 4];
    let mut annotation_count = 0;
    let mut block_end = None;
    let mut pending: Option<registration<'a>> = None;
    let mut interposed_lambda = false;
    let mut console_seen = false;

    while let Some((index, line)) = lines.next() {
        if let Some(end) = block_end {
            if line == end {
                block_end = None;
            }
            continue;
        }
        if line.starts_with('@') {
            if declaration.is_some() || annotation_count == annotations.len() {
                return Err(error::unsupported);
            }
            annotations[annotation_count] = Some((index, line));
            annotation_count += 1;
            continue;
        }
        if let Some(line) = line.strip_prefix("# declaration_line ") {
            if declaration
                .replace((index, debug_line(line, true)?))
                .is_some()
            {
                return Err(error::unsupported);
            }
            continue;
        }
        let Some(header) = line.strip_prefix("function ") else {
            if pending.is_some() || annotation_count != 0 || declaration.is_some() {
                return Err(error::unsupported);
            }
            if let Some(constant) = line.strip_prefix("const ") {
                let (name, value) = constant.split_once(" = ").ok_or(error::syntax)?;
                let slot = constants.get_mut(constant_count).ok_or(error::limit)?;
                *slot = (name, string_constant(value)?);
                constant_count += 1;
            }
            block_end = if line.starts_with("struct ") {
                Some("end struct")
            } else if line.starts_with("class ") {
                Some("end class")
            } else if line.starts_with("enum ") {
                Some("end enum")
            } else {
                None
            };
            continue;
        };

        let name = header.split(['(', ' ']).next().ok_or(error::unsupported)?;
        let signature = header.strip_prefix(name).ok_or(error::unsupported)?;
        let (declare_at, declared_line) = declaration.take().ok_or(error::syntax)?;
        let metadata = &annotations[..annotation_count];
        if let Some(id) = name.strip_prefix(registration_prefix) {
            if pending.is_some() || !metadata.is_empty() || signature != " -> void:" {
                return Err(error::unsupported);
            }
            let (row, end) =
                scan_registration(&mut lines, id, declared_line, &constants[..constant_count])?;
            if row.book != book || context_count(row.function).is_none() {
                return Err(error::unsupported);
            }
            checked.keep_inert(name, declare_at, end)?;
            pending = Some(row);
        } else if let Some(row) = pending {
            if name == "__lambda_0"
                && row.function == "paragraph_values"
                && !interposed_lambda
                && metadata.is_empty()
                && declared_line > row.line
                && signature == "(n: i64) -> i64:"
            {
                interposed_lambda = true;
                block_end = Some("end function");
                continue;
            }
            let (first, last) = checked_metadata(row, name, declared_line, metadata)?;
            if interposed_lambda
                && !lines
                    .clone()
                    .take_while(|(_, line)| *line != "end function")
                    .any(|(_, line)| {
                        line.split_once(';')
                            .map_or(line, |(op, _)| op)
                            .split_ascii_whitespace()
                            .eq(["PUSH_FN_PTR", "__lambda_0"])
                    })
            {
                return Err(error::unsupported);
            }
            if row.function == "to_network_order" {
                if signature != "(word: i64) -> i64:" {
                    return Err(error::unsupported);
                }
                let end = scan_network_assembly(&mut lines, book, &constants[..constant_count])?;
                checked.keep_inert(name, first, end)?;
            } else {
                if row.function != "main" {
                    checked.skip(first, last)?;
                }
                block_end = Some("end function");
            }
            pending = None;
            interposed_lambda = false;
        } else if function_matches(book, name, "to_network_order") {
            // This SDK declaration must remain inert even if edited.
            return Err(error::unsupported);
        } else if function_matches(book, name, "write_line") {
            let [Some((annotation_at, console_annotation))] = *metadata else {
                return Err(error::unsupported);
            };
            if signature != "(line: text) -> void:" || console_seen {
                return Err(error::unsupported);
            }
            scan_console(&mut lines)?;
            checked.skip(annotation_at, annotation_at)?;
            console_seen = true;
        } else {
            match metadata {
                [] | [Some((_, "@intrinsic(time.now)" | "@intrinsic(time.sleep)"))] => {}
                [Some((_, annotation))] if name == "main" => {
                    check_context(annotation)?;
                }
                _ => return Err(error::unsupported),
            }
            block_end = Some("end function");
        }
        annotations = [None; 4];
        annotation_count = 0;
    }
    if pending.is_some() || annotation_count != 0 || declaration.is_some() || block_end.is_some() {
        return Err(error::unsupported);
    }
    Ok(checked)
}

fn context_count(name: &str) -> Option<usize> {
    match name {
        "main" | "header_version" | "crc_step" | "encode_sample" | "verify_checksum"
        | "decode_frame" | "relay_or_reraise" | "suppressing_exit" | "checksum_of"
        | "summarise" => Some(1),
        "to_network_order" | "stage_and_checksum" | "serialise_header" | "validate_header"
        | "paragraph_values" => Some(2),
        "pack_header" | "dispatch" => Some(3),
        _ => None,
    }
}

fn function_matches(book: &str, name: &str, routine: &str) -> bool {
    name.strip_suffix(routine)
        .and_then(|prefix| prefix.strip_suffix("__"))
        .is_some_and(|prefix| book_matches(book, prefix))
}

fn checked_metadata(
    row: registration<'_>,
    name: &str,
    line: usize,
    metadata: &[Option<indexed_line<'_>>],
) -> Result<(usize, usize), error> {
    let matches = if row.function == "main" {
        name == "main"
    } else {
        function_matches(row.book, name, row.function)
    };
    let count = context_count(row.function).ok_or(error::unsupported)?;
    let has_inline = row.function == "pack_header";
    if !matches || row.line != line || metadata.len() != count + usize::from(has_inline) {
        return Err(error::unsupported);
    }
    let first = metadata[0].ok_or(error::unsupported)?;
    let last = metadata[metadata.len() - 1].ok_or(error::unsupported)?;
    if check_context(first.1)? != row.context || (has_inline && last.1 != "@inline") {
        return Err(error::unsupported);
    }
    for annotation in &metadata[1..count] {
        check_context(annotation.ok_or(error::unsupported)?.1)?;
    }
    Ok((first.0, last.0))
}

fn scan_network_assembly<'a>(
    lines: &mut impl Iterator<Item = indexed_line<'a>>,
    book: &str,
    constants: &[(&str, &str)],
) -> Result<usize, error> {
    const body: &[&[&str]] = &[
        &["STORE_LOCAL", "word"],
        &["LOAD_LOCAL", "word"],
        &["CAST", "i64"],
        &["STORE_LOCAL", "word"],
        &["PUSH_CONST", "0"],
        &["CAST", "i64"],
        &["STORE_LOCAL", "swapped"],
        &["LOAD_LOCAL", "word"],
        &["LOAD_GLOBAL"],
        &["BIT_AND", "i64"],
        &["INLINE_ASM"],
        &["STORE_LOCAL", "swapped"],
        &["LOAD_LOCAL", "swapped"],
        &["PUSH_CONST", "32"],
        &["SHR", "i64"],
        &["LOAD_GLOBAL"],
        &["BIT_AND", "i64"],
        &["CAST", "i64"],
        &["RET"],
    ];
    for (index, expected) in body.iter().enumerate() {
        let mut words = next_instruction(lines, index, true)?.split_ascii_whitespace();
        match *expected {
            ["LOAD_GLOBAL"] => {
                let (Some("LOAD_GLOBAL"), Some(name), Some("i64"), None) =
                    (words.next(), words.next(), words.next(), words.next())
                else {
                    return Err(error::unsupported);
                };
                if name.strip_prefix(book) != Some("::WORD_MASK") {
                    return Err(error::unsupported);
                }
            }
            ["INLINE_ASM"] => {
                let (Some("INLINE_ASM"), Some("x86_64"), Some(key), Some("1"), Some("1"), None) = (
                    words.next(),
                    words.next(),
                    words.next(),
                    words.next(),
                    words.next(),
                    words.next(),
                ) else {
                    return Err(error::unsupported);
                };
                if lookup_constant(constants, key)? != assembly_text {
                    return Err(error::unsupported);
                }
            }
            _ if !words.eq(expected.iter().copied()) => return Err(error::unsupported),
            _ => {}
        }
    }
    require_end(lines)
}
