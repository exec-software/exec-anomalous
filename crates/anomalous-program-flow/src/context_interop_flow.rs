//! Exact compiler declarations that remain unavailable to the executor.

use super::{
    debug_line, error, identifier, maximum_constants, maximum_intent_bytes, source_debug,
    string_constant, trim,
};

mod telemetry;

const registration_prefix: &str = "__nilaix_register_ai_context_";
const console_annotation: &str = "@intrinsic(\"console.writeln\")";
const assembly_text: &str = "movq $1, $0; bswapq $0";
const registration_fields: [&str; 4] = ["S_MOD_", "S_FUNC_", "S_JSON_", "S_FILE_"];
const legacy_inert_limit: usize = 3;
const legacy_skip_limit: usize = 6;
const telemetry_inert_limit: usize = 18;
const telemetry_skip_limit: usize = 36;

type indexed_line<'a> = (usize, &'a str);

#[derive(Clone, Copy)]
struct registration<'a> {
    book: &'a str,
    function: &'a str,
    context: &'a str,
    line: usize,
}

pub(super) struct context_declarations<'a> {
    inert: [Option<&'a str>; telemetry_inert_limit],
    skipped: [Option<(usize, usize)>; telemetry_skip_limit],
    telemetry: bool,
}

impl<'a> context_declarations<'a> {
    pub(super) const fn new() -> Self {
        Self {
            inert: [None; telemetry_inert_limit],
            skipped: [None; telemetry_skip_limit],
            telemetry: false,
        }
    }

    pub(super) fn scan_telemetry(text: &'a str, book: &'a str) -> Result<Self, error> {
        telemetry::scan(text, book)
    }

    pub(super) fn contains(&self, name: &str) -> bool {
        self.inert.iter().flatten().any(|item| *item == name)
    }

    pub(super) fn skip_line(&self, index: usize) -> bool {
        self.skipped
            .iter()
            .flatten()
            .any(|&(start, end)| (start..=end).contains(&index))
    }

    fn skip(&mut self, start: usize, end: usize) -> Result<(), error> {
        let limit = if self.telemetry {
            telemetry_skip_limit
        } else {
            legacy_skip_limit
        };
        *self.skipped[..limit]
            .iter_mut()
            .find(|slot| slot.is_none())
            .ok_or(error::unsupported)? = Some((start, end));
        Ok(())
    }

    fn keep_inert(&mut self, name: &'a str, start: usize, end: usize) -> Result<(), error> {
        if self.contains(name) {
            return Err(error::unsupported);
        }
        let limit = if self.telemetry {
            telemetry_inert_limit
        } else {
            legacy_inert_limit
        };
        *self.inert[..limit]
            .iter_mut()
            .find(|slot| slot.is_none())
            .ok_or(error::unsupported)? = Some(name);
        self.skip(start, end)
    }

