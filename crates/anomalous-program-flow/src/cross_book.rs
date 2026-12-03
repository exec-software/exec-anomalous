//! Profile-16 text record fields, empty concrete class declarations and
//! boolean output through builtin console calls.
//!
//! A class declaration marks one exact, previously declared record layout.
//! The empty concrete form uses the same nominal layout for all its field
//! accesses and calls. Abstract classes, bases and methods are unsupported.
//! A compiler record field spelled `String` holds a typed text value. The
//! console fallback accepts booleans; other console forms keep their existing
//! kinds and every output still requires console authority.

use super::{admitted_program, error, parse_profile, validation_workspace};

pub const derivation_profile: u32 = 16;

/// Validate completely before publishing any output bytes.
pub fn encode<'a>(
    edition: &'a [u8],
    output: &mut [u8],
    workspace: &mut validation_workspace<'a>,
) -> Result<usize, error> {
    super::encode_profile(edition, output, workspace, parse_profile::cross_book)
}

pub fn admit<'a, 'w>(
    image: &'a [u8],
    ceiling: u64,
    workspace: &'w mut validation_workspace<'a>,
) -> Result<admitted_program<'a, 'w>, error> {
    super::admit_profile(image, ceiling, workspace, parse_profile::cross_book)
}
