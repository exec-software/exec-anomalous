//! Explicit host admission for bounded context metadata and console interop.

use crate::{
    admit_with, admitted_program, binary_execution, edition_syntax, encode_plan, error,
    parse_profile, validation_purpose, validation_workspace,
};

pub use crate::binary_execution::maximum_decoded_bytes;
pub const derivation_profile: u32 = 45;

pub(super) fn parse<'a>(
    edition: &'a [u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
    purpose: validation_purpose,
) -> Result<(), error> {
    if edition.starts_with(b"NIL\0") {
        binary_execution::parse(
            edition,
            scratch,
            workspace,
            binary_execution::profile::v5_context_interop,
            purpose,
        )
    } else {
        workspace.parse_with_syntax(
            edition,
            parse_profile::choice_records,
            purpose,
            edition_syntax::binary_context_interop,
        )
    }
}

/// Validate an edition and derive a package bound to its exact source bytes.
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
    admit_with(
        image,
        ceiling,
        workspace,
        derivation_profile,
        |workspace, edition| parse(edition, scratch, workspace, validation_purpose::production),
    )
}
