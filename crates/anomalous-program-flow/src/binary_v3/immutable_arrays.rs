//! Bounded v3 execution with immutable integer and text arrays.

use crate::binary_execution::profile;
use crate::{admitted_program, binary_execution, error, validation_workspace};

pub use crate::binary_execution::maximum_decoded_bytes;

pub const derivation_profile: u32 = profile::v3_immutable_arrays.derivation_profile();

/// Derive a package for the exact v3 input after validating the complete edition.
pub fn encode<'a>(
    edition: &[u8],
    output: &mut [u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
) -> Result<usize, error> {
    binary_execution::encode(
        edition,
        output,
        scratch,
        workspace,
        profile::v3_immutable_arrays,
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
        profile::v3_immutable_arrays,
    )
}
