//! Bounded textual admission for an authored Antimatter setup response.
//! The complete edition is retained while the parser checks exact compiler
//! wrappers and canonicalizes the redundant Value Option declarations.

use super::{
    admit_with_limit, admitted_program, edition_syntax, encode_plan, error, parse_profile,
    validation_purpose, validation_workspace,
};

pub const derivation_profile: u32 = 54;
pub use super::{maximum_edition_bytes, maximum_image_bytes};

const option_alias: &str = "enum antimatter::main::Option_nil__std__nildata__Value_";
const legacy_alias_slots: usize = 4;
#[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
const alias_slots: usize = super::preference_response::conversation_save::aliases;
#[cfg(all(
    target_os = "none",
    feature = "native_sidebar_preferences",
    not(feature = "native_conversation_save")
))]
const alias_slots: usize = super::preference_response::sidebar::aliases;
#[cfg(all(target_os = "none", not(feature = "native_sidebar_preferences")))]
const alias_slots: usize = legacy_alias_slots;

const data_annotation: &str = "@intrinsic(\"nildata.request\")";
const console_annotation: &str = "@intrinsic(\"console.write\")";
const state_annotation: &str = "@intrinsic(\"antimatter.setup_state.read\")";
const data_header: &str = "function nil__std__nildata___nildata_request(operation: text, source: text, argument: text, index: i64) -> array<text>:";
const console_header: &str = "function nil__std__io__write(s: text) -> void:";
const state_header: &str =
    "function antimatter__state___setup_state_read -> nil::std::core::Option<text>:";
const state_body: &[&str] = &[
    "INTEROP_CALL intrinsic antimatter.setup_state.read 0 nil::std::core::Option<text>",
    "RET",
];
const data_body: &[&str] = &[
    "STORE_LOCAL index",
    "STORE_LOCAL argument",
    "STORE_LOCAL source",
    "STORE_LOCAL operation",
    "LOAD_LOCAL index",
    "CAST i64",
    "STORE_LOCAL index",
    "LOAD_LOCAL operation",
    "LOAD_LOCAL source",
    "LOAD_LOCAL argument",
    "LOAD_LOCAL index",
    "INTEROP_CALL intrinsic nildata.request 4 array<text>",
    "RET",
];
const console_body: &[&str] = &[
    "STORE_LOCAL s",
    "LOAD_LOCAL s",
    "INTEROP_CALL intrinsic console.write 1 void",
    "RET",
];

#[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
const write_annotation: &str = "@intrinsic(\"antimatter.setup_state.write\")";
#[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
const write_header: &str = "function antimatter__state___setup_state_write(content: text) -> nil::std::core::Result<bool,text>:";
#[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
const write_body: &[&str] = &[
    "STORE_LOCAL content",
    "LOAD_LOCAL content",
    "INTEROP_CALL intrinsic antimatter.setup_state.write 1 nil::std::core::Result<bool,text>",
    "RET",
];
#[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
const clock_annotation: &str = "@intrinsic(time.now)";
#[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
pub(super) const clock_wrapper_name: &str = "antimatter__setup__matrix_now_milliseconds";
#[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
const clock_wrapper: &[&str] = &[
    "# declaration_line 0",
    "function antimatter__setup__matrix_now_milliseconds -> i64:",
    "INTEROP_CALL intrinsic time.now 0 i64",
    "RET",
    "end function",
];

#[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
const wrapper_slots: usize = super::preference_response::desktop::wrapper_slots;
#[cfg(all(
    target_os = "none",
    feature = "native_setup_completion",
    not(feature = "native_desktop_preferences")
))]
const wrapper_slots: usize = 4;
#[cfg(all(
    target_os = "none",
    not(any(
        feature = "native_setup_completion",
        feature = "native_desktop_preferences"
    ))
))]
const wrapper_slots: usize = 3;
#[cfg(any(
    not(target_os = "none"),
    feature = "native_setup_completion",
    feature = "native_desktop_preferences"
))]
type line_marker = core::num::NonZeroUsize;
#[cfg(all(
    target_os = "none",
    not(any(
        feature = "native_setup_completion",
        feature = "native_desktop_preferences"
    ))
))]
type line_marker = usize;

fn mark(index: usize) -> line_marker {
    #[cfg(any(
        not(target_os = "none"),
        feature = "native_setup_completion",
        feature = "native_desktop_preferences"
    ))]
    return line_marker::new(index + 1).expect("edition length bounds the line index");
    #[cfg(all(
        target_os = "none",
        not(any(
            feature = "native_setup_completion",
            feature = "native_desktop_preferences"
        ))
    ))]
    index
}

fn position(marker: line_marker) -> usize {
    #[cfg(any(
        not(target_os = "none"),
        feature = "native_setup_completion",
        feature = "native_desktop_preferences"
    ))]
    return marker.get() - 1;
    #[cfg(all(
        target_os = "none",
        not(any(
            feature = "native_setup_completion",
            feature = "native_desktop_preferences"
        ))
    ))]
    marker
}

#[derive(Clone, Copy)]
pub(super) enum mode {
    #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
    conversation_save,
    response,
    #[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
    state,
    #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
    completion,
    #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
    preference(super::preference_kind),
}

