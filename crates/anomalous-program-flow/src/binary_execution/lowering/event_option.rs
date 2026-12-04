//! Exact binary representation of the SSE event choice and compiler aliases.

use super::{bounded_count, cursor, error, writer};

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
) -> Result<(), error> {
    let count = bounded_count(rows, 3)?;
    if count == 0 {
        return Ok(());
    }
    let mut canonical = false;
    let mut alias = None;
    for _ in 0..count {
        let name = rows.string()?;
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
    if !canonical {
        return Err(error::syntax);
    }
    // These wire aliases represent the same choice. Lower a single layout
    // so the existing choice validator checks one nominal payload kind.
    text.put(format_args!(
        "# Enum definitions\nenum {schema}\n    Some: {event}\n    None\nend enum\n"
    ))
}

pub(super) fn lower_instruction(
    rows: &mut cursor<'_>,
    text: &mut writer<'_>,
    opcode: &str,
    count: u32,
) -> Result<(), error> {
    let (tag, arity) = match (opcode, count) {
        ("NEW_VARIANT", 4) => (Some(rows.string()?), Some(rows.string()?)),
        ("IS_VARIANT", 3) => (Some(rows.string()?), None),
        ("UNWRAP_VARIANT", 3) => (None, Some(rows.string()?)),
        _ => return Err(error::syntax),
    };
    if rows.string()? != schema
        || tag.is_some_and(|tag| !matches!(tag, "Option::Some" | "Option::None"))
    {
        return Err(error::unsupported);
    }
    let payload = rows.string()?;
    let (expected_tag, expected_arity) = match payload {
        event => ("Option::Some", "1"),
        "void" if tag.is_some() => ("Option::None", "0"),
        _ => return Err(error::syntax),
    };
    if tag.is_some_and(|tag| tag != expected_tag)
        || arity.is_some_and(|count| count != expected_arity)
    {
        return Err(error::syntax);
    }
    text.put(format_args!("    {opcode}"))?;
    for argument in [tag, arity, Some(schema), Some(payload)]
        .into_iter()
        .flatten()
    {
        text.put(format_args!(" {argument}"))?;
    }
    Ok(())
}
