//! Profile-17 single-level inheritance and checked concrete virtual dispatch.
//!
//! Each class has an exact nominal record layout. A class view can be changed
//! only along a declared ancestor edge. Method metadata is checked before the
//! plan is exposed, including inherited fields and exact override signatures.
//! This profile admits only concrete classes and concrete virtual methods.

use super::{admitted_program, error, parse_profile, validation_workspace};

pub const derivation_profile: u32 = 17;

/// Validate completely before publishing any output bytes.
pub fn encode<'a>(
    edition: &'a [u8],
    output: &mut [u8],
    workspace: &mut validation_workspace<'a>,
) -> Result<usize, error> {
    super::encode_profile(edition, output, workspace, parse_profile::cross_language)
}

pub fn admit<'a, 'w>(
    image: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<admitted_program<'a, 'w>, error> {
    super::admit_profile(image, ceiling, workspace, parse_profile::cross_language)
}