    pub(super) fn scan_with(
        text: &'a str,
        skip_line: impl Fn(usize) -> bool + Clone,
    ) -> Result<Self, error> {
        let mut checked = Self::new();
        let mut lines = text
            .split('\n')
            .enumerate()
            .map(|(index, line)| (index, trim(line)))
            .filter(|(index, line)| !line.is_empty() && !skip_line(*index));
        lines.next(); // The shared parser checks the edition header.
        let canonical_root = lines.next().is_some_and(|(_, line)| line == "module root");
        let mut constants = [("", ""); maximum_constants];
        let mut constant_count = 0;
        let mut declaration = None;
        let mut annotations = [None; 2];
        let mut annotation_count = 0;
        let mut block_end = None;
        let mut pending: Option<registration<'a>> = None;
        let mut book = None;
        let mut book_prefix = None;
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
                if pending.is_some() {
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
                declaration = None;
                annotations = [None; 2];
                annotation_count = 0;
                continue;
            };

            let name = header.split(['(', ' ']).next().ok_or(error::unsupported)?;
            let signature = header.strip_prefix(name).ok_or(error::unsupported)?;
            let (declare_at, declared_line) = declaration.take().ok_or(error::syntax)?;
            let metadata = &annotations[..annotation_count];
            let was_registered = if let Some(row) = pending.take() {
                check_registration_target(row, name, declared_line, metadata)?;
                true
            } else {
                false
            };

            if let Some(id) = name.strip_prefix(registration_prefix) {
                if !canonical_root || !metadata.is_empty() || signature != " -> void:" {
                    return Err(error::unsupported);
                }
                let (row, end) =
                    scan_registration(&mut lines, id, declared_line, &constants[..constant_count])?;
                if book
                    .replace(row.book)
                    .is_some_and(|previous| previous != row.book)
                {
                    return Err(error::unsupported);
                }
                checked.keep_inert(name, declare_at, end)?;
                pending = Some(row);
            } else if let Some(prefix) = name.strip_suffix("__swap_bytes").filter(|prefix| {
                book_prefix == Some(*prefix)
                    || lines
                        .clone()
                        .take_while(|(_, line)| *line != "end function")
                        .any(|(_, line)| line.split_ascii_whitespace().next() == Some("INLINE_ASM"))
            }) {
                if !canonical_root || !metadata.is_empty() || signature != "(word: i64) -> i64:" {
                    return Err(error::unsupported);
                }
                check_book_prefix(&mut book_prefix, prefix)?;
                let end = scan_assembly(&mut lines, &constants[..constant_count])?;
                checked.keep_inert(name, declare_at, end)?;
            } else if let Some(prefix) = name.strip_suffix("__write_line")
                && (!metadata.is_empty() || book_prefix == Some(prefix))
            {
                let [Some((annotation_at, console_annotation))] = *metadata else {
                    return Err(error::unsupported);
                };
                if !canonical_root || signature != "(line: text) -> void:" || console_seen {
                    return Err(error::unsupported);
                }
                check_book_prefix(&mut book_prefix, prefix)?;
                scan_console(&mut lines)?;
                checked.skip(annotation_at, annotation_at)?;
                console_seen = true;
            } else {
                if let Some(prefix) = name.strip_suffix("__dispatch_window")
                    && (!metadata.is_empty() || was_registered)
                {
                    let [Some((first, first_context)), Some((second, second_context))] = *metadata
                    else {
                        return Err(error::unsupported);
                    };
                    if !canonical_root || signature != " -> i64:" || !was_registered {
                        return Err(error::unsupported);
                    }
                    check_book_prefix(&mut book_prefix, prefix)?;
                    check_context(first_context)?;
                    check_context(second_context)?;
                    checked.skip(first, second)?;
                } else if let Some(prefix) = name.strip_suffix("__hot_path")
                    && (!metadata.is_empty() || book_prefix == Some(prefix))
                {
                    let [Some((annotation_at, "@inline"))] = *metadata else {
                        return Err(error::unsupported);
                    };
                    if !canonical_root || signature != "(input: i64) -> i64:" {
                        return Err(error::unsupported);
                    }
                    check_book_prefix(&mut book_prefix, prefix)?;
                    checked.skip(annotation_at, annotation_at)?;
                }
                block_end = Some("end function");
            }
            annotations = [None; 2];
            annotation_count = 0;
        }
        if pending.is_some()
            || book
                .zip(book_prefix)
                .is_some_and(|(book, prefix)| !book_matches(book, prefix))
        {
            return Err(error::unsupported);
        }
        // The declaration must remain inert if reordered within its book.
        if let Some(prefix) = book_prefix
            && text
                .lines()
                .map(trim)
                .filter_map(|line| line.strip_prefix("function "))
                .filter_map(|header| header.split(['(', ' ']).next())
                .any(|name| {
                    name.strip_suffix("__swap_bytes") == Some(prefix) && !checked.contains(name)
                })
        {
            return Err(error::unsupported);
        }
        Ok(checked)
    }
}

fn check_context(annotation: &str) -> Result<&str, error> {
    let context = annotation
        .strip_prefix("@ai_context(\"")
        .and_then(|value| value.strip_suffix("\")"))
        .ok_or(error::unsupported)?;
    if context.is_empty()
        || context
            .chars()
            .any(|ch| ch.is_control() || matches!(ch, '"' | '\\'))
    {
        return Err(error::intent);
    }
    if context.len() > maximum_intent_bytes {
        return Err(error::limit);
    }
    Ok(context)
}

fn check_book_prefix<'a>(existing: &mut Option<&'a str>, prefix: &'a str) -> Result<(), error> {
    identifier(prefix)?;
    if existing
        .replace(prefix)
        .is_some_and(|previous| previous != prefix)
    {
        return Err(error::unsupported);
    }
    Ok(())
}

fn book_matches(book: &str, mut prefix: &str) -> bool {
    let mut components = book.split("::").peekable();
    while let Some(component) = components.next() {
        if identifier(component).is_err() {
            return false;
        }
        let Some(rest) = prefix.strip_prefix(component) else {
            return false;
        };
        if components.peek().is_none() {
            return rest.is_empty();
        }
        let Some(rest) = rest.strip_prefix("__") else {
            return false;
        };
        prefix = rest;
    }
    false
}

fn check_registration_target(
    row: registration<'_>,
    name: &str,
    line: usize,
    annotations: &[Option<indexed_line<'_>>],
) -> Result<(), error> {
    let target_matches = match row.function {
        "main" => name == "main" && annotations.len() == 1,
        "dispatch_window" => {
            name.strip_suffix("__dispatch_window")
                .is_some_and(|prefix| book_matches(row.book, prefix))
                && annotations.len() == 2
        }
        _ => false,
    };
    let first = annotations
        .first()
        .and_then(|annotation| *annotation)
        .ok_or(error::unsupported)?;
    if !target_matches || row.line != line || check_context(first.1)? != row.context {
        return Err(error::unsupported);
    }
    Ok(())
}

fn next_instruction<'a>(
    lines: &mut impl Iterator<Item = indexed_line<'a>>,
    index: usize,
    allow_debug: bool,
) -> Result<&'a str, error> {
    let (_, mut line) = lines.next().ok_or(error::unsupported)?;
    if allow_debug && source_debug::is_record(line) {
        source_debug::validate(line, index)?;
        (_, line) = lines.next().ok_or(error::unsupported)?;
    }
    if allow_debug && let Some((op, suffix)) = line.split_once(';') {
        debug_line(
            trim(suffix)
                .strip_prefix("line ")
                .ok_or(error::unsupported)?,
            false,
        )?;
        line = op;
    }
    Ok(line)
}

