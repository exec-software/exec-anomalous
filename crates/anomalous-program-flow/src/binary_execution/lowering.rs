//! Checked lowering of the supported binary wire records into the existing plan grammar.
//! Only the surrounding syntax is synthesized. Every source field is validated
//! or quoted before it can become part of a declaration or instruction.

use core::fmt::{self, Write};

use crate::binary_framing::{cursor, framing, section, version};
use crate::{
    error, identifier, maximum_constants, maximum_declared_record_fields, maximum_edition_bytes,
    maximum_functions, maximum_instructions, maximum_intent_bytes, maximum_parameters,
    maximum_record_fields, maximum_record_layouts, record_identifier, source_debug, trim,
};

pub(super) fn lower<'a>(
    edition: &[u8],
    scratch: &'a mut [u8],
    format: version,
) -> Result<&'a [u8], error> {
    let framed = framing::parse(edition, maximum_edition_bytes)?;
    if framed.version != format {
        return Err(error::version);
    }
    if framed.annotates_types {
        return Err(error::unsupported);
    }

    let debug = if format == version::v5 {
        let mut classes = framed.section(section::classes)?;
        empty_table(&mut classes)?;
        classes.finish()?;
        Some(framed.section(section::source_debug)?)
    } else {
        None
    };
    let mut symbols = framed.section(section::symbols)?;
    empty_table(&mut symbols)?;
    symbols.finish()?;

    let mut module = framed.section(section::module)?;
    let name = module.string()?;
    for part in name.split('.') {
        identifier(part)?;
    }
    empty_table(&mut module)?; // Test-entry metadata is outside this execution profile.
    module.finish()?;

    let mut text = writer { scratch, length: 0 };
    text.put(format_args!("# NIL Textual Module\nmodule {name}\n"))?;
    lower_constants(framed.section(section::constants)?, &mut text)?;
    lower_records(framed.section(section::types)?, &mut text)?;
    lower_functions(framed.section(section::functions)?, debug, &mut text)?;
    Ok(&text.scratch[..text.length])
}

fn empty_table(rows: &mut cursor<'_>) -> Result<(), error> {
    if rows.u32()? != 0 {
        return Err(error::unsupported);
    }
    Ok(())
}

fn bounded_count(rows: &mut cursor<'_>, maximum: usize) -> Result<usize, error> {
    let count = usize::try_from(rows.u32()?).map_err(|_| error::limit)?;
    if count > maximum {
        return Err(error::limit);
    }
    Ok(count)
}

fn lower_constants(mut rows: cursor<'_>, text: &mut writer<'_>) -> Result<(), error> {
    let count = bounded_count(&mut rows, maximum_constants)?;
    text.put(format_args!("# String constants\n"))?;
    for _ in 0..count {
        let name = rows.string()?;
        identifier(name)?;
        text.put(format_args!("const {name} = "))?;
        text.quoted(rows.string()?, true)?;
        text.put(format_args!("\n"))?;
    }
    rows.finish()
}

fn lower_records(mut rows: cursor<'_>, text: &mut writer<'_>) -> Result<(), error> {
    let count = bounded_count(&mut rows, maximum_record_layouts)?;
    let mut total_fields = 0;
    text.put(format_args!("# Struct definitions\n"))?;
    for _ in 0..count {
        let name = rows.string()?;
        record_identifier(name)?;
        let field_count = bounded_count(&mut rows, maximum_record_fields)?;
        total_fields += field_count;
        if total_fields > maximum_declared_record_fields {
            return Err(error::limit);
        }
        text.put(format_args!("struct {name}\n"))?;
        for _ in 0..field_count {
            let field = rows.string()?;
            let kind = rows.string()?;
            identifier(field)?;
            record_identifier(kind)?;
            text.put(format_args!("    {field}: {kind}\n"))?;
        }
        text.put(format_args!("end struct\n"))?;
    }
    empty_table(&mut rows)?; // Enum definitions are outside this profile.
    rows.finish()
}

