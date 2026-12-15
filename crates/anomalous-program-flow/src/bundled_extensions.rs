//! Explicit host admission for the authenticated bundled extension-method slice.

use crate::{
    admit_with_limit, admitted_program, bundled_byte_access, edition_syntax, encode_plan, error,
    parse_profile, validation_purpose, validation_workspace,
};

pub use crate::bundled_byte_access::maximum_decoded_bytes;
pub const derivation_profile: u32 = 49;
pub const maximum_edition_bytes: usize = 416 * 1024;
pub const maximum_image_bytes: usize = crate::image_header_bytes
    + crate::manifest_header_bytes
    + crate::maximum_intent_bytes
    + maximum_edition_bytes;

pub(super) fn parse<'a>(
    edition: &'a [u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
    purpose: validation_purpose,
) -> Result<(), error> {
    if edition.len() > crate::maximum_edition_bytes
        && edition.len() <= maximum_edition_bytes
        && edition.starts_with(b"# NIL Textual Module\n")
    {
        let candidate = workspace.parse_with_syntax(
            edition,
            parse_profile::choice_records,
            purpose,
            edition_syntax::text_bundled_extensions,
        );
        if candidate != Err(error::edition) {
            return candidate;
        }
    }
    bundled_byte_access::parse(edition, scratch, workspace, purpose)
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