impl mode {
    #[cfg(any(
        not(target_os = "none"),
        feature = "native_sidebar_preferences",
        feature = "native_conversation_preferences"
    ))]
    const fn save(self) -> bool {
        match self {
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
            Self::conversation_save => true,
            _ => false,
        }
    }

    const fn accepts_setup_state(self) -> bool {
        match self {
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
            Self::conversation_save => false,
            #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
            Self::preference(_) => false,
            _ => true,
        }
    }

    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    const fn desktop(self) -> bool {
        matches!(self, Self::preference(super::preference_kind::desktop))
    }

    #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
    const fn sidebar(self) -> bool {
        matches!(self, Self::preference(super::preference_kind::sidebar))
    }

    #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
    const fn conversation(self) -> bool {
        matches!(self, Self::preference(super::preference_kind::conversation))
    }

    const fn aliases(self) -> usize {
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
        if matches!(self, Self::conversation_save) {
            return alias_slots;
        }
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
        if self.conversation() {
            return super::preference_response::conversation::aliases;
        }
        #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
        if self.sidebar() {
            return super::preference_response::sidebar::aliases;
        }
        legacy_alias_slots
    }

    const fn wrappers(self) -> usize {
        match self {
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
            Self::conversation_save => super::preference_response::sidebar::wrapper_slots,
            Self::response => 2,
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
            Self::preference(super::preference_kind::conversation) => {
                super::preference_response::conversation::wrapper_slots
            }
            #[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
            Self::state => 3,
            #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
            Self::completion => 4,
            #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
            Self::preference(super::preference_kind::appearance) => 3,
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            Self::preference(super::preference_kind::desktop) => wrapper_slots,
            #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
            Self::preference(super::preference_kind::sidebar) => {
                super::preference_response::sidebar::wrapper_slots
            }
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct metadata {
    annotations: [Option<line_marker>; wrapper_slots],
    intrinsics: [Option<line_marker>; wrapper_slots],
    aliases: [Option<line_marker>; alias_slots],
    #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
    inert_clock: Option<line_marker>,
}

impl metadata {
    fn scan(edition: &[u8], mode: mode) -> Result<Self, error> {
        let text = core::str::from_utf8(edition).map_err(|_| error::edition)?;
        let mut lines = text.lines().enumerate();
        let mut annotations = [None; wrapper_slots];
        let mut intrinsics = [None; wrapper_slots];
        let mut aliases = [None; alias_slots];
        #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
        let mut inert_clock = None;
        let wrappers = mode.wrappers();

        while let Some((index, raw)) = lines.next() {
            let line = raw.trim();
            if line == option_alias {
                *aliases[..mode.aliases()]
                    .iter_mut()
                    .find(|start| start.is_none())
                    .ok_or(error::limit)? = Some(mark(index));
                for row in ["Some: nil::std::nildata::Value", "None", "end enum"] {
                    if lines.next().map(|(_, raw)| raw.trim()) != Some(row) {
                        return Err(error::syntax);
                    }
                }
                continue;
            }
            let annotated = line.starts_with("@intrinsic(");
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            let annotated = annotated || (mode.desktop() && line.starts_with("@interop("));
            if !annotated {
                continue;
            }
            #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
            if matches!(mode, mode::completion) && line == clock_annotation {
                if inert_clock.replace(mark(index)).is_some() {
                    return Err(error::syntax);
                }
                // Matrix lowers the actual expression to TIME_NOW and leaves
                // an unused source helper. Verify the helper before omitting it
                // so it cannot provide a second callable clock import.
                for row in clock_wrapper {
                    let (_, raw) = lines.next().ok_or(error::syntax)?;
                    if !raw
                        .split_ascii_whitespace()
                        .eq(row.split_ascii_whitespace())
                    {
                        return Err(error::syntax);
                    }
                }
                continue;
            }
            let (slot, header, body) = match line {
                #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
                super::preference_response::conversation_save::input_annotation
                    if matches!(mode, mode::conversation_save) =>
                {
                    (
                        2,
                        super::preference_response::conversation_save::input_header,
                        super::preference_response::conversation_save::input_body,
                    )
                }
                data_annotation => (0, data_header, data_body),
                console_annotation => (1, console_header, console_body),
                state_annotation if wrappers >= 3 && mode.accepts_setup_state() => {
                    (2, state_header, state_body)
                }
                #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
                super::preference_response::appearance_annotation
                    if matches!(mode, mode::preference(super::preference_kind::appearance)) =>
                {
                    (
                        2,
                        super::preference_response::appearance_header,
                        super::preference_response::appearance_body,
                    )
                }
                #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
                write_annotation if matches!(mode, mode::completion) => {
                    (3, write_header, write_body)
                }
                #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
                super::preference_response::conversation::state_annotation
                    if mode.conversation() =>
                {
                    (
                        2,
                        super::preference_response::conversation::state_header,
                        super::preference_response::conversation::state_body,
                    )
                }
                #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
                _ if mode.conversation() => {
                    let header = lines.clone().nth(1).ok_or(error::syntax)?.1.trim();
                    super::preference_response::conversation::wrapper(line, header)
                        .ok_or(error::unsupported)?
                }
                #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                _ if mode.desktop() => {
                    let header = lines.clone().nth(1).ok_or(error::syntax)?.1.trim();
                    super::preference_response::desktop::wrapper(line, header)
                        .ok_or(error::unsupported)?
                }
                #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
                super::preference_response::sidebar::state_annotation if mode.sidebar() => (
                    2,
                    super::preference_response::sidebar::state_header,
                    super::preference_response::sidebar::state_body,
                ),
                #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
                _ if mode.sidebar() || mode.save() => {
                    let header = lines.clone().nth(1).ok_or(error::syntax)?.1.trim();
                    super::preference_response::sidebar::wrapper(line, header)
                        .ok_or(error::unsupported)?
                }
                _ => return Err(error::unsupported),
            };
            if annotations[slot].replace(mark(index)).is_some() {
                return Err(error::syntax);
            }
            let declaration = lines.next().ok_or(error::syntax)?.1.trim();
            let source_line = declaration
                .strip_prefix("# declaration_line ")
                .ok_or(error::syntax)?;
            super::debug_line(source_line, false)?;
            if lines.next().map(|(_, raw)| raw.trim()) != Some(header) {
                return Err(error::syntax);
            }
            for row in body {
                let (physical_line, raw) = lines.next().ok_or(error::syntax)?;
                let instruction = raw
                    .split_once(';')
                    .map_or(raw, |(instruction, _)| instruction);
                if !instruction
                    .split_ascii_whitespace()
                    .eq(row.split_ascii_whitespace())
                {
                    return Err(error::syntax);
                }
                if row.starts_with("INTEROP_CALL ") {
                    intrinsics[slot] = Some(mark(physical_line));
                }
            }
            if lines.next().map(|(_, raw)| raw.trim()) != Some("end function") {
                return Err(error::syntax);
            }
        }

        #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
        if (mode.conversation() || mode.save())
            && aliases[..mode.aliases()].iter().any(Option::is_none)
        {
            return Err(error::syntax);
        }
        if intrinsics[..wrappers].iter().any(Option::is_none) {
            return Err(error::unsupported);
        }
        #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
        if matches!(mode, mode::completion) && inert_clock.is_none() {
            return Err(error::unsupported);
        }
        Ok(Self {
            annotations,
            intrinsics,
            aliases,
            #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
            inert_clock,
        })
    }

    pub(super) fn skips_annotation(self, line: usize) -> bool {
        #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
        if self
            .inert_clock
            .map(position)
            .is_some_and(|start| (start..=start + clock_wrapper.len()).contains(&line))
        {
            return true;
        }
        self.annotations.contains(&Some(mark(line)))
    }

    pub(super) fn skips_alias(self, line: usize) -> bool {
        self.aliases
            .into_iter()
            .flatten()
            .map(position)
            .any(|index| (index..index + 4).contains(&line))
    }

    pub(super) fn nildata_at(self, line: usize) -> bool {
        self.intrinsics[0] == Some(mark(line))
    }

    pub(super) fn console_at(self, line: usize) -> bool {
        self.intrinsics[1] == Some(mark(line))
    }

    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    pub(super) fn wrapper_at(self, slot: usize, line: usize) -> bool {
        self.intrinsics[slot] == Some(mark(line))
    }

    #[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
    pub(super) fn state_at(self, line: usize) -> bool {
        self.intrinsics[2] == Some(mark(line))
    }

    #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
    pub(super) fn completion(self) -> bool {
        // Other profiles can occupy slot 3 with the conversion wrapper.
        // Only the completion mode verifies and records the inert clock.
        self.inert_clock.is_some()
    }

    #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
    pub(super) fn write_at(self, line: usize) -> bool {
        self.completion() && self.intrinsics[3] == Some(mark(line))
    }
}

pub(super) fn parse<'a>(
    edition: &'a [u8],
    workspace: &mut validation_workspace<'a>,
    purpose: validation_purpose,
) -> Result<(), error> {
    parse_response(edition, workspace, purpose, mode::response)
}

