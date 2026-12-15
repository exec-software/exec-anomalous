//! Explicit host admission for the bounded unbundled telemetry relay edition.

use crate::{
    admit_with_limit, admitted_program, bundled_guide_constructs, edition_syntax, encode_plan,
    error, parse_profile, record_identifier, validation_purpose, validation_workspace,
};

pub use crate::bundled_guide_constructs::{
    maximum_decoded_bytes, maximum_edition_bytes, maximum_image_bytes,
};
pub const derivation_profile: u32 = 51;
pub(super) const telemetry_edition_bytes: usize = 128 * 1024;

pub(super) fn book(text: &str) -> Option<&str> {
    let text = text.strip_prefix("# NIL Textual Module\nmodule root\n")?;
    let book = text
        .lines()
        .find_map(|line| line.strip_prefix("struct ")?.strip_suffix("::frame_header"))?;
    if !book.contains("::") || record_identifier(book).is_err() {
        return None;
    }
    text.lines()
        .any(|line| {
            line.strip_prefix("class ")
                .and_then(|line| line.strip_suffix("::sink 1"))
                == Some(book)
        })
        .then_some(book)
}

pub(super) fn parse<'a>(
    edition: &'a [u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
    purpose: validation_purpose,
) -> Result<(), error> {
    if edition.len() <= telemetry_edition_bytes
        && core::str::from_utf8(edition).ok().and_then(book).is_some()
    {
        return workspace.parse_with_syntax(
            edition,
            parse_profile::choice_records,
            purpose,
            edition_syntax::text_telemetry_relay,
        );
    }
    bundled_guide_constructs::parse(edition, scratch, workspace, purpose)
}

/// Validate an edition and derive an image bound to its exact source bytes.
pub fn encode<'a>(
    edition: &'a [u8],
    output: &mut [u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
) -> Result<usize, error> {
    parse(edition, scratch, workspace, validation_purpose::production)?;
    encode_plan(edition, output, &workspace.plan, derivation_profile)
}

/// Recheck the tagged edition and its required services against the caller's ceiling.
pub fn admit<'a, 'w>(
    image: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<admitted_program<'a, 'w>, error> {
    admit_with_limit(
        image,
        ceiling,
        workspace,
        derivation_profile,
        maximum_edition_bytes,
        |workspace, edition| parse(edition, scratch, workspace, validation_purpose::production),
    )
}
