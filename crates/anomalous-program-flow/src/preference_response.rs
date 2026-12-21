//! Explicit admission for bounded Antimatter renderer preferences. Each
//! profile has a distinct object import and leaves prior setup grants intact.

use super::authority;

#[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
pub mod conversation_save;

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
    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    desktop,
    #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
    sidebar,
    #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
    conversation,
}

impl preference_kind {
    pub const fn required_service(self) -> u64 {
        match self {
            Self::appearance => authority::appearance_state_read,
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            Self::desktop => authority::desktop_state_read,
            #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
            Self::sidebar => authority::sidebar_state_read,
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
            Self::conversation => authority::conversation_state_read,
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

/// Admission for the complete textual renderer desktop preferences query.
#[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
pub mod desktop {
    use super::preference_kind;
    use crate::{
        admit_with_limit, admitted_program, encode_plan, error, image_header_bytes,
        manifest_header_bytes, maximum_intent_bytes,
        setup_response::{mode, parse_response},
        validation_purpose, validation_workspace,
    };

    pub const derivation_profile: u32 = 58;
    pub const maximum_edition_bytes: usize = 192 * 1024;
    pub const maximum_image_bytes: usize =
        image_header_bytes + manifest_header_bytes + maximum_intent_bytes + maximum_edition_bytes;
    pub(crate) const wrapper_slots: usize = 8;
    pub(crate) const convert_slot: usize = 3;
    pub(crate) const char_code_slot: usize = 4;
    pub(crate) const char_from_code_slot: usize = 5;
    pub(crate) const byte_at_slot: usize = 6;
    pub(crate) const from_byte_slot: usize = 7;
    pub(crate) const byte_upper: &str = "nil__std__text__to_upper_impl";

    struct wrapper_contract {
        annotation: &'static str,
        header: &'static str,
        body: &'static [&'static str],
    }

    const wrappers: [wrapper_contract; wrapper_slots - 2] = [
        wrapper_contract {
            annotation: "@intrinsic(\"antimatter.desktop_state.read\")",
            header: "function antimatter__state___desktop_state_read -> nil::std::core::Option<text>:",
            body: &[
                "INTEROP_CALL intrinsic antimatter.desktop_state.read 0 nil::std::core::Option<text>",
                "RET",
            ],
        },
        wrapper_contract {
            annotation: "@intrinsic(\"convert.try_to_i64\")",
            header: "function nil__std__core___convert_try_to_i64(value: text) -> nil::std::core::Result<i64,text>:",
            body: &[
                "STORE_LOCAL value",
                "LOAD_LOCAL value",
                "INTEROP_CALL intrinsic convert.try_to_i64 1 nil::std::core::Result<i64,text>",
                "RET",
            ],
        },
        wrapper_contract {
            annotation: "@interop(\"runtime\")",
            header: "function nil__std__text___char_code(c: text) -> i32:",
            body: &[
                "STORE_LOCAL c",
                "LOAD_LOCAL c",
                "INTEROP_CALL runtime _char_code 1 i64 String",
                "RET",
            ],
        },
        wrapper_contract {
            annotation: "@interop(\"runtime\")",
            header: "function nil__std__text___char_from_code(code: i32) -> text:",
            body: &[
                "STORE_LOCAL code",
                "LOAD_LOCAL code",
                "CAST i32",
                "STORE_LOCAL code",
                "LOAD_LOCAL code",
                "INTEROP_CALL runtime _char_from_code 1 text i32",
                "RET",
            ],
        },
        wrapper_contract {
            annotation: "@intrinsic(\"text.byte_at\")",
            header: "function nil__std__text__byte_at(s: text, index: i64) -> i64:",
            body: &[
                "STORE_LOCAL index",
                "STORE_LOCAL s",
                "LOAD_LOCAL index",
                "CAST i64",
                "STORE_LOCAL index",
                "LOAD_LOCAL s",
                "LOAD_LOCAL index",
                "INTEROP_CALL intrinsic text.byte_at 2 i64",
                "RET",
            ],
        },
        wrapper_contract {
            annotation: "@intrinsic(\"text.from_byte\")",
            header: "function nil__std__text__from_byte(code: i64) -> text:",
            body: &[
                "STORE_LOCAL code",
                "LOAD_LOCAL code",
                "CAST i64",
                "STORE_LOCAL code",
                "LOAD_LOCAL code",
                "INTEROP_CALL intrinsic text.from_byte 1 i64",
                "RET",
            ],
        },
    ];

    pub(crate) fn wrapper(
        annotation: &str,
        header: &str,
    ) -> Option<(usize, &'static str, &'static [&'static str])> {
        wrappers
            .iter()
            .enumerate()
            .find(|(_, wrapper)| wrapper.annotation == annotation && wrapper.header == header)
            .map(|(index, wrapper)| (index + 2, wrapper.header, wrapper.body))
    }

    pub fn encode<'a>(
        edition: &'a [u8],
        output: &mut [u8],
        workspace: &mut validation_workspace<'a>,
    ) -> Result<usize, error> {
        parse_response(
            edition,
            workspace,
            validation_purpose::production,
            mode::preference(preference_kind::desktop),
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
                    mode::preference(preference_kind::desktop),
                )
            },
        )
    }
    #[cfg(test)]
    pub(crate) fn test_wrappers()
    -> impl Iterator<Item = (&'static str, &'static str, &'static [&'static str])> {
        wrappers
            .iter()
            .map(|wrapper| (wrapper.annotation, wrapper.header, wrapper.body))
    }
}

