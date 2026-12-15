//! Profile 22 admits the bounded executable subset of binary NIL v3.

use crate::binary_execution::profile;
use crate::{admitted_program, binary_execution, error, validation_workspace};

pub use crate::binary_execution::maximum_decoded_bytes;

pub const derivation_profile: u32 = profile::v3.derivation_profile();

/// Derive a package for the original binary edition after complete validation.
/// Scratch storage is borrowed for as long as the workspace may retain the plan.
pub fn encode<'a>(
    edition: &[u8],
    output: &mut [u8],
    scratch: &'a mut [u8],
    workspace: &mut validation_workspace<'a>,
) -> Result<usize, error> {
    binary_execution::encode(edition, output, scratch, workspace, profile::v3)
}

/// Recheck the original packaged binary against its manifest and trusted ceiling.
/// The witness also borrows the decoded storage used to construct its plan.
pub fn admit<'a, 'w>(
    image: &'a [u8],
    ceiling: u64,
    scratch: &'a mut [u8],
    workspace: &'w mut validation_workspace<'a>,
) -> Result<admitted_program<'a, 'w>, error> {
    binary_execution::admit(image, ceiling, scratch, workspace, profile::v3)
}
