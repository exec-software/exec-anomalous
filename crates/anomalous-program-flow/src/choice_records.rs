//! Profile-20 typed standard-library choices in record fields and functions.
//!
//! Canonical Option and Result layouts carry i64, text or exact nominal
//! records. The compiler uses qualified schema names, short signature names,
//! and the spelling `String` for text within a record field declaration.
//! Typed unwrap checks the requested payload shape at execution. This profile
//! also admits homogeneous text equality through CMP_EQ.

use super::{
    admitted_program, edition_syntax, error, maximum_name_bytes, parse_profile, record_identifier,
    reserved_record_name, validation_workspace,
};

pub const derivation_profile: u32 = 20;

pub(super) const sse_event: &str = "nilweb::http::sse::sse_event";
pub(super) const sse_event_array: &str = "array<nilweb::http::sse::sse_event>";
pub(super) const sse_option_signature: &str = "Option<nilweb::http::sse::sse_event>";
pub(super) const sse_result_signature: &str = "Result<Option<nilweb::http::sse::sse_event>,text>";
pub(super) const sse_result_schema: &str =
    "nil::std::core::Result<Option<nilweb::http::sse::sse_event>,text>";
const sse_result: choice<'static> = choice::result(sse_option_signature, "text");
pub(super) const sse_feed_result_signature: &str =
    "Result<array<nilweb::http::sse::sse_event>,text>";
pub(super) const sse_feed_result_schema: &str =
    "nil::std::core::Result<array<nilweb::http::sse::sse_event>,text>";
const sse_feed_result: choice<'static> = choice::result(sse_event_array, "text");
pub(super) const nildata_value: &str = "nil::std::nildata::Value";
#[cfg(any(not(target_os = "none"), feature = "native_setup"))]
pub(super) const value_option_schema: &str = "nil::std::core::Option<nil::std::nildata::Value>";
pub(super) const value_option_signature: &str = "Option<nil::std::nildata::Value>";
pub(super) const value_option_result_schema: &str =
    "nil::std::core::Result<nil::std::core::Option<nil::std::nildata::Value>,text>";
pub(super) const value_option_result_signature: &str =
    "Result<Option<nil::std::nildata::Value>,text>";
pub(super) const bool_result_schema: &str = "nil::std::core::Result<bool,text>";
pub(super) const bool_result_signature: &str = "Result<bool,text>";
pub(super) const i64_result_schema: &str = "nil::std::core::Result<i64,text>";
#[cfg(not(target_os = "none"))]
pub(super) const i64_result_signature: &str = "Result<i64,text>";
const value_option_result: choice<'static> = choice::result(value_option_signature, "text");
#[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
pub(super) const text_option_signature: &str = "Option<text>";
#[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
const text_option_result: choice<'static> = choice::result(text_option_signature, "text");

#[cfg(any(not(target_os = "none"), feature = "native_setup"))]
pub(super) fn normalized_payload(value: &str, syntax: edition_syntax) -> &str {
    match value {
        value_option_schema if syntax.setup_response() => value_option_signature,
        #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
        "nil::std::core::Option<text>" if syntax.desktop_preference() => text_option_signature,
        _ => value,
    }
}

const bool_result: choice<'static> = choice::result("bool", "text");

/// Validate completely before publishing any output bytes.
pub fn encode<'a>(
    edition: &'a [u8],
    output: &mut [u8],
    workspace: &mut validation_workspace<'a>,
) -> Result<usize, error> {
    super::encode_profile(edition, output, workspace, parse_profile::choice_records)
}

