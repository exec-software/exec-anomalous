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
const data_annotation: &str = "@intrinsic(\"nildata.request\")";
const console_annotation: &str = "@intrinsic(\"console.write\")";
const data_header: &str = "function nil__std__nildata___nildata_request(operation: text, source: text, argument: text, index: i64) -> array<text>:";
const console_header: &str = "function nil__std__io__write(s: text) -> void:";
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

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct metadata {
    annotations: [usize; 2],
    intrinsics: [usize; 2],
    aliases: [Option<usize>; 4],
}

impl metadata {
    fn scan(edition: &[u8]) -> Result<Self, error> {
        let text = core::str::from_utf8(edition).map_err(|_| error::edition)?;
        let mut lines = text.lines().enumerate();
        let mut annotations = [None; 2];
        let mut intrinsics = [None; 2];
        let mut aliases = [None; 4];

        while let Some((index, raw)) = lines.next() {
            let line = raw.trim();
            if line == option_alias {
                *aliases
                    .iter_mut()
                    .find(|start| start.is_none())
                    .ok_or(error::limit)? = Some(index);
                for row in ["Some: nil::std::nildata::Value", "None", "end enum"] {
                    if lines.next().map(|(_, raw)| raw.trim()) != Some(row) {
                        return Err(error::syntax);
                    }
                }
                continue;
            }
            if !line.starts_with("@intrinsic(") {
                continue;
            }
            let (slot, header, body) = match line {
                data_annotation => (0, data_header, data_body),
                console_annotation => (1, console_header, console_body),
                _ => return Err(error::unsupported),
            };
            if annotations[slot].replace(index).is_some() {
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
                    intrinsics[slot] = Some(physical_line);
                }
            }
            if lines.next().map(|(_, raw)| raw.trim()) != Some("end function") {
                return Err(error::syntax);
            }
        }

        Ok(Self {
            annotations: [
                annotations[0].ok_or(error::unsupported)?,
                annotations[1].ok_or(error::unsupported)?,
            ],
            intrinsics: [
                intrinsics[0].ok_or(error::unsupported)?,
                intrinsics[1].ok_or(error::unsupported)?,
            ],
            aliases,
        })
    }

    pub(super) fn skips_annotation(self, line: usize) -> bool {
        self.annotations.contains(&line)
    }

    pub(super) fn skips_alias(self, line: usize) -> bool {
        self.aliases
            .into_iter()
            .flatten()
            .any(|index| (index..index + 4).contains(&line))
    }

    pub(super) fn nildata_at(self, line: usize) -> bool {
        self.intrinsics[0] == line
    }

    pub(super) fn console_at(self, line: usize) -> bool {
        self.intrinsics[1] == line
    }
}

pub(super) fn parse<'a>(
    edition: &'a [u8],
    workspace: &mut validation_workspace<'a>,
    purpose: validation_purpose,
) -> Result<(), error> {
    if edition.is_empty() || edition.len() > maximum_edition_bytes {
        return Err(error::edition);
    }
    workspace.parse_with_syntax(
        edition,
        parse_profile::choice_records,
        purpose,
        edition_syntax::text_setup_response(metadata::scan(edition)?),
    )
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
        assert!(metadata::scan(valid.as_bytes()).is_ok());
        let swapped = valid.replacen("STORE_LOCAL index", "STORE_LOCAL operation", 1);
        assert!(matches!(
            metadata::scan(swapped.as_bytes()),
            Err(error::syntax)
        ));
        let changed = edition(&format!("{option_alias}\nSome: text\nNone\nend enum\n"));
        assert!(matches!(
            metadata::scan(changed.as_bytes()),
            Err(error::syntax)
        ));
    }
}