fn lower_functions(
    mut rows: cursor<'_>,
    mut debug: Option<cursor<'_>>,
    text: &mut writer<'_>,
) -> Result<(), error> {
    let count = bounded_count(&mut rows, maximum_functions)?;
    if let Some(debug) = debug.as_mut()
        && bounded_count(debug, maximum_functions)? != count
    {
        return Err(error::syntax);
    }
    let mut instruction_count = 0;
    for _ in 0..count {
        let name = rows.string()?;
        record_identifier(name)?;
        let parameter_count = bounded_count(&mut rows, maximum_parameters)?;
        let mut parameters = [("", ""); maximum_parameters];
        for (name, kind) in &mut parameters[..parameter_count] {
            let (left, right) = rows.string()?.split_once(':').ok_or(error::syntax)?;
            (*name, *kind) = (trim(left), trim(right));
            identifier(name)?;
            record_identifier(kind)?;
        }
        empty_table(&mut rows)?; // Only closed serialized functions can execute.
        let result = rows.string()?;
        record_identifier(result)?;
        if rows.u32()? != 0 {
            return Err(error::unsupported); // Inline and test metadata are outside this profile.
        }
        let declaration_line = line(&mut rows)?;
        lower_intent(&mut rows, text, name)?;
        text.put(format_args!(
            "# declaration_line {declaration_line}\nfunction {name}"
        ))?;
        if parameter_count != 0 {
            text.put(format_args!("("))?;
            for (index, (parameter, kind)) in parameters[..parameter_count].iter().enumerate() {
                if index != 0 {
                    text.put(format_args!(", "))?;
                }
                text.put(format_args!("{parameter}: {kind}"))?;
            }
            text.put(format_args!(")"))?;
        }
        text.put(format_args!(" -> {result}:\n"))?;
        let body_length = bounded_count(&mut rows, maximum_instructions)?;
        if let Some(debug) = debug.as_mut()
            && bounded_count(debug, maximum_instructions)? != body_length
        {
            return Err(error::syntax);
        }
        instruction_count += body_length;
        if instruction_count > maximum_instructions {
            return Err(error::limit);
        }
        for index in 0..body_length {
            if let Some(debug) = debug.as_mut() {
                lower_debug(debug, text, index)?;
            }
            lower_instruction(&mut rows, text)?;
        }
        text.put(format_args!("end function\n"))?;
    }
    rows.finish()?;
    if let Some(debug) = debug {
        debug.finish()?;
    }
    Ok(())
}

fn lower_intent(rows: &mut cursor<'_>, text: &mut writer<'_>, name: &str) -> Result<(), error> {
    match rows.u32()? {
        0 => Ok(()),
        1 if name == "main" => {
            let annotation = rows.string()?;
            let intent = annotation
                .strip_prefix("@ai_context(\"")
                .and_then(|value| value.strip_suffix("\")"))
                .ok_or(error::unsupported)?;
            if intent.is_empty()
                || intent
                    .chars()
                    .any(|ch| ch.is_control() || matches!(ch, '"' | '\\'))
            {
                return Err(error::intent);
            }
            if intent.len() > maximum_intent_bytes {
                return Err(error::limit);
            }
            text.put(format_args!("{annotation}\n"))
        }
        _ => Err(error::unsupported),
    }
}

fn lower_debug(rows: &mut cursor<'_>, text: &mut writer<'_>, index: usize) -> Result<(), error> {
    let path = rows.string()?;
    let count = bounded_count(rows, source_debug::maximum_bindings)?;
    if path.is_empty() {
        return if count == 0 {
            Ok(())
        } else {
            Err(error::syntax)
        };
    }
    if path.len() > source_debug::maximum_path_bytes {
        return Err(error::limit);
    }
    text.put(format_args!("    # source_debug {index} "))?;
    text.quoted(path, false)?;
    text.put(format_args!(" {count}"))?;
    for _ in 0..count {
        for _ in 0..3 {
            let field = rows.string()?;
            if field.is_empty() {
                return Err(error::syntax);
            }
            if field.len() > source_debug::maximum_binding_bytes {
                return Err(error::limit);
            }
            text.put(format_args!(" "))?;
            text.quoted(field, false)?;
        }
        let depth = bounded_count(rows, source_debug::maximum_scope_depth)?;
        text.put(format_args!(" {depth}"))?;
    }
    text.put(format_args!("\n"))
}

