//! Explicit host admission for the authenticated bundled guide constructs.

use crate::{
    admit_with_limit, admitted_program, bundled_extensions, edition_syntax, encode_plan, error,
    parse_profile, validation_purpose, validation_workspace,
};

pub use crate::bundled_extensions::{
    maximum_decoded_bytes, maximum_edition_bytes, maximum_image_bytes,
};
pub const derivation_profile: u32 = 50;
pub(super) const guide_edition_bytes: usize = 256 * 1024;

pub(super) fn parse<'a>(
    edition: &'a [u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
    purpose: validation_purpose,
) -> Result<(), error> {
    if edition.len() > crate::maximum_edition_bytes
        && edition.len() <= guide_edition_bytes
        && edition.starts_with(b"# NIL Textual Module\n")
    {
        let candidate = workspace.parse_with_syntax(
            edition,
            parse_profile::choice_records,
            purpose,
            edition_syntax::text_bundled_guide_constructs,
        );
        if candidate != Err(error::edition) {
            return candidate;
        }
    }
    bundled_extensions::parse(edition, scratch, workspace, purpose)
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
