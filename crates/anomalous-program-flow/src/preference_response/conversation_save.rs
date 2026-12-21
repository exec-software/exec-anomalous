//! Profile 61 executes a pinned, pure conversation reconciler. It can only
//! consume the two values supplied by the caller and emit one result. The
//! caller owns the storage grant and decides whether to publish the result.

use crate::{
    admit_with_limit, admitted_program, encode_plan, error, image_header_bytes,
    manifest_header_bytes, maximum_intent_bytes,
    setup_response::{mode, parse_response},
    sha256, validation_purpose, validation_workspace,
};

pub const derivation_profile: u32 = 61;
pub const maximum_edition_bytes: usize = 128 * 1024;
pub const maximum_image_bytes: usize =
    image_header_bytes + manifest_header_bytes + maximum_intent_bytes + maximum_edition_bytes;

// The release helper bodies and the two-input adapter are reproduced by
// scripts/verify_conversation_matrix.py. A different program needs review.
pub const edition_digest: [u8; 32] = [
    0x60, 0x8d, 0x14, 0x2f, 0xed, 0xa0, 0xc2, 0xf7, 0xbe, 0x03, 0x13, 0x3c, 0xcd, 0xed, 0x34, 0xd7,
    0x06, 0x2a, 0xaf, 0x4c, 0xd8, 0xc5, 0x3d, 0xc3, 0x62, 0x5a, 0x32, 0xe8, 0x9f, 0x35, 0x91, 0x13,
];
pub(crate) const aliases: usize = 7;
pub(crate) const input_annotation: &str = "@intrinsic(\"console.read_line\")";
pub(crate) const input_header: &str = "function nil__std__io__read_line -> text:";
pub(crate) const input_body: &[&str] = &["INTEROP_CALL intrinsic console.read_line 0 i64", "RET"];
pub(crate) const entry: &str = "antimatter::threads::Thread_entry";
pub(crate) const array: &str = "array<antimatter::threads::Thread_entry>";
pub(crate) const result: &str =
    "nil::std::core::Result<array<antimatter::threads::Thread_entry>,text>";
pub(crate) const signature: &str = "Result<array<antimatter::threads::Thread_entry>,text>";

fn validate<'a>(workspace: &mut validation_workspace<'a>, edition: &'a [u8]) -> Result<(), error> {
    if edition.len() > maximum_edition_bytes || sha256(edition) != edition_digest {
        return Err(error::identity);
    }
    parse_response(
        edition,
        workspace,
        validation_purpose::production,
        mode::conversation_save,
    )
}

pub fn encode<'a>(
    edition: &'a [u8],
    output: &mut [u8],
    workspace: &mut validation_workspace<'a>,
) -> Result<usize, error> {
    validate(workspace, edition)?;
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
        validate,
    )
}