fn require_end<'a>(lines: &mut impl Iterator<Item = indexed_line<'a>>) -> Result<usize, error> {
    let (end, "end function") = lines.next().ok_or(error::unsupported)? else {
        return Err(error::unsupported);
    };
    Ok(end)
}

fn lookup_constant<'a>(constants: &[(&str, &'a str)], name: &str) -> Result<&'a str, error> {
    constants
        .iter()
        .find_map(|(key, value)| (*key == name).then_some(*value))
        .ok_or(error::unsupported)
}

fn scan_registration<'a>(
    lines: &mut impl Iterator<Item = indexed_line<'a>>,
    id: &str,
    source_line: usize,
    constants: &[(&str, &'a str)],
) -> Result<(registration<'a>, usize), error> {
    if id.parse::<u64>().is_err()
        || !id.bytes().all(|byte| byte.is_ascii_digit())
        || (id.len() > 1 && id.starts_with('0'))
    {
        return Err(error::unsupported);
    }
    let mut fields = [""; 4];
    for (index, (value, prefix)) in fields.iter_mut().zip(registration_fields).enumerate() {
        let mut words = next_instruction(lines, index, false)?.split_ascii_whitespace();
        let (Some("PUSH_CONST_STR"), Some(key), None) = (words.next(), words.next(), words.next())
        else {
            return Err(error::unsupported);
        };
        if key.strip_prefix(prefix) != Some(id) {
            return Err(error::unsupported);
        }
        *value = lookup_constant(constants, key)?;
    }
    let [book, function, context, file] = fields;
    if book
        .split("::")
        .any(|component| identifier(component).is_err())
    {
        return Err(error::unsupported);
    }
    let mut line = next_instruction(lines, 4, false)?.split_ascii_whitespace();
    let (Some("PUSH_CONST"), Some(number), None) = (line.next(), line.next(), line.next()) else {
        return Err(error::unsupported);
    };
    if file != "src" || source_line == 0 || debug_line(number, false)? != source_line {
        return Err(error::unsupported);
    }
    for (index, expected) in [
        &[
            "INTEROP_CALL",
            "nilaix",
            "register_ai_context_internal",
            "5",
            "void",
        ][..],
        &["RET"][..],
    ]
    .into_iter()
    .enumerate()
    {
        if !next_instruction(lines, 5 + index, false)?
            .split_ascii_whitespace()
            .eq(expected.iter().copied())
        {
            return Err(error::unsupported);
        }
    }
    Ok((
        registration {
            book,
            function,
            context,
            line: source_line,
        },
        require_end(lines)?,
    ))
}

fn scan_assembly<'a>(
    lines: &mut impl Iterator<Item = indexed_line<'a>>,
    constants: &[(&str, &str)],
) -> Result<usize, error> {
    const body: &[&[&str]] = &[
        &["STORE_LOCAL", "word"],
        &["LOAD_LOCAL", "word"],
        &["CAST", "i64"],
        &["STORE_LOCAL", "word"],
        &["PUSH_CONST", "0"],
        &["CAST", "i64"],
        &["STORE_LOCAL", "result"],
        &["LOAD_LOCAL", "word"],
        &["INLINE_ASM"],
        &["STORE_LOCAL", "result"],
        &["LOAD_LOCAL", "result"],
        &["CAST", "i64"],
        &["RET"],
    ];
    for (index, expected) in body.iter().enumerate() {
        let mut words = next_instruction(lines, index, true)?.split_ascii_whitespace();
        if *expected == ["INLINE_ASM"] {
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
        } else if !words.eq(expected.iter().copied()) {
            return Err(error::unsupported);
        }
    }
    require_end(lines)
}

fn scan_console<'a>(lines: &mut impl Iterator<Item = indexed_line<'a>>) -> Result<(), error> {
    const body: &[&[&str]] = &[
        &["STORE_LOCAL", "line"],
        &["LOAD_LOCAL", "line"],
        &["INTEROP_CALL", "intrinsic", "console.writeln", "1", "void"],
        &["RET"],
    ];
    for (index, expected) in body.iter().enumerate() {
        if !next_instruction(lines, index, true)?
            .split_ascii_whitespace()
            .eq(expected.iter().copied())
        {
            return Err(error::unsupported);
        }
    }
    require_end(lines)?;
    Ok(())
}
