//! Profile-19 class inheritance from at most two disjoint parent branches.
//!
//! Each parent extends at most one root, and no ancestor has two parents.
//! Inherited fields preserve their exact declarations. A name shared by both
//! branches, whether a field or a method, is refused. Method lookup keeps
//! the established rules for virtual dispatch and statically bound slots.

use super::{admitted_program, error, parse_profile, validation_workspace};

pub const derivation_profile: u32 = 19;

/// Validate completely before publishing any output bytes.
pub fn encode<'a>(
    edition: &'a [u8],
    output: &mut [u8],
    workspace: &mut validation_workspace<'a>,
) -> Result<usize, error> {
    super::encode_profile(edition, output, workspace, parse_profile::disjoint_classes)
}

pub fn admit<'a, 'w>(
    image: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<admitted_program<'a, 'w>, error> {
    super::admit_profile(image, ceiling, workspace, parse_profile::disjoint_classes)
}