fn line(rows: &mut cursor<'_>) -> Result<u32, error> {
    let value = rows.u32()?;
    if value > i32::MAX as u32 {
        return Err(error::syntax);
    }
    Ok(value)
}

fn lower_instruction(rows: &mut cursor<'_>, text: &mut writer<'_>) -> Result<(), error> {
    let opcode = rows.string()?;
    let count = rows.u32()?;
    let exact_count = match opcode {
        "CMP_EQ" | "CMP_NE" | "CMP_LT" | "CMP_LE" | "CMP_GT" | "CMP_GE" | "NOT" | "STR_CONCAT"
        | "CONSOLE_WRITE" | "CONSOLE_WRITELN" | "POP" | "NOP" | "RET" => 0,
        "ADD" if count == 0 => 0,
        "PUSH_CONST" | "PUSH_CONST_STR" | "LOAD_LOCAL" | "STORE_LOCAL" | "CAST" | "NEG" | "ADD"
        | "SUB" | "MUL" | "DIV" | "MOD" | "BIT_AND" | "BIT_OR" | "BIT_XOR" | "SHL" | "SHR"
        | "NEW_STRUCT" | "GET_FIELD" | "SET_FIELD" | "LABEL" | "JMP" | "JMP_IF" | "JMP_IF_NOT" => 1,
        "CALL" => 2,
        _ => return Err(error::unsupported),
    };
    if count != exact_count {
        return Err(error::syntax);
    }
    text.put(format_args!("    {opcode}"))?;
    for _ in 0..count {
        let value = rows.string()?;
        // Binary arguments are already delimited. Never let one argument
        // produce two words, syntax punctuation or a generated line suffix.
        if value.is_empty()
            || !value.bytes().all(|byte| {
                byte.is_ascii_alphanumeric()
                    || matches!(byte, b'_' | b':' | b'.' | b'+' | b'-' | b'$')
            })
        {
            return Err(error::syntax);
        }
        text.put(format_args!(" {value}"))?;
    }
    let source_line = line(rows)?;
    if source_line != 0 {
        text.put(format_args!(" ; line {source_line}"))?;
    }
    text.put(format_args!("\n"))
}

struct writer<'a> {
    scratch: &'a mut [u8],
    length: usize,
}

impl writer<'_> {
    fn put(&mut self, args: fmt::Arguments<'_>) -> Result<(), error> {
        self.write_fmt(args).map_err(|_| error::output)
    }

    fn quoted(&mut self, value: &str, constant: bool) -> Result<(), error> {
        self.put(format_args!("\""))?;
        for ch in value.chars() {
            let escape = match ch {
                '"' => "\\\"",
                '\\' => "\\\\",
                '\n' if constant => "\\n",
                '\r' if constant => "\\r",
                '\t' if constant => "\\t",
                '\u{b}' if constant => "\\v",
                '\u{c}' if constant => "\\f",
                // Textual NIL preserves the literal `\b` spelling. There is
                // no lossless spelling for a raw binary backspace.
                _ if ch.is_control() => return Err(error::syntax),
                _ => {
                    self.put(format_args!("{ch}"))?;
                    continue;
                }
            };
            self.put(format_args!("{escape}"))?;
        }
        self.put(format_args!("\""))
    }
}

