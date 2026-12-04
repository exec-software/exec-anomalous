//! Exact compiler-erased variants used by the SSE line parser.

use super::{cursor, error, event_option, line, writer};
use crate::choice_records::{sse_option_signature, sse_result_schema};

pub(super) const wire_result: &str =
    "nil::std::core::Result<nil::std::core::Option<nilweb::http::sse::sse_event,text>>";

pub(super) fn insert_schema(text: &mut writer<'_>, position: usize) -> Result<(), error> {
    // The compiler's signature supplies the missing Result layout. Insert
    // it after the validated wire types, where further parsing expects it.
    let previous_end = text.length;
    text.put(format_args!(
        "enum {sse_result_schema}\n    Ok: {sse_option_signature}\n    Error: text\nend enum\n"
    ))?;
    text.scratch[position..text.length].rotate_right(text.length - previous_end);
    Ok(())
}

struct shape {
    layout: &'static str,
    payload: &'static str,
}

fn variant(tag: &str) -> Result<shape, error> {
    let (layout, payload) = match tag {
        "Result::Ok" => (sse_result_schema, sse_option_signature),
        "Result::Error" => (sse_result_schema, "text"),
        "Option::Some" => (event_option::schema, event_option::event),
        "Option::None" => (event_option::schema, "void"),
        _ => return Err(error::unsupported),
    };
    Ok(shape { layout, payload })
}

pub(super) fn lower_instruction(
    rows: &mut cursor<'_>,
    text: &mut writer<'_>,
    opcode: &str,
    preceding: &[u8],
) -> Result<u32, error> {
    match opcode {
        "NEW_VARIANT" => {
            let tag = rows.string()?;
            let shape = variant(tag)?;
            if tag == "Option::Some" {
                return Err(error::unsupported);
            }
            let arity = if shape.payload == "void" { "0" } else { "1" };
            if rows.string()? != arity {
                return Err(error::syntax);
            }
            text.put(format_args!(
                "    NEW_VARIANT {tag} {arity} {} {}",
                shape.layout, shape.payload
            ))?;
            line(rows)
        }
        "IS_VARIANT" => {
            let tag = rows.string()?;
            let shape = variant(tag)?;
            text.put(format_args!(
                "    IS_VARIANT {tag} {} {}",
                shape.layout, shape.payload
            ))?;
            line(rows)
        }
        "UNWRAP_VARIANT" => {
            if rows.string()? != "1" {
                return Err(error::syntax);
            }
            let source_line = line(rows)?;
            let shape = guarded_shape(preceding, source_line)?;
            text.put(format_args!(
                "    UNWRAP_VARIANT 1 {} {}",
                shape.layout, shape.payload
            ))?;
            Ok(source_line)
        }
        _ => Err(error::unsupported),
    }
}

fn guarded_shape(preceding: &[u8], source_line: u32) -> Result<shape, error> {
    if preceding.is_empty() || source_line == 0 {
        return Err(error::unsupported);
    }
    // The compiler reloads the local on the tested fallthrough edge.
    // The window has no label or write between the test and extraction.
    let mut rows = cursor::new(preceding);
    let tested = preceding_operand(&mut rows, "LOAD_LOCAL", source_line)?;
    let tag = preceding_operand(&mut rows, "IS_VARIANT", source_line)?;
    preceding_operand(&mut rows, "JMP_IF_NOT", source_line)?;
    let reloaded = preceding_operand(&mut rows, "LOAD_LOCAL", source_line)?;
    rows.finish()?;
    let shape = variant(tag)?;
    if tested != reloaded || shape.payload == "void" {
        return Err(error::unsupported);
    }
    Ok(shape)
}

fn preceding_operand<'a>(
    rows: &mut cursor<'a>,
    opcode: &str,
    source_line: u32,
) -> Result<&'a str, error> {
    if rows.string()? != opcode || rows.u32()? != 1 {
        return Err(error::unsupported);
    }
    let operand = rows.string()?;
    if line(rows)? != source_line {
        return Err(error::unsupported);
    }
    Ok(operand)
}
