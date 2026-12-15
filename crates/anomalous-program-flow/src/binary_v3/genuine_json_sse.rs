//! Explicit v3 admission for the bounded JSON and SSE pipeline.

use crate::binary_execution::profile;
use crate::{admitted_program, binary_execution, error, validation_workspace};

pub const maximum_edition_bytes: usize = crate::genuine_sse_edition_bytes;
pub const maximum_decoded_bytes: usize = crate::genuine_sse_decoded_bytes;
pub const maximum_image_bytes: usize = crate::image_header_bytes
    + crate::manifest_header_bytes
    + crate::maximum_intent_bytes
    + maximum_edition_bytes;
pub const derivation_profile: u32 = profile::v3_genuine_json_sse.derivation_profile();

/// Derive a package for the exact v3 input after validating the complete edition.
pub fn encode<'a>(
    edition: &'a [u8],
    output: &mut [u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
) -> Result<usize, error> {
    binary_execution::encode(
        edition,
        output,
        scratch,
        workspace,
        profile::v3_genuine_json_sse,
    )
}

/// Check the exact packaged edition, its derived authority and the caller's ceiling.
pub fn admit<'a, 'w>(
    image: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<admitted_program<'a, 'w>, error> {
    binary_execution::admit(
        image,
        ceiling,
        scratch,
        workspace,
        profile::v3_genuine_json_sse,
    )
}