pub fn admit<'a, 'w>(
    image: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<admitted_program<'a, 'w>, error> {
    super::admit_profile(image, ceiling, workspace, parse_profile::choice_records)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum choice<'a> {
    option(&'a str),
    result(&'a str, &'a str),
}

impl<'a> choice<'a> {
    pub(super) const fn tag(self) -> &'static str {
        match self {
            Self::option(_) => "Option",
            Self::result(_, _) => "Result",
        }
    }

    pub(super) const fn variants(self) -> [(&'static str, Option<&'a str>); 2] {
        match self {
            Self::option(value) => [("Some", Some(value)), ("None", None)],
            Self::result(ok, error) => [("Ok", Some(ok)), ("Error", Some(error))],
        }
    }
}

pub(super) fn schema(name: &str, syntax: edition_syntax) -> Result<Option<choice<'_>>, error> {
    #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
    if syntax.conversation_save() && name == super::preference_response::conversation_save::result {
        return Ok(Some(choice::result(
            super::preference_response::conversation_save::array,
            "text",
        )));
    }
    #[cfg(not(target_os = "none"))]
    if syntax.bundled_stdlib_map()
        && let Some(payload) = super::bundled_stdlib_map::option_payload(name)
    {
        if name.len() > maximum_name_bytes {
            return Err(error::limit);
        }
        return Ok(Some(choice::option(payload)));
    }
    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    if syntax.desktop_preference()
        && name == "nil::std::core::Result<nil::std::core::Option<text>,text>"
    {
        return Ok(Some(text_option_result));
    }
    if syntax.chat_json_decoder() || syntax.setup_response() {
        match name {
            value_option_result_schema => return Ok(Some(value_option_result)),
            bool_result_schema => return Ok(Some(bool_result)),
            _ => {}
        }
    }
    #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
    if syntax.sidebar_preference() && name == super::preference_response::sidebar::project_result {
        return Ok(Some(choice::result(
            super::preference_response::sidebar::project_array,
            "text",
        )));
    }
    if syntax.bundled_file_time() && name == bool_result_schema {
        return Ok(Some(bool_result));
    }
    if syntax.sse_process_line() && name == sse_result_schema {
        return Ok(Some(sse_result));
    }
    if syntax.sse_feed() && name == sse_feed_result_schema {
        return Ok(Some(sse_feed_result));
    }
    let Some(short) = name.strip_prefix("nil::std::core::") else {
        return Ok(None);
    };
    let result = parse(short, false)?;
    if result.is_some() && name.len() > maximum_name_bytes {
        return Err(error::limit);
    }
    Ok(result)
}

pub(super) fn signature(name: &str, syntax: edition_syntax) -> Result<Option<choice<'_>>, error> {
    #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
    if syntax.conversation_save()
        && name == super::preference_response::conversation_save::signature
    {
        return Ok(Some(choice::result(
            super::preference_response::conversation_save::array,
            "text",
        )));
    }
    #[cfg(not(target_os = "none"))]
    if syntax.bundled_entropy()
        && matches!(
            name,
            super::bundled_entropy::text_result | i64_result_schema
        )
    {
        return schema(name, syntax);
    }
    if syntax.bundled_file_time() {
        match name {
            bool_result_schema | i64_result_schema => return schema(name, syntax),
            bool_result_signature => return Ok(Some(bool_result)),
            _ => {}
        }
    }
    if syntax.setup_response() && name.starts_with("nil::std::core::") {
        return schema(name, syntax);
    }
    if syntax.chat_json_decoder() || syntax.setup_response() {
        match name {
            value_option_result_signature => return Ok(Some(value_option_result)),
            bool_result_signature => return Ok(Some(bool_result)),
            _ => {}
        }
    }
    if syntax.sse_process_line() && name == sse_result_signature {
        return Ok(Some(sse_result));
    }
    if syntax.sse_feed() && name == sse_feed_result_signature {
        return Ok(Some(sse_feed_result));
    }
    parse(name, false)
}

pub(super) fn field(name: &str) -> Result<Option<choice<'_>>, error> {
    parse(name, true)
}

fn parse(name: &str, field: bool) -> Result<Option<choice<'_>>, error> {
    let result = if let Some(value) = name.strip_prefix("Option<") {
        choice::option(payload(
            value.strip_suffix('>').ok_or(error::syntax)?,
            field,
        )?)
    } else if let Some(values) = name.strip_prefix("Result<") {
        let (ok, failed) = values
            .strip_suffix('>')
            .and_then(|inner| inner.split_once(if field { ", " } else { "," }))
            .ok_or(error::syntax)?;
        choice::result(payload(ok, field)?, payload(failed, field)?)
    } else {
        return Ok(None);
    };
    if name.len() > maximum_name_bytes {
        return Err(error::limit);
    }
    Ok(Some(result))
}

fn payload(name: &str, field: bool) -> Result<&str, error> {
    match name {
        "i64" => Ok("i64"),
        "text" if !field => Ok("text"),
        "String" if field => Ok("text"),
        _ => {
            record_identifier(name)?;
            if reserved_record_name(name) {
                return Err(error::unsupported);
            }
            Ok(name)
        }
    }
}