/// Admission of the read-only Antimatter sidebar query.
#[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
pub mod sidebar {
    use super::{desktop, preference_kind};
    use crate::{
        admit_with_limit, admitted_program, encode_plan, error, image_header_bytes,
        manifest_header_bytes, maximum_intent_bytes,
        setup_response::{mode, parse_response},
        validation_purpose, validation_workspace,
    };

    pub const derivation_profile: u32 = 59;
    pub const maximum_edition_bytes: usize = 112 * 1024;
    pub const maximum_image_bytes: usize =
        image_header_bytes + manifest_header_bytes + maximum_intent_bytes + maximum_edition_bytes;

    pub(crate) const maximum_blocks: usize = 448;
    pub(crate) const aliases: usize = 5;
    pub(crate) const wrapper_slots: usize = 5;
    pub(crate) const convert_slot: usize = 3;
    pub(crate) const byte_at_slot: usize = 4;
    pub(crate) const intent: &str = "Read the scoped Antimatter sidebar state.";
    pub(crate) const default_key: &str = "antimatter::sidebar::default_sidebar";
    pub(crate) const state_annotation: &str = "@intrinsic(\"antimatter.sidebar_state.read\")";
    pub(crate) const state_header: &str =
        "function antimatter__state___sidebar_state_read -> nil::std::core::Option<text>:";
    pub(crate) const state_body: &[&str] = &[
        "INTEROP_CALL intrinsic antimatter.sidebar_state.read 0 nil::std::core::Option<text>",
        "RET",
    ];
    pub(crate) const project_entry: &str = "antimatter::sidebar::Project_entry";
    pub(crate) const project_array: &str = "array<antimatter::sidebar::Project_entry>";
    pub(crate) const project_result: &str =
        "nil::std::core::Result<array<antimatter::sidebar::Project_entry>,text>";

    pub(crate) fn wrapper(
        annotation: &str,
        header: &str,
    ) -> Option<(usize, &'static str, &'static [&'static str])> {
        let (slot, header, body) = desktop::wrapper(annotation, header)?;
        Some((wrapper_slot(slot)?, header, body))
    }

    pub(crate) const fn wrapper_slot(slot: usize) -> Option<usize> {
        match slot {
            desktop::convert_slot => Some(convert_slot),
            desktop::byte_at_slot => Some(byte_at_slot),
            _ => None,
        }
    }

    pub fn encode<'a>(
        edition: &'a [u8],
        output: &mut [u8],
        workspace: &mut validation_workspace<'a>,
    ) -> Result<usize, error> {
        parse_response(
            edition,
            workspace,
            validation_purpose::production,
            mode::preference(preference_kind::sidebar),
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
                    mode::preference(preference_kind::sidebar),
                )
            },
        )
    }
}

/// Admission for the read-only Antimatter conversation snapshot query.
#[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
pub mod conversation {
    use super::{desktop, preference_kind};
    use crate::{
        admit_with_limit, admitted_program, encode_plan, error,
        setup_response::{mode, parse_response},
        validation_purpose, validation_workspace,
    };

    pub use crate::{maximum_edition_bytes, maximum_image_bytes};

    pub const derivation_profile: u32 = 60;
    pub(crate) const aliases: usize = 2;
    pub(crate) const wrapper_slots: usize = 4;
    pub(crate) const intent: &str = "Read the scoped Antimatter conversation state.";
    pub(crate) const state_annotation: &str = "@intrinsic(\"antimatter.conversation_state.read\")";
    pub(crate) const state_header: &str =
        "function antimatter__state___conversation_state_read -> nil::std::core::Option<text>:";
    pub(crate) const state_body: &[&str] = &[
        "INTEROP_CALL intrinsic antimatter.conversation_state.read 0 nil::std::core::Option<text>",
        "RET",
    ];

    pub(crate) fn wrapper(
        annotation: &str,
        header: &str,
    ) -> Option<(usize, &'static str, &'static [&'static str])> {
        let contract = desktop::wrapper(annotation, header)?;
        (contract.0 == desktop::convert_slot).then_some(contract)
    }

    pub fn encode<'a>(
        edition: &'a [u8],
        output: &mut [u8],
        workspace: &mut validation_workspace<'a>,
    ) -> Result<usize, error> {
        parse_response(
            edition,
            workspace,
            validation_purpose::production,
            mode::preference(preference_kind::conversation),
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
                    mode::preference(preference_kind::conversation),
                )
            },
        )
    }
}
