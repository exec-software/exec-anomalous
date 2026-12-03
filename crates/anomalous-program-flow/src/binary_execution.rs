//! Common executable lowering and admission for the bounded binary profiles.

use super::binary_framing::version;
use super::{
    admit_with, admitted_program, encode_plan, error, line_origin, maximum_edition_bytes,
    parse_profile, validation_purpose, validation_workspace,
};

mod lowering;

#[cfg(test)]
mod admission_tests;

pub const maximum_decoded_bytes: usize = maximum_edition_bytes;

pub(super) const fn derivation_profile(format: version) -> u32 {
    match format {
        version::v3 => 22,
        version::v5 => 21,
    }
}

pub(super) fn encode<'a>(
    edition: &[u8],
    output: &mut [u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
    format: version,
) -> Result<usize, error> {
    workspace.reset();
    parse(
        edition,
        scratch,
        workspace,
        format,
        validation_purpose::production,
    )?;
    encode_plan(edition, output, &workspace.plan, derivation_profile(format))
}

pub(super) fn admit<'a, 'w>(
    image: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
    format: version,
) -> Result<admitted_program<'a, 'w>, error> {
    admit_with(
        image,
        ceiling,
        workspace,
        derivation_profile(format),
        |workspace, edition| {
            parse(
                edition,
                scratch,
                workspace,
                format,
                validation_purpose::production,
            )
        },
    )
}

pub(super) fn parse<'a>(
    edition: &[u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
    format: version,
    purpose: validation_purpose,
) -> Result<(), error> {
    let capacity = scratch.len().min(maximum_decoded_bytes);
    let decoded = lowering::lower(edition, &mut scratch[..capacity], format)?;
    workspace.parse_with_lines(
        decoded,
        parse_profile::choice_records,
        purpose,
        line_origin::binary_source,
    )
}
