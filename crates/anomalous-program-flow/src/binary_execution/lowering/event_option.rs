//! Exact binary representations of the bounded standard-library choices.

use super::{bounded_count, cursor, error, profile, writer};
use crate::choice_records::{
    bool_result_schema, bool_result_signature, choice, i64_result_schema, i64_result_signature,
    nildata_value, sse_event_array, sse_feed_result_schema, value_option_result_schema,
    value_option_result_signature, value_option_schema, value_option_signature,
};

pub(super) const event: &str = "nilweb::http::sse::sse_event";
pub(super) const schema: &str = "nil::std::core::Option<nilweb::http::sse::sse_event>";
pub(super) const signature: &str = "Option<nilweb::http::sse::sse_event>";
const chat_packet: &str = "antimatter::chat_protocol::Chat_packet";
pub(super) const chat_packet_result_schema: &str =
    "nil::std::core::Result<antimatter::chat_protocol::Chat_packet,text>";
pub(super) const chat_packet_result_signature: &str =
    "Result<antimatter::chat_protocol::Chat_packet,text>";
pub(super) const aliases: [&str; 2] = [
    "nilweb::http::sse::Option_nilweb__http__sse__sse_event_",
    "antimatter::main::Option_nilweb__http__sse__sse_event_",
];
pub(super) const value_aliases: [&str; 2] = [
    "antimatter::chat_protocol::Option_nil__std__nildata__Value_",
    "antimatter::main::Option_nil__std__nildata__Value_",
];
const maximum_value_alias_rows: usize = 4;

struct decoder_result {
    schema: &'static str,
    signature: &'static str,
    ok: &'static str,
}

const decoder_results: [decoder_result; 5] = [
    decoder_result {
        schema: "nil::std::core::Result<text,text>",
        signature: "Result<text,text>",
        ok: "text",
    },
    decoder_result {
        schema: "nil::std::core::Result<nil::std::nildata::Value,text>",
        signature: "Result<nil::std::nildata::Value,text>",
        ok: nildata_value,
    },
    decoder_result {
        schema: bool_result_schema,
        signature: bool_result_signature,
        ok: "bool",
    },
    decoder_result {
        schema: i64_result_schema,
        signature: i64_result_signature,
        ok: "i64",
    },
    decoder_result {
        schema: value_option_result_schema,
        signature: value_option_result_signature,
        ok: value_option_schema,
    },
];

pub(super) fn alias_index(name: &str) -> Option<usize> {
    aliases.iter().position(|alias| *alias == name)
}

pub(super) fn value_alias_index(name: &str) -> Option<usize> {
    value_aliases.iter().position(|alias| *alias == name)
}

pub(super) fn decoder_signature(name: &str) -> Option<&'static str> {
    if name == value_option_schema {
        return Some(value_option_signature);
    }
    decoder_results
        .iter()
        .find(|result| result.schema == name)
        .map(|result| result.signature)
}

pub(super) fn lower_schema(
    rows: &mut cursor<'_>,
    text: &mut writer<'_>,
    alias_records: [bool; aliases.len()],
    value_alias_records: [bool; value_aliases.len()],
    profile: profile,
) -> Result<(), error> {
    let previous_bound =
        3 + usize::from(profile.sse_feed()) + usize::from(profile.chat_packet_results());
    let decoder_bound = 1 + decoder_results.len() + maximum_value_alias_rows;
    let count = bounded_count(
        rows,
        previous_bound + usize::from(profile.chat_json_decoder()) * decoder_bound,
    )?;
    if count == 0 {
        return Ok(());
    }
    let mut canonical = false;
    let mut alias = None;
    let mut sse_option_rows = 0;
    let mut batch = false;
    let mut packet = false;
    let mut value_option = false;
    let mut value_alias = None;
    let mut value_alias_rows = 0;
    let mut decoder_seen = [false; decoder_results.len()];
    for _ in 0..count {
        let name = rows.string()?;
        let result = match name {
            sse_feed_result_schema if profile.sse_feed() => Some((&mut batch, sse_event_array)),
            chat_packet_result_schema if profile.chat_packet_results() => {
                Some((&mut packet, chat_packet))
            }
            _ if profile.chat_json_decoder() => decoder_results
                .iter()
                .position(|result| result.schema == name)
                .map(|index| (&mut decoder_seen[index], decoder_results[index].ok)),
            _ => None,
        };
        if let Some((seen, ok)) = result {
            if core::mem::replace(seen, true) {
                return Err(error::syntax);
            }
            read_choice(rows, choice::result(ok, "text"))?;
        } else if profile.chat_json_decoder() && name == value_option_schema {
            if core::mem::replace(&mut value_option, true) {
                return Err(error::syntax);
            }
            read_choice(rows, choice::option(nildata_value))?;
        } else if profile.chat_json_decoder()
            && let Some(index) = value_alias_index(name)
        {
            if value_alias_records[index]
                || value_alias
                    .replace(index)
                    .is_some_and(|prior| prior != index)
            {
                return Err(error::syntax);
            }
            value_alias_rows += 1;
            read_choice(rows, choice::option(nildata_value))?;
        } else {
            sse_option_rows += 1;
            if name == schema {
                if core::mem::replace(&mut canonical, true) {
                    return Err(error::syntax);
                }
            } else {
                let index = alias_index(name).ok_or(error::unsupported)?;
                if alias_records[index] || alias.replace(index).is_some_and(|prior| prior != index)
                {
                    return Err(error::syntax);
                }
            }
            read_choice(rows, choice::option(event))?;
        }
    }
    if sse_option_rows > 3 || value_alias_rows > maximum_value_alias_rows {
        return Err(error::limit);
    }
    if (alias.is_some() && !canonical) || (value_alias.is_some() && !value_option) {
        return Err(error::syntax);
    }
    text.put(format_args!("# Enum definitions\n"))?;
    // Alias rows describe the same choice, so only its exact canonical
    // declaration is lowered for the nominal layout resolver.
    if canonical {
        write_choice(text, schema, choice::option(event))?;
    }
    for (present, layout, ok) in [
        (batch, sse_feed_result_schema, sse_event_array),
        (packet, chat_packet_result_schema, chat_packet),
    ] {
        if present {
            write_choice(text, layout, choice::result(ok, "text"))?;
        }
    }
    if value_option {
        write_choice(text, value_option_schema, choice::option(nildata_value))?;
    }
    for (result, present) in decoder_results.iter().zip(decoder_seen) {
        if present {
            write_choice(text, result.schema, choice::result(result.ok, "text"))?;
        }
    }
    Ok(())
}

