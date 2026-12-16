//! Explicit admission for bounded Antimatter renderer preferences. Each
//! profile has a distinct object import and leaves prior setup grants intact.

use super::authority;

pub(super) const appearance_annotation: &str = "@intrinsic(\"antimatter.appearance_state.read\")";
pub(super) const appearance_header: &str =
    "function antimatter__state___appearance_state_read -> nil::std::core::Option<text>:";
pub(super) const appearance_body: &[&str] = &[
    "INTEROP_CALL intrinsic antimatter.appearance_state.read 0 nil::std::core::Option<text>",
    "RET",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum preference_kind {
    appearance,
}

impl preference_kind {
    pub const fn required_service(self) -> u64 {
        match self {
            Self::appearance => authority::appearance_state_read,
        }
    }
}

/// The textual renderer appearance query with one task-scoped object read.
pub mod appearance {
    use super::preference_kind;
    use crate::{
        admit_with_limit, admitted_program, encode_plan, error,
        setup_response::{mode, parse_response},
        validation_purpose, validation_workspace,
    };

    pub use crate::{maximum_edition_bytes, maximum_image_bytes};

    pub const derivation_profile: u32 = 57;

    /// Derive a package from the fully checked textual compiler edition.
    pub fn encode<'a>(
        edition: &'a [u8],
        output: &mut [u8],
        workspace: &mut validation_workspace<'a>,
    ) -> Result<usize, error> {
        parse_response(
            edition,
            workspace,
            validation_purpose::production,
            mode::preference(preference_kind::appearance),
        )?;
        encode_plan(edition, output, &workspace.plan, derivation_profile)
    }

    pub fn admit<'a, 'w>(
        image: &'a [u8],
        ceiling: u64,
        workspace: &'w mut validation_workspace<'a>,
    ) -> Result<admitted_program<'a, 'w>, error> {
        admit_with_limit(
            image,
            ceiling,
            workspace,
            derivation_profile,
            maximum_edition_bytes,
            |workspace, edition| {
                parse_response(
                    edition,
                    workspace,
                    validation_purpose::production,
                    mode::preference(preference_kind::appearance),
                )
            },
        )
    }
}