pub(super) fn parse_response<'a>(
    edition: &'a [u8],
    workspace: &mut validation_workspace<'a>,
    purpose: validation_purpose,
    mode: mode,
) -> Result<(), error> {
    let limit = maximum_edition_bytes;
    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    let limit = if mode.desktop() {
        super::preference_response::desktop::maximum_edition_bytes
    } else {
        limit
    };
    #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
    let limit = if mode.sidebar() {
        super::preference_response::sidebar::maximum_edition_bytes
    } else {
        limit
    };
    #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
    let limit = if mode.save() {
        super::preference_response::conversation_save::maximum_edition_bytes
    } else {
        limit
    };
    if edition.is_empty() || edition.len() > limit {
        return Err(error::edition);
    }
    let metadata = metadata::scan(edition, mode)?;
    let syntax = match mode {
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
        mode::conversation_save => edition_syntax::text_conversation_save(metadata),
        #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
        mode::preference(preference) => {
            edition_syntax::text_preference_response(metadata, preference)
        }
        _ => edition_syntax::text_setup_response(metadata),
    };
    workspace.parse_with_syntax(edition, parse_profile::choice_records, purpose, syntax)
}

/// The setup edition with a distinct task-scoped snapshot import.
#[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
pub mod state {
    use super::{
        admit_with_limit, admitted_program, encode_plan, error, mode, parse_response,
        validation_purpose, validation_workspace,
    };
    pub use super::{maximum_edition_bytes, maximum_image_bytes};

    pub const derivation_profile: u32 = 55;

    pub fn encode<'a>(
        edition: &'a [u8],
        output: &mut [u8],
        workspace: &mut validation_workspace<'a>,
    ) -> Result<usize, error> {
        parse_response(
            edition,
            workspace,
            validation_purpose::production,
            mode::state,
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
                    mode::state,
                )
            },
        )
    }
}

/// The setup-completion edition with a separately authorized clock and commit.
#[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
pub mod completion {
    use super::{
        admit_with_limit, admitted_program, encode_plan, error, mode, parse_response,
        validation_purpose, validation_workspace,
    };
    pub use super::{maximum_edition_bytes, maximum_image_bytes};

    pub const derivation_profile: u32 = 56;

    pub fn encode<'a>(
        edition: &'a [u8],
        output: &mut [u8],
        workspace: &mut validation_workspace<'a>,
    ) -> Result<usize, error> {
        parse_response(
            edition,
            workspace,
            validation_purpose::production,
            mode::completion,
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
                    mode::completion,
                )
            },
        )
    }
}

