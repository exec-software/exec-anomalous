//! Exact binary representations of the SSE event and batch choices.

use super::{bounded_count, cursor, error, writer};
use crate::choice_records::{sse_event_array, sse_feed_result_schema};

pub(super) const event: &str = "nilweb::http::sse::sse_event";
pub(super) const schema: &str = "nil::std::core::Option<nilweb::http::sse::sse_event>";
pub(super) const signature: &str = "Option<nilweb::http::sse::sse_event>";
pub(super) const aliases: [&str; 2] = [
    "nilweb::http::sse::Option_nilweb__http__sse__sse_event_",
    "antimatter::main::Option_nilweb__http__sse__sse_event_",
];

pub(super) fn alias_index(name: &str) -> Option<usize> {
    aliases.iter().position(|alias| *alias == name)
}

pub(super) fn lower_schema(
    rows: &mut cursor<'_>,
    text: &mut writer<'_>,
    alias_records: [bool; aliases.len()],
    sse_feed: bool,
) -> Result<(), error> {
    let count = bounded_count(rows, 3 + usize::from(sse_feed))?;
    if count == 0 {
        return Ok(());
    }
    let mut canonical = false;
    let mut alias = None;
    let mut batch = false;
    for _ in 0..count {
        let name = rows.string()?;
        if sse_feed && name == sse_feed_result_schema {
            if core::mem::replace(&mut batch, true)
                || rows.u32()? != 2
                || rows.string()? != "Ok"
                || rows.string()? != sse_event_array
                || rows.string()? != "Error"
                || rows.string()? != "text"
            {
                return Err(error::syntax);
            }
            continue;
        }
        if name == schema {
            if core::mem::replace(&mut canonical, true) {
                return Err(error::syntax);
            }
        } else {
            let index = alias_index(name).ok_or(error::unsupported)?;
            if alias_records[index] || alias.replace(index).is_some_and(|prior| prior != index) {
                return Err(error::syntax);
            }
        }
        if rows.u32()? != 2
            || rows.string()? != "Some"
            || rows.string()? != event
            || rows.string()? != "None"
            || !rows.string()?.is_empty()
        {
            return Err(error::syntax);
        }
    }
    if count - usize::from(batch) > 3 {
        return Err(error::limit);
    }
    if alias.is_some() && !canonical {
        return Err(error::syntax);
    }
    text.put(format_args!("# Enum definitions\n"))?;
    // These wire aliases represent the same choice. Lower a single layout
    // so the existing choice validator checks one nominal payload kind.
    if canonical {
        text.put(format_args!(
            "enum {schema}\n    Some: {event}\n    None\nend enum\n"
        ))?;
    }
    if batch {
        text.put(format_args!(
            "enum {sse_feed_result_schema}\n    Ok: {sse_event_array}\n    Error: text\nend enum\n"
        ))?;
    }
    Ok(())
}

pub(super) fn lower_instruction(
    rows: &mut cursor<'_>,
    text: &mut writer<'_>,
    opcode: &str,
    count: u32,
    sse_feed: bool,
) -> Result<(), error> {
    let (tag, arity) = match (opcode, count) {
        ("NEW_VARIANT", 4) => (Some(rows.string()?), Some(rows.string()?)),
        ("IS_VARIANT", 3) => (Some(rows.string()?), None),
        ("UNWRAP_VARIANT", 3) => (None, Some(rows.string()?)),
        _ => return Err(error::syntax),
    };
    let layout = rows.string()?;
    let valid_tags = match layout {
        schema => ["Option::Some", "Option::None"],
        sse_feed_result_schema if sse_feed => ["Result::Ok", "Result::Error"],
        _ => return Err(error::unsupported),
    };
    if tag.is_some_and(|tag| !valid_tags.contains(&tag)) {
        return Err(error::unsupported);
    }
    let payload = rows.string()?;
    let (expected_tag, expected_arity) = match (layout, payload) {
        (schema, event) => ("Option::Some", "1"),
        (schema, "void") if tag.is_some() => ("Option::None", "0"),
        (sse_feed_result_schema, sse_event_array) => ("Result::Ok", "1"),
        (sse_feed_result_schema, "text") => ("Result::Error", "1"),
        _ => return Err(error::syntax),
    };
    if tag.is_some_and(|tag| tag != expected_tag)
        || arity.is_some_and(|count| count != expected_arity)
    {
        return Err(error::syntax);
    }
    text.put(format_args!("    {opcode}"))?;
    for argument in [tag, arity, Some(layout), Some(payload)]
        .into_iter()
        .flatten()
    {
        text.put(format_args!(" {argument}"))?;
    }
    Ok(())
}
