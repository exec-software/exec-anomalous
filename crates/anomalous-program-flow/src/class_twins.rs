//! Profile-18 abstract method contracts, nonvirtual methods and transitive
//! class views over a single-parent chain of at most two edges.
//!
//! A call consumes the exact declared static signature, including the receiver
//! view. A virtual slot selects a body from the concrete receiver class; a
//! nonvirtual slot uses its checked declaration. Concrete classes must satisfy
//! every inherited abstract method, and an abstract class cannot be allocated.

use super::{admitted_program, error, parse_profile, validation_workspace};

pub const derivation_profile: u32 = 18;

/// Validate completely before publishing any output bytes.
pub fn encode<'a>(
    edition: &'a [u8],
    output: &mut [u8],
    workspace: &mut validation_workspace<'a>,
) -> Result<usize, error> {
    super::encode_profile(edition, output, workspace, parse_profile::class_twins)
}

pub fn admit<'a, 'w>(
    image: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<admitted_program<'a, 'w>, error> {
    super::admit_profile(image, ceiling, workspace, parse_profile::class_twins)
}
