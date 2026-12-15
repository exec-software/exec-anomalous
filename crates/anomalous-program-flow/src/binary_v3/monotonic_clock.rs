//! Explicit v3 admission for the bounded monotonic clock service.

use crate::binary_execution::profile;
use crate::{admitted_program, binary_execution, error, validation_workspace};

pub use super::genuine_json_sse::{
    maximum_decoded_bytes, maximum_edition_bytes, maximum_image_bytes,
};

pub const derivation_profile: u32 = profile::v3_monotonic_clock.derivation_profile();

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
        profile::v3_monotonic_clock,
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
        profile::v3_monotonic_clock,
    )
}
