//! Explicit host admission for the bounded bundled entropy edition.

use crate::{
    admit_with_limit, admitted_program, edition_syntax, encode_plan, error, parse_profile,
    telemetry_relay, validation_purpose, validation_workspace,
};

pub use crate::telemetry_relay::{
    maximum_decoded_bytes, maximum_edition_bytes, maximum_image_bytes,
};
pub const derivation_profile: u32 = 52;
pub(super) const entropy_edition_bytes: usize = 376 * 1024;
pub(super) const text_result: &str = "nil::std::core::Result<text,text>";

pub(super) fn parse<'a>(
    edition: &'a [u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
    purpose: validation_purpose,
) -> Result<(), error> {
    if edition.len() > crate::maximum_edition_bytes
        && edition.len() <= entropy_edition_bytes
        && edition.starts_with(b"# NIL Textual Module\n")
    {
        let candidate = workspace.parse_with_syntax(
            edition,
            parse_profile::choice_records,
            purpose,
            edition_syntax::text_bundled_entropy,
        );
        if candidate != Err(error::edition) {
            return candidate;
        }
    }
    telemetry_relay::parse(edition, scratch, workspace, purpose)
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
