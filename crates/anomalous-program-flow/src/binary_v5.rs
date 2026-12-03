//! Bounded binary decoding for host admission. The derivation tag and identity
//! always bind the binary edition. The decoded representation is private to
//! validation and cannot supply a caller-authored manifest or effect grant.

use super::{
    admit_with, admitted_program, encode_plan, error, line_origin, maximum_edition_bytes,
    parse_profile, validation_purpose, validation_workspace,
};

mod lowering;

#[cfg(test)]
mod admission_tests;

pub const derivation_profile: u32 = 21;
pub const maximum_decoded_bytes: usize = maximum_edition_bytes;

/// Derive a package for the original binary edition after complete validation.
/// Scratch storage is borrowed for as long as the workspace may retain the plan.
pub fn encode<'a>(
    edition: &[u8],
    output: &mut [u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
) -> Result<usize, error> {
    workspace.reset();
    parse(edition, scratch, workspace, validation_purpose::production)?;
    encode_plan(edition, output, &workspace.plan, derivation_profile)
}

/// Recheck the original packaged binary against its manifest and trusted ceiling.
/// The witness also borrows the decoded storage used to construct its plan.
pub fn admit<'a, 'w>(
    image: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<admitted_program<'a, 'w>, error> {
    admit_with(
        image,
        ceiling,
        workspace,
        derivation_profile,
        |workspace, edition| parse(edition, scratch, workspace, validation_purpose::production),
    )
}

pub(super) fn parse<'a>(
    edition: &[u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
    purpose: validation_purpose,
) -> Result<(), error> {
    let capacity = scratch.len().min(maximum_decoded_bytes);
    let decoded = lowering::lower(edition, &mut scratch[..capacity])?;
    workspace.parse_with_lines(
        decoded,
        parse_profile::choice_records,
        purpose,
        line_origin::binary_source,
    )
}