/// Derive a package from the immutable, fully checked compiler edition.
pub fn encode<'a>(
    edition: &'a [u8],
    output: &mut [u8],
    workspace: &mut validation_workspace<'a>,
) -> Result<usize, error> {
    parse(edition, workspace, validation_purpose::production)?;
    encode_plan(edition, output, &workspace.plan, derivation_profile)
}

/// Check edition identity, intent and derived authority before producing a witness.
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
        |workspace, edition| parse(edition, workspace, validation_purpose::production),
    )
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use crate::authority;
    use std::{format, string::String, vec};

    fn edition(extra: &str) -> String {
        format!(
            "# NIL Textual Module\nmodule root\n{console_annotation}\n# declaration_line 1\n{console_header}\n{}\nend function\n{data_annotation}\n# declaration_line 1\n{data_header}\n{}\nend function\n@ai_context(\"Verify the setup profile boundaries\")\n# declaration_line 1\nfunction main -> i64:\nPUSH_CONST 0\nRET\nend function\n{extra}",
            console_body.join("\n"),
            data_body.join("\n"),
        )
    }

    #[test]
    fn rejects_nildata_dispatch_outside_the_checked_wrapper() {
        super::super::tests::checked(|| {
            let mut workspace = validation_workspace::new();
            let mut image = vec![0; maximum_image_bytes];
            let valid = edition("");
            let length = encode(valid.as_bytes(), &mut image, &mut workspace).unwrap();
            let admitted =
                admit(&image[..length], authority::console_write, &mut workspace).unwrap();
            assert_eq!(admitted.required_services(), authority::console_write);

            let detached = edition(
                "# declaration_line 1\nfunction unused_control -> void:\nRET\nINTEROP_CALL intrinsic nildata.request 4 array<text>\nend function\n",
            );
            let mut detached_image = vec![0; maximum_image_bytes];
            assert_eq!(
                encode(detached.as_bytes(), &mut detached_image, &mut workspace),
                Err(error::unsupported)
            );
        });
    }

    #[test]
    fn checks_the_complete_wrapper_and_exact_alias_payload() {
        let valid = edition("");
        assert!(metadata::scan(valid.as_bytes(), mode::response).is_ok());
        let swapped = valid.replacen("STORE_LOCAL index", "STORE_LOCAL operation", 1);
        assert!(matches!(
            metadata::scan(swapped.as_bytes(), mode::response),
            Err(error::syntax)
        ));
        let changed = edition(&format!("{option_alias}\nSome: text\nNone\nend enum\n"));
        assert!(matches!(
            metadata::scan(changed.as_bytes(), mode::response),
            Err(error::syntax)
        ));
    }

    #[test]
    fn setup_state_import_requires_its_wrapper_profile_and_grant() {
        super::super::tests::checked(|| {
            let scoped = edition(&format!(
                "{state_annotation}\n# declaration_line 1\n{state_header}\n{}\nend function\n",
                state_body.join("\n"),
            ))
            .replacen(
                "module root\n",
                "module root\n# Enum definitions\nenum nil::std::core::Option<text>\nSome: text\nNone\nend enum\n",
                1,
            );
            let detached = scoped.replace(state_annotation, "");
            let duplicate = format!(
                "{scoped}# declaration_line 1\nfunction unrelated -> nil::std::core::Option<text>:\n{}\nend function\n",
                state_body.join("\n"),
            );
            let mut workspace = validation_workspace::new();
            let mut image = vec![0; maximum_image_bytes];
            assert_eq!(
                encode(scoped.as_bytes(), &mut image, &mut workspace),
                Err(error::unsupported)
            );
            let length = state::encode(scoped.as_bytes(), &mut image, &mut workspace).unwrap();
            let rights = authority::console_write | authority::setup_state_read;
            assert_eq!(
                state::admit(&image[..length], rights, &mut workspace)
                    .unwrap()
                    .required_services(),
                rights
            );
            for ceiling in [authority::console_write, authority::setup_state_read] {
                assert_eq!(
                    state::admit(&image[..length], ceiling, &mut workspace).err(),
                    Some(error::ceiling)
                );
            }
            let mut workspace = validation_workspace::new();
            assert_eq!(
                state::encode(detached.as_bytes(), &mut image, &mut workspace),
                Err(error::unsupported)
            );
            assert_eq!(
                state::encode(duplicate.as_bytes(), &mut image, &mut workspace),
                Err(error::unsupported)
            );
        });
    }

    #[test]
    fn appearance_requires_its_own_grant_wrapper_and_literal_initializer() {
        use crate::preference_response::{
            appearance, appearance_annotation, appearance_body, appearance_header,
        };
        super::super::tests::checked(|| {
            let scoped = edition(&format!(
                "{appearance_annotation}\n# declaration_line 1\n{appearance_header}\n{}\nend function\n",
                appearance_body.join("\n"),
            )).replacen("module root\n", concat!(
                "module root\n# String constants\nconst S1 = \"sample\"\n",
                "# Enum definitions\nenum nil::std::core::Option<text>\nSome: text\nNone\nend enum\n",
                "# declaration_line 1\nfunction __globals_init__ -> void:\nPUSH_CONST_STR S1\n",
                "STORE_GLOBAL antimatter::preferences::default_appearance text\nRET\nend function\n",
            ), 1);
            let mut image = vec![0; maximum_image_bytes];
            let mut workspace = validation_workspace::new();
            let length = appearance::encode(scoped.as_bytes(), &mut image, &mut workspace).unwrap();
            let rights = authority::console_write | authority::appearance_state_read;
            let program = appearance::admit(&image[..length], rights, &mut workspace).unwrap();
            assert_eq!(program.required_services(), rights);
            assert_eq!(program.profile(), 57);
            for missing in [authority::console_write, authority::appearance_state_read] {
                assert_eq!(
                    appearance::admit(&image[..length], missing, &mut workspace).err(),
                    Some(error::ceiling)
                );
            }
            assert!(state::admit(&image[..length], rights, &mut workspace).is_err());
            let mut workspace = validation_workspace::new();
            assert!(state::encode(scoped.as_bytes(), &mut image, &mut workspace).is_err());
            for changed in [
                scoped.replace("appearance_state", "setup_state"),
                scoped.replace(appearance_annotation, ""),
                scoped.replace("PUSH_CONST_STR S1", "PUSH_CONST 1"),
                scoped.replace("default_appearance", "other"),
                scoped.replace("PUSH_CONST_STR S1", "PUSH_CONST_STR S1\nPUSH_CONST_STR S1"),
            ] {
                let mut isolated = validation_workspace::new();
                assert!(appearance::encode(changed.as_bytes(), &mut image, &mut isolated).is_err());
            }
        });
    }

    fn desktop_edition() -> String {
        use crate::preference_response::desktop;
        use std::fmt::Write;

        let mut source = edition("").replacen(
            "module root\n",
            concat!(
                "module root\n",
                "# String constants\nconst S1 = \"test\"\n",
                "# Enum definitions\n",
                "enum nil::std::core::Option<text>\nSome: text\nNone\nend enum\n",
                "enum nil::std::core::Result<i64,text>\nOk: i64\nError: text\nend enum\n",
                "# declaration_line 1\nfunction __globals_init__ -> void:\n",
                "PUSH_CONST_STR S1\n",
                "STORE_GLOBAL antimatter::desktop_preferences::defaults text\n",
                "RET\nend function\n",
            ),
            1,
        );
        for (annotation, header, body) in desktop::test_wrappers() {
            writeln!(
                source,
                "{annotation}\n# declaration_line 1\n{header}\n{}\nend function",
                body.join("\n"),
            )
            .unwrap();
        }
        source.push_str(concat!(
            "# declaration_line 1\nfunction short_circuit -> i64:\n",
            "PUSH_CONST 0\nJMP_IF fallback\n",
            "PUSH_CONST 1\nCAST bool\nSTORE_LOCAL $ny.temp.logical_or.0\nJMP joined\n",
            "LABEL fallback\nPUSH_CONST 1\nSTORE_LOCAL $ny.temp.logical_or.0\n",
            "LABEL joined\nLOAD_LOCAL $ny.temp.logical_or.0\n",
            "STORE_LOCAL $ny.temp.logical_and.1\n",
            "LOAD_LOCAL $ny.temp.logical_and.1\nJMP_IF_NOT branch_else\n",
            "PUSH_CONST 1\nRET\nLABEL branch_else\nPUSH_CONST 0\nRET\nend function\n",
        ));
        source
    }

    #[test]
    fn desktop_validation_reuses_a_bounded_block_table_per_function() {
        use std::fmt::Write;

        super::super::tests::checked(|| {
            let program = |block_counts: &[usize]| {
                let mut source = desktop_edition();
                for (index, &blocks) in block_counts.iter().enumerate() {
                    writeln!(
                        source,
                        "# declaration_line 1\nfunction block_test_{index} -> i64:\n{}end function",
                        "PUSH_CONST 0\nRET\n".repeat(blocks),
                    )
                    .unwrap();
                }
                source
            };

            // Total blocks exceed the active table, but both functions fit.
            let split = program(&[256, 256]);
            let oversized = program(&[257]);
            let mode = mode::preference(crate::preference_kind::desktop);
            let mut workspace = validation_workspace::new();
            for (source, expected) in [(&split, Ok(())), (&oversized, Err(error::limit))] {
                let metadata = metadata::scan(source.as_bytes(), mode).unwrap();
                let syntax = edition_syntax::text_preference_response(
                    metadata,
                    crate::preference_kind::desktop,
                );
                workspace
                    .parse_with_syntax(
                        source.as_bytes(),
                        parse_profile::choice_records,
                        validation_purpose::production,
                        syntax,
                    )
                    .unwrap();
                assert_eq!(
                    workspace.validate_by_function(parse_profile::choice_records, syntax, &mut 0),
                    expected,
                );
            }
        });
    }

    #[test]
    fn desktop_profile_normalizes_only_checked_logical_temporaries() {
        use crate::{operation, preference_response::desktop};

        super::super::tests::checked(|| {
            let source = desktop_edition();
            let mut image = vec![0; desktop::maximum_image_bytes];
            let mut workspace = validation_workspace::new();
            let length = desktop::encode(source.as_bytes(), &mut image, &mut workspace).unwrap();
            let edition = &image[..length];
            let ceiling = authority::console_write | authority::desktop_state_read;
            let admitted = desktop::admit(edition, ceiling, &mut workspace).unwrap();
            assert_eq!(admitted.edition(), source.as_bytes());
            assert_eq!(admitted.required_services(), ceiling);
            assert!(
                admitted
                    .program()
                    .instructions()
                    .iter()
                    .any(|row| { matches!(row.operation, operation::desktop_truth_load(_)) })
            );
            assert_eq!(
                desktop::admit(edition, authority::console_write, &mut workspace).err(),
                Some(error::ceiling),
            );
            assert_eq!(
                crate::preference_response::appearance::admit(
                    edition,
                    authority::console_write,
                    &mut workspace
                )
                .err(),
                Some(error::profile),
            );
            let changed = source.replace("$ny.temp.logical_and.1", "ordinary");
            let mut changed_workspace = validation_workspace::new();
            assert_eq!(
                desktop::encode(changed.as_bytes(), &mut image, &mut changed_workspace),
                Err(error::syntax),
            );
        });
    }

    #[test]
    fn desktop_logical_temporary_cannot_lose_its_integer_value() {
        use crate::preference_response::desktop;

        super::super::tests::checked(|| {
            let source = desktop_edition()
                .replace(
                    "PUSH_CONST 0\nJMP_IF fallback",
                    "PUSH_CONST 1\nJMP_IF fallback",
                )
                .replace(
                    "function main -> i64:\nPUSH_CONST 0\nRET",
                    "function main -> i64:\nCALL short_circuit 0\nRET",
                )
                .replace(
                    "LABEL fallback\nPUSH_CONST 1",
                    "LABEL fallback\nPUSH_CONST 42",
                )
                .replace(
                    "PUSH_CONST 1\nRET\nLABEL branch_else",
                    "LOAD_LOCAL $ny.temp.logical_and.1\nCAST i64\nRET\nLABEL branch_else",
                );
            let mut workspace = validation_workspace::new();
            let mut image = vec![0; desktop::maximum_image_bytes];
            assert_eq!(
                desktop::encode(source.as_bytes(), &mut image, &mut workspace),
                Err(error::syntax),
            );
            assert!(image.iter().all(|byte| *byte == 0));
        });
    }

    #[test]
    fn desktop_wrappers_reject_detached_ports_and_clock_even_in_dead_code() {
        use crate::preference_response::desktop;

        super::super::tests::checked(|| {
            let source = desktop_edition();
            let changed_wrapper = source.replace(
                "INTEROP_CALL runtime _char_code 1 i64 String",
                "INTEROP_CALL runtime _char_code 1 i64 i64",
            );
            let mut image = vec![0; desktop::maximum_image_bytes];
            let mut workspace = validation_workspace::new();
            assert_eq!(
                desktop::encode(changed_wrapper.as_bytes(), &mut image, &mut workspace),
                Err(error::syntax),
            );

            for operation in [
                "INTEROP_CALL runtime _char_code 1 i64",
                "INTEROP_CALL intrinsic text.byte_at 2 i64",
                "INTEROP_CALL intrinsic antimatter.desktop_state.read 0 nil::std::core::Option<text>",
                "TIME_NOW",
            ] {
                let changed = format!(
                    "{source}# declaration_line 1\nfunction unused -> void:\nRET\n{operation}\nend function\n"
                );
                let mut workspace = validation_workspace::new();
                assert_eq!(
                    desktop::encode(changed.as_bytes(), &mut image, &mut workspace),
                    Err(error::unsupported),
                );
            }
            assert!(image.iter().all(|byte| *byte == 0));
        });
    }

    fn sidebar_edition() -> String {
        use crate::preference_response::{desktop, sidebar};
        use std::fmt::Write;

        let mut source = edition("").replacen(
            "module root\n",
            concat!(
                "module root\n",
                "# String constants\nconst S1 = \"test\"\n",
                "# Struct definitions\n",
                "struct nil::std::nildata::Value\nencoded: String\nend struct\n",
                "struct antimatter::sidebar::Project_entry\n",
                "identifier: String\nparent_id: String\nnode: nil::std::nildata::Value\nend struct\n",
                "# Enum definitions\n",
                "enum nil::std::core::Option<text>\nSome: text\nNone\nend enum\n",
                "enum nil::std::core::Result<i64,text>\nOk: i64\nError: text\nend enum\n",
                "enum nil::std::core::Result<array<antimatter::sidebar::Project_entry>,text>\n",
                "Ok: array<antimatter::sidebar::Project_entry>\nError: text\nend enum\n",
            ),
            1,
        ).replace("Verify the setup profile boundaries", sidebar::intent);
        let alias = format!("{option_alias}\nSome: nil::std::nildata::Value\nNone\nend enum\n");
        let initializer = concat!(
            "# declaration_line 1\nfunction __globals_init__ -> void:\n",
            "PUSH_CONST_STR S1\nSTORE_GLOBAL antimatter::sidebar::default_sidebar text\nRET\nend function\n",
        );
        source = source.replacen(
            console_annotation,
            &format!(
                "{}{initializer}{console_annotation}",
                alias.repeat(sidebar::aliases)
            ),
            1,
        );
        let port = (
            sidebar::state_annotation,
            sidebar::state_header,
            sidebar::state_body,
        );
        for (annotation, header, body) in [port].into_iter().chain(
            desktop::test_wrappers()
                .filter(|(annotation, header, _)| sidebar::wrapper(annotation, header).is_some()),
        ) {
            writeln!(
                source,
                "{annotation}\n# declaration_line 1\n{header}\n{}\nend function",
                body.join("\n"),
            )
            .unwrap();
        }
        source.push_str(concat!(
            "# declaration_line 1\n",
            "function projects -> nil::std::core::Result<array<antimatter::sidebar::Project_entry>,text>:\n",
            "NEW_ARRAY_LITERAL 0 antimatter::sidebar::Project_entry\nSTORE_LOCAL projects\n",
            "LOAD_LOCAL projects\nNEW_STRUCT antimatter::sidebar::Project_entry\nCALL array__push 2\n",
            "LOAD_LOCAL projects\n",
            "NEW_VARIANT Result::Ok 1 nil::std::core::Result<array<antimatter::sidebar::Project_entry>,text> ",
            "array<antimatter::sidebar::Project_entry>\nRET\nend function\n",
        ));
        source
    }

    #[test]
    fn sidebar_admission_binds_the_new_scope_and_nominal_array() {
        use crate::{
            operation, preference_kind,
            preference_response::{appearance, desktop, sidebar},
        };

        super::super::tests::checked(|| {
            let source = sidebar_edition();
            assert!(matches!(
                metadata::scan(source.as_bytes(), mode::response),
                Err(error::limit)
            ));
            let mut workspace = validation_workspace::new();
            let mut image = vec![0; sidebar::maximum_image_bytes];
            let length = sidebar::encode(source.as_bytes(), &mut image, &mut workspace).unwrap();
            let image = &image[..length];
            let ceiling = authority::console_write | authority::sidebar_state_read;
            let admitted = sidebar::admit(image, ceiling, &mut workspace).unwrap();
            assert_eq!(admitted.edition(), source.as_bytes());
            assert_eq!(admitted.required_services(), ceiling);
            assert!(admitted.program().instructions().iter().any(|row| matches!(
                row.operation,
                operation::preference_read {
                    preference: preference_kind::sidebar,
                    ..
                }
            )));
            assert_eq!(
                sidebar::admit(image, authority::console_write, &mut workspace).err(),
                Some(error::ceiling)
            );
            for unrelated in [
                authority::setup_state_read,
                authority::appearance_state_read,
                authority::desktop_state_read,
            ] {
                assert_eq!(
                    sidebar::admit(image, ceiling | unrelated, &mut workspace).err(),
                    Some(error::ceiling)
                );
            }
            assert_eq!(
                appearance::admit(image, authority::console_write, &mut workspace).err(),
                Some(error::profile)
            );
            assert_eq!(
                desktop::admit(image, authority::console_write, &mut workspace).err(),
                Some(error::profile)
            );
        });
    }

    #[test]
    fn sidebar_rejects_altered_wrappers_defaults_aliases_and_project_types() {
        use crate::preference_response::sidebar;

        super::super::tests::checked(|| {
            let source = sidebar_edition();
            let alias = format!("{option_alias}\nSome: nil::std::nildata::Value\nNone\nend enum");
            let cases = [
                (
                    source.replace(sidebar::intent, "Other context"),
                    error::intent,
                ),
                (
                    source.replace(sidebar::default_key, "unrelated::default"),
                    error::unsupported,
                ),
                (
                    source.replace("sidebar_state.read 0", "sidebar_state.read 1"),
                    error::syntax,
                ),
                (
                    source.replace("sidebar_state.read", "appearance_state.read"),
                    error::unsupported,
                ),
                (
                    source.replace("node: nil::std::nildata::Value", "node: String"),
                    error::syntax,
                ),
                (
                    source.replace(
                        "NEW_ARRAY_LITERAL 0 antimatter::sidebar::Project_entry",
                        "NEW_ARRAY_LITERAL 1 antimatter::sidebar::Project_entry",
                    ),
                    error::unsupported,
                ),
                (
                    source.replacen(&alias, &format!("{alias}\n{alias}"), 1),
                    error::limit,
                ),
            ];
            let mut image = vec![0; sidebar::maximum_image_bytes];
            for (changed, expected) in &cases {
                let mut workspace = validation_workspace::new();
                assert_eq!(
                    sidebar::encode(changed.as_bytes(), &mut image, &mut workspace),
                    Err(*expected)
                );
            }
            assert!(image.iter().all(|byte| *byte == 0));
        });
    }

    fn conversation_edition() -> String {
        use crate::preference_response::{conversation, desktop};
        use std::fmt::Write;

        let alias = format!("{option_alias}\nSome: nil::std::nildata::Value\nNone\nend enum\n");
        let mut source = edition("")
            .replacen(
                "module root\n",
                concat!(
                    "module root\n# Struct definitions\n",
                    "struct nil::std::nildata::Value\nencoded: String\nend struct\n",
                    "# Enum definitions\n",
                    "enum nil::std::core::Option<text>\nSome: text\nNone\nend enum\n",
                    "enum nil::std::core::Result<i64,text>\nOk: i64\nError: text\nend enum\n",
                ),
                1,
            )
            .replace("Verify the setup profile boundaries", conversation::intent)
            .replacen(
                console_annotation,
                &format!("{alias}{alias}{console_annotation}"),
                1,
            );
        let port = (
            conversation::state_annotation,
            conversation::state_header,
            conversation::state_body,
        );
        let convert = desktop::test_wrappers()
            .find(|(annotation, _, _)| *annotation == "@intrinsic(\"convert.try_to_i64\")")
            .unwrap();
        for (annotation, header, body) in [port, convert] {
            writeln!(
                source,
                "{annotation}\n# declaration_line 1\n{header}\n{}\nend function",
                body.join("\n"),
            )
            .unwrap();
        }
        source
    }

    #[test]
    fn conversation_admission_is_bound_to_one_read_scope() {
        use crate::{
            operation, preference_kind,
            preference_response::{appearance, conversation, desktop, sidebar},
        };
        super::super::tests::checked(|| {
            let source = conversation_edition();
            let mut workspace = validation_workspace::new();
            let mut image = vec![0; conversation::maximum_image_bytes];
            let length =
                conversation::encode(source.as_bytes(), &mut image, &mut workspace).unwrap();
            let image = &image[..length];
            let rights = authority::console_write | authority::conversation_state_read;
            let admitted = conversation::admit(image, rights, &mut workspace).unwrap();
            assert_eq!(admitted.profile(), 60);
            assert_eq!(admitted.required_services(), 4097);
            assert_eq!(admitted.granted_services(), rights);
            assert!(admitted.program().instructions().iter().any(|row| matches!(
                row.operation,
                operation::preference_read {
                    preference: preference_kind::conversation,
                    ..
                }
            )));
            assert!(admitted.program().instructions().iter().any(|row| matches!(
                row.operation,
                operation::nildata_request {
                    boolean: false,
                    desktop: false,
                    completion: false
                }
            )));
            for ceiling in [
                authority::console_write,
                authority::conversation_state_read,
                rights | authority::setup_state_read,
                rights | authority::setup_state_write,
                rights | authority::wall_clock_read,
                rights | authority::appearance_state_read,
                rights | authority::desktop_state_read,
                rights | authority::sidebar_state_read,
            ] {
                assert_eq!(
                    conversation::admit(image, ceiling, &mut workspace).err(),
                    Some(error::ceiling)
                );
            }
            for result in [
                appearance::admit(image, rights, &mut workspace).err(),
                desktop::admit(image, rights, &mut workspace).err(),
                sidebar::admit(image, rights, &mut workspace).err(),
                completion::admit(image, rights, &mut workspace).err(),
            ] {
                assert_eq!(result, Some(error::ceiling));
            }
            assert_eq!(
                sidebar::admit(image, authority::console_write, &mut workspace).err(),
                Some(error::profile)
            );
        });
    }

    #[test]
    fn conversation_wrappers_do_not_enable_setup_completion_or_other_imports() {
        use crate::{preference_kind, preference_response::conversation};

        super::super::tests::checked(|| {
            let source = conversation_edition();
            let metadata = metadata::scan(
                source.as_bytes(),
                mode::preference(preference_kind::conversation),
            )
            .unwrap();
            let convert = position(metadata.intrinsics[3].unwrap());
            assert!(!metadata.completion());
            assert!(!metadata.write_at(convert));
            let alias = format!("{option_alias}\nSome: nil::std::nildata::Value\nNone\nend enum\n");
            let mut image = vec![0; conversation::maximum_image_bytes];
            for changed in [
                source.replace(conversation::intent, "Other intent"),
                source.replacen(&alias, "", 1),
                source.replacen(&alias, &alias.repeat(2), 1),
                source.replacen("Some: nil::std::nildata::Value", "Some: text", 1),
                source.replace("conversation_state.read 0", "conversation_state.read 1"),
                source.replace("conversation_state", "setup_state"),
                source.replace("conversation_state", "sidebar_state"),
                source.replace("convert.try_to_i64 1", "convert.try_to_i64 0"),
                source.replace("LOAD_LOCAL value", "LOAD_LOCAL other"),
                format!("{source}{clock_annotation}\n{}\n", clock_wrapper.join("\n")),
                format!(
                    "{source}{write_annotation}\n# declaration_line 1\n{write_header}\n{}\nend function\n",
                    write_body.join("\n")
                ),
            ] {
                let mut workspace = validation_workspace::new();
                assert_ne!(source, changed);
                assert!(
                    conversation::encode(changed.as_bytes(), &mut image, &mut workspace).is_err()
                );
            }
            for detached in [
                "TIME_NOW",
                conversation::state_body[0],
                "INTEROP_CALL intrinsic convert.try_to_i64 1 nil::std::core::Result<i64,text>",
                "INTEROP_CALL intrinsic text.byte_at 2 i64",
            ] {
                let changed = format!(
                    "{source}# declaration_line 1\nfunction unused -> void:\nRET\n{detached}\nend function\n"
                );
                let mut workspace = validation_workspace::new();
                assert_eq!(
                    conversation::encode(changed.as_bytes(), &mut image, &mut workspace),
                    Err(error::unsupported)
                );
            }
            assert!(image.iter().all(|byte| *byte == 0));
        });
    }

    #[test]
    fn setup_completion_binds_the_commit_and_keeps_the_clock_wrapper_inert() {
        super::super::tests::checked(|| {
            let scoped = edition(&format!(
                "{state_annotation}\n# declaration_line 1\n{state_header}\n{}\nend function\n{write_annotation}\n# declaration_line 1\n{write_header}\n{}\nend function\n{clock_annotation}\n{}\n# declaration_line 1\nfunction sample -> i64:\nTIME_NOW\nRET\nend function\n",
                state_body.join("\n"),
                write_body.join("\n"),
                clock_wrapper.join("\n"),
            ))
            .replacen(
                "module root\n",
                "module root\n# Enum definitions\nenum nil::std::core::Option<text>\nSome: text\nNone\nend enum\nenum nil::std::core::Result<bool,text>\nOk: bool\nError: text\nend enum\n",
                1,
            );
            let mut workspace = validation_workspace::new();
            let mut image = vec![0; maximum_image_bytes];
            assert_eq!(
                state::encode(scoped.as_bytes(), &mut image, &mut workspace),
                Err(error::unsupported)
            );
            let length = completion::encode(scoped.as_bytes(), &mut image, &mut workspace).unwrap();
            let rights = authority::console_write
                | authority::setup_state_read
                | authority::setup_state_write
                | authority::wall_clock_read;
            assert_eq!(
                completion::admit(&image[..length], rights, &mut workspace)
                    .unwrap()
                    .required_services(),
                rights
            );
            for extra in [
                format!(
                    "# declaration_line 1\nfunction {clock_wrapper_name} -> i64:\nPUSH_CONST 0\nRET\nend function\n"
                ),
                format!(
                    "# declaration_line 1\nfunction extra -> i64:\nCALL {clock_wrapper_name} 0\nRET\nend function\n"
                ),
            ] {
                let mut workspace = validation_workspace::new();
                let changed = format!("{scoped}{extra}");
                assert_eq!(
                    completion::encode(changed.as_bytes(), &mut image, &mut workspace),
                    Err(error::unsupported)
                );
            }
        });
    }
}