impl Write for writer<'_> {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        let end = self.length.checked_add(value.len()).ok_or(fmt::Error)?;
        if end > maximum_edition_bytes {
            return Err(fmt::Error);
        }
        self.scratch
            .get_mut(self.length..end)
            .ok_or(fmt::Error)?
            .copy_from_slice(value.as_bytes());
        self.length = end;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use std::vec::Vec;

    fn put_string(data: &mut Vec<u8>, value: &str) {
        data.extend((value.len() as u32).to_le_bytes());
        data.extend(value.as_bytes());
    }

    fn instruction(opcode: &str, args: &[&str], line: u32) -> Vec<u8> {
        let mut data = Vec::new();
        put_string(&mut data, opcode);
        data.extend((args.len() as u32).to_le_bytes());
        for arg in args {
            put_string(&mut data, arg);
        }
        data.extend(line.to_le_bytes());
        data
    }

    #[test]
    fn lowering_requires_exact_binary_opcode_and_argument_boundaries() {
        for (opcode, args, error) in [
            ("CALL", &["println 1", ""][..], error::syntax),
            ("CALL", &["println", "1; line 8"], error::syntax),
            ("CALL", &["println"], error::syntax),
            ("PUSH_CONST", &["1\n    CONSOLE_WRITE"], error::syntax),
            ("PUSH_CONST 1", &[], error::unsupported),
            ("READ_PTR", &[], error::unsupported),
            ("TIME_NOW", &[], error::unsupported),
            (
                "INTEROP_CALL",
                &["intrinsic", "console.write", "1", "void"],
                error::unsupported,
            ),
        ] {
            let data = instruction(opcode, args, 0);
            let mut scratch = [0; 64];
            let mut out = writer {
                scratch: &mut scratch,
                length: 0,
            };
            assert_eq!(
                lower_instruction(&mut cursor::new(&data), &mut out),
                Err(error)
            );
        }
    }

    #[test]
    fn wire_source_lines_have_exactly_one_representation() {
        for (line, expected) in [(0, "    RET\n"), (7, "    RET ; line 7\n")] {
            let data = instruction("RET", &[], line);
            let mut scratch = [0; 64];
            let mut out = writer {
                scratch: &mut scratch,
                length: 0,
            };
            lower_instruction(&mut cursor::new(&data), &mut out).unwrap();
            assert_eq!(&out.scratch[..out.length], expected.as_bytes());
        }
    }

    #[test]
    fn debug_binding_data_stays_in_quoted_fields() {
        let mut data = Vec::new();
        put_string(&mut data, "folder\\\"x.matrix");
        data.extend(1u32.to_le_bytes());
        for binding in ["visible", "$ny.temp.field_value.0", "book::Meter"] {
            put_string(&mut data, binding);
        }
        data.extend(3u32.to_le_bytes());
        let mut scratch = [0; 160];
        let mut out = writer {
            scratch: &mut scratch,
            length: 0,
        };
        let mut rows = cursor::new(&data);
        lower_debug(&mut rows, &mut out, 2).unwrap();
        rows.finish().unwrap();
        let text = core::str::from_utf8(&out.scratch[..out.length]).unwrap();
        source_debug::validate(text.trim(), 2).unwrap();
        let record = source_debug::view(text.trim()).unwrap();
        assert!(
            record
                .path()
                .bytes()
                .eq(b"folder\\\"x.matrix".iter().copied())
        );
        assert_eq!(record.bindings().next().unwrap().scope_depth, 3);
    }

    #[test]
    fn string_constants_escape_raw_binary_text_before_parsing() {
        let mut data = Vec::from(1u32.to_le_bytes());
        put_string(&mut data, "S1");
        put_string(&mut data, "é\\tab\t\n\"");
        let mut scratch = [0; 96];
        let mut out = writer {
            scratch: &mut scratch,
            length: 0,
        };
        lower_constants(cursor::new(&data), &mut out).unwrap();
        assert_eq!(
            &out.scratch[..out.length],
            "# String constants\nconst S1 = \"é\\\\tab\\t\\n\\\"\"\n".as_bytes(),
        );
    }

    #[test]
    fn raw_backspace_is_refused_without_rewriting_it_as_text() {
        let mut scratch = [0; 32];
        let mut out = writer {
            scratch: &mut scratch,
            length: 0,
        };
        assert_eq!(out.quoted("a\u{8}b", true), Err(error::syntax));
    }
}