fn read_choice(rows: &mut cursor<'_>, choice: choice<'_>) -> Result<(), error> {
    if rows.u32()? != 2 {
        return Err(error::syntax);
    }
    for (variant, payload) in choice.variants() {
        if rows.string()? != variant || rows.string()? != payload.unwrap_or("") {
            return Err(error::syntax);
        }
    }
    Ok(())
}

fn write_choice(text: &mut writer<'_>, layout: &str, choice: choice<'_>) -> Result<(), error> {
    text.put(format_args!("enum {layout}\n"))?;
    for (variant, payload) in choice.variants() {
        text.put(format_args!("    {variant}"))?;
        if let Some(payload) = payload {
            text.put(format_args!(": {}", lowered_payload(payload)))?;
        }
        text.put(format_args!("\n"))?;
    }
    text.put(format_args!("end enum\n"))
}

fn lowered_payload(payload: &str) -> &str {
    if payload == value_option_schema {
        value_option_signature
    } else {
        payload
    }
}

pub(super) fn lower_instruction(
    rows: &mut cursor<'_>,
    text: &mut writer<'_>,
    opcode: &str,
    count: u32,
    profile: profile,
) -> Result<(), error> {
    let (tag, arity) = match (opcode, count) {
        ("NEW_VARIANT", 4) => (Some(rows.string()?), Some(rows.string()?)),
        ("IS_VARIANT", 3) => (Some(rows.string()?), None),
        ("UNWRAP_VARIANT", 3) => (None, Some(rows.string()?)),
        _ => return Err(error::syntax),
    };
    let layout = rows.string()?;
    let shape = match layout {
        schema => choice::option(event),
        sse_feed_result_schema if profile.sse_feed() => choice::result(sse_event_array, "text"),
        chat_packet_result_schema if profile.chat_packet_results() => {
            choice::result(chat_packet, "text")
        }
        value_option_schema if profile.chat_json_decoder() => choice::option(nildata_value),
        _ if profile.chat_json_decoder() => {
            let definition = decoder_results
                .iter()
                .find(|result| result.schema == layout)
                .ok_or(error::unsupported)?;
            choice::result(definition.ok, "text")
        }
        _ => return Err(error::unsupported),
    };
    let variants = shape.variants();
    let expected = if let Some(tag) = tag {
        Some(
            variants
                .iter()
                .find(|(name, _)| tag.split_once("::") == Some((shape.tag(), *name)))
                .ok_or(error::unsupported)?
                .1,
        )
    } else {
        None
    };
    let payload = rows.string()?;
    let expected = match expected {
        Some(expected) => expected,
        None if variants
            .iter()
            .any(|(_, expected)| *expected == Some(payload)) =>
        {
            Some(payload)
        }
        None => return Err(error::syntax),
    };
    if payload != expected.unwrap_or("void")
        || arity.is_some_and(|count| count != if expected.is_some() { "1" } else { "0" })
    {
        return Err(error::syntax);
    }
    text.put(format_args!("    {opcode}"))?;
    for argument in [tag, arity, Some(layout), Some(lowered_payload(payload))]
        .into_iter()
        .flatten()
    {
        text.put(format_args!(" {argument}"))?;
    }
    Ok(())
}
