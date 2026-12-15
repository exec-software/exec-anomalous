extern crate std;

use super::*;
use crate::tests::checked;
use crate::{
    authority, binary_v3, binary_v5, choice_records, image_header_bytes, operation, sha256,
};
use std::{vec, vec::Vec};

fn string(bytes: &mut Vec<u8>, value: &str) {
    bytes.extend((value.len() as u32).to_le_bytes());
    bytes.extend(value.as_bytes());
}

fn instruction(bytes: &mut Vec<u8>, opcode: &str, args: &[&str], line: u32) {
    string(bytes, opcode);
    bytes.extend((args.len() as u32).to_le_bytes());
    for arg in args {
        string(bytes, arg);
    }
    bytes.extend(line.to_le_bytes());
}

fn binary_edition(format: version, authored: bool) -> Vec<u8> {
    let empty = 0u32.to_le_bytes();
    let mut functions = Vec::from(1u32.to_le_bytes());
    string(&mut functions, "main");
    functions.extend([0; 8]); // No parameters or generic parameters.
    string(&mut functions, "i64");
    functions.extend(empty); // No inline or test flags.
    functions.extend(1u32.to_le_bytes());
    functions.extend(u32::from(authored).to_le_bytes());
    if authored {
        string(&mut functions, "@ai_context(\"Check binary admission\")");
    }
    functions.extend(4u32.to_le_bytes());
    for (opcode, args, source_line) in [
        ("PUSH_CONST", &["11"][..], 13u32),
        ("CALL", &["println", "1"][..], 13),
        ("PUSH_CONST", &["3"][..], 14),
        ("RET", &[][..], 14),
    ] {
        instruction(&mut functions, opcode, args, source_line);
    }
    framed_edition(format, &functions, &[0; 4], 4)
}

fn framed_edition(
    format: version,
    functions: &[u8],
    constants: &[u8],
    body_length: u32,
) -> Vec<u8> {
    framed_edition_with_types(format, &[0; 8], functions, constants, body_length)
}

fn framed_edition_with_types(
    format: version,
    types: &[u8],
    functions: &[u8],
    constants: &[u8],
    body_length: u32,
) -> Vec<u8> {
    let empty = 0u32.to_le_bytes();
    let mut debug = Vec::from(1u32.to_le_bytes());
    debug.extend(body_length.to_le_bytes());
    for _ in 0..body_length {
        string(&mut debug, "example.matrix");
        debug.extend(empty);
    }
    let mut module = Vec::new();
    string(&mut module, "root");
    module.extend(empty);
    let mut sections: Vec<(u32, &[u8])> = vec![
        (1, types),
        (2, functions),
        (3, constants),
        (4, &empty),
        (5, &module),
    ];
    let version_number: u32 = match format {
        version::v3 => 3,
        version::v5 => {
            sections.insert(1, (7, &empty));
            sections.push((8, &debug));
            5
        }
    };
    let mut bytes = Vec::from(*b"NIL\0");
    bytes.extend(version_number.to_le_bytes());
    bytes.extend(empty);
    bytes.extend((sections.len() as u32).to_le_bytes());
    let mut offset = 16 + 20 * sections.len() as u64;
    for &(kind, payload) in &sections {
        let length = payload.len() as u64;
        bytes.extend(kind.to_le_bytes());
        bytes.extend(offset.to_le_bytes());
        bytes.extend(length.to_le_bytes());
        offset += length;
    }
    for (_, payload) in sections {
        bytes.extend(payload);
    }
    bytes
}

fn encode_edition(
    format: version,
    edition: &[u8],
    image: &mut [u8],
    capacity: usize,
) -> Result<usize, error> {
    let mut scratch = vec![0; capacity];
    let mut workspace = validation_workspace::new();
    match format {
        version::v3 => binary_v3::encode(edition, image, &mut scratch, &mut workspace),
        version::v5 => binary_v5::encode(edition, image, &mut scratch, &mut workspace),
    }
}

fn admission_error(format: version, image: &[u8], ceiling: u64) -> Option<error> {
    let mut scratch = vec![0; maximum_decoded_bytes];
    let mut workspace = validation_workspace::new();
    match format {
        version::v3 => binary_v3::admit(image, ceiling, &mut scratch, &mut workspace),
        version::v5 => binary_v5::admit(image, ceiling, &mut scratch, &mut workspace),
    }
    .err()
}

#[test]
fn binary_admission_binds_the_original_edition_and_wire_source_line() {
    checked(|| {
        for (format, tag) in [(version::v3, 22), (version::v5, 21)] {
            let edition = binary_edition(format, true);
            let mut image = vec![0; crate::maximum_image_bytes];
            let length =
                encode_edition(format, &edition, &mut image, maximum_decoded_bytes).unwrap();
            let image = &image[..length];
            let mut scratch = vec![0; maximum_decoded_bytes];
            let mut workspace = validation_workspace::new();
            assert_eq!(
                choice_records::admit(image, authority::known, &mut workspace).err(),
                Some(error::profile)
            );
            assert_eq!(admission_error(format, image, 0), Some(error::ceiling));
            let witness = match format {
                version::v3 => {
                    binary_v3::admit(image, authority::known, &mut scratch, &mut workspace)
                }
                version::v5 => {
                    binary_v5::admit(image, authority::known, &mut scratch, &mut workspace)
                }
            }
            .unwrap();
            assert_eq!(witness.profile(), tag);
            assert_eq!(witness.edition(), edition);
            assert_eq!(witness.identity(), sha256(&edition));
            assert_eq!(witness.intent(), "Check binary admission");
            assert_eq!(witness.required_services(), authority::console_write);
            assert_eq!(witness.granted_services(), authority::console_write);
            assert_eq!(witness.program().instructions()[0].line, 13);
            match format {
                version::v3 => assert!(witness.program().source_debug(0).is_none()),
                version::v5 => assert_eq!(
                    witness.program().source_debug(0).unwrap().path().escaped(),
                    "example.matrix"
                ),
            }
        }
    });
}

#[test]
fn insufficient_decode_storage_cannot_publish_an_envelope() {
    checked(|| {
        for format in [version::v3, version::v5] {
            let edition = binary_edition(format, true);
            let mut image = vec![0xa5; crate::maximum_image_bytes];
            assert_eq!(
                encode_edition(format, &edition, &mut image, 8),
                Err(error::output)
            );
            assert!(image.iter().all(|&byte| byte == 0xa5));
        }
    });
}

#[test]
fn binary_admission_rejects_a_mismatch_between_manifest_and_code() {
    checked(|| {
        for format in [version::v3, version::v5] {
            let edition = binary_edition(format, true);
            let mut image = vec![0; crate::maximum_image_bytes];
            let length =
                encode_edition(format, &edition, &mut image, maximum_decoded_bytes).unwrap();
            let image = &mut image[..length];
            image[image_header_bytes + 16..image_header_bytes + 24].fill(0);
            assert_eq!(admission_error(format, image, 0), Some(error::mismatch));
            image[length - 1] ^= 1;
            assert_eq!(admission_error(format, image, 0), Some(error::identity));
        }
    });
}

#[test]
fn wire_versions_and_admission_tags_are_bound_to_each_other() {
    checked(|| {
        for (format, other) in [(version::v3, version::v5), (version::v5, version::v3)] {
            let edition = binary_edition(format, true);
            let mut image = vec![0xa5; crate::maximum_image_bytes];
            assert_eq!(
                encode_edition(other, &edition, &mut image, maximum_decoded_bytes),
                Err(error::version)
            );
            assert!(image.iter().all(|&byte| byte == 0xa5));
            let length =
                encode_edition(format, &edition, &mut image, maximum_decoded_bytes).unwrap();
            let image = &mut image[..length];
            assert_eq!(
                admission_error(other, image, authority::known),
                Some(error::profile)
            );

            let forged_tag = match other {
                version::v3 => binary_v3::derivation_profile,
                version::v5 => binary_v5::derivation_profile,
            }
            .to_le_bytes();
            image[12..16].copy_from_slice(&forged_tag);
            image[image_header_bytes + 12..image_header_bytes + 16].copy_from_slice(&forged_tag);
            assert_eq!(
                admission_error(other, image, authority::known),
                Some(error::version)
            );
        }
    });
}

#[test]
fn v3_execution_requires_authored_main_intent_and_excludes_inspection_extensions() {
    checked(|| {
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        let missing_intent = binary_edition(version::v3, false);
        assert_eq!(
            encode_edition(
                version::v3,
                &missing_intent,
                &mut image,
                maximum_decoded_bytes
            ),
            Err(error::intent)
        );
        let mut edition = binary_edition(version::v3, true);
        edition[8..12].copy_from_slice(&2u32.to_le_bytes());
        assert_eq!(
            encode_edition(version::v3, &edition, &mut image, maximum_decoded_bytes),
            Err(error::unsupported)
        );
        edition.resize(maximum_edition_bytes + 1, 0);
        assert_eq!(
            encode_edition(version::v3, &edition, &mut image, maximum_decoded_bytes),
            Err(error::limit)
        );
        assert!(image.iter().all(|&byte| byte == 0xa5));
    });
}

#[cfg(feature = "host_conformance")]
#[test]
fn raw_v3_checks_bind_identity_and_authority_without_requiring_main_intent() {
    use crate::conformance::{validate_binary_v3, validate_binary_v5};

    checked(|| {
        let edition = binary_edition(version::v3, false);
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut denied = vec![0; maximum_decoded_bytes];
        let mut wrong_version = vec![0; maximum_decoded_bytes];
        let mut workspace = validation_workspace::new();
        assert_eq!(
            validate_binary_v3(&edition, 0, &mut denied, &mut workspace).err(),
            Some(error::ceiling)
        );
        assert_eq!(
            validate_binary_v5(
                &edition,
                authority::known,
                &mut wrong_version,
                &mut workspace
            )
            .err(),
            Some(error::version)
        );
        let witness =
            validate_binary_v3(&edition, authority::known, &mut scratch, &mut workspace).unwrap();
        assert_eq!(witness.profile(), 22);
        assert_eq!(witness.edition(), edition);
        assert_eq!(witness.identity(), sha256(&edition));
        assert_eq!(witness.intent(), None);
        assert_eq!(witness.required_services(), authority::console_write);
        assert_eq!(witness.granted_services(), authority::console_write);
    });
}

fn integer_text_edition(intermediate_cast: Option<&str>) -> Vec<u8> {
    let mut functions = Vec::from(1u32.to_le_bytes());
    string(&mut functions, "main");
    functions.extend([0; 8]); // No parameters or generic parameters.
    string(&mut functions, "i64");
    functions.extend([0; 8]); // No flags or declaration line.
    functions.extend(1u32.to_le_bytes());
    string(
        &mut functions,
        "@ai_context(\"Check pure runtime conversion\")",
    );
    let body_length = 5 + u32::from(intermediate_cast.is_some());
    functions.extend(body_length.to_le_bytes());
    instruction(&mut functions, "PUSH_CONST", &["2147483648"], 12);
    if let Some(kind) = intermediate_cast {
        instruction(&mut functions, "CAST", &[kind], 12);
    }
    instruction(
        &mut functions,
        "INTEROP_CALL",
        &["runtime", "_int_to_string", "1", "text", "i32"],
        13,
    );
    instruction(&mut functions, "POP", &[], 14);
    instruction(&mut functions, "PUSH_CONST", &["3"], 14);
    instruction(&mut functions, "RET", &[], 14);
    framed_edition(version::v3, &functions, &[0; 4], body_length)
}

#[test]
fn integer_text_admission_binds_original_wire_bytes_without_an_effect_grant() {
    use binary_v3::integer_text;

    checked(|| {
        let edition = integer_text_edition(None);
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        assert_eq!(
            encode_edition(version::v3, &edition, &mut image, maximum_decoded_bytes),
            Err(error::unsupported)
        );
        assert!(image.iter().all(|&byte| byte == 0xa5));
        let mut build_scratch = vec![0; maximum_decoded_bytes];
        let mut admit_scratch = vec![0; maximum_decoded_bytes];
        let mut workspace = validation_workspace::new();
        let length =
            integer_text::encode(&edition, &mut image, &mut build_scratch, &mut workspace).unwrap();
        let package = &image[..length];
        assert_eq!(
            admission_error(version::v3, package, 0),
            Some(error::profile)
        );
        assert_eq!(
            admission_error(version::v5, package, 0),
            Some(error::profile)
        );
        let witness = integer_text::admit(package, 0, &mut admit_scratch, &mut workspace).unwrap();
        assert_eq!(witness.profile(), 23);
        assert_eq!(witness.edition(), edition);
        assert_eq!(witness.identity(), sha256(&edition));
        assert_eq!(witness.intent(), "Check pure runtime conversion");
        assert_eq!(witness.required_services(), 0);
        assert_eq!(witness.granted_services(), 0);
        let conversion = &witness.program().instructions()[1];
        assert_eq!(conversion.line, 13);
        assert!(matches!(conversion.operation, operation::integer_text));
    });
}

#[cfg(feature = "host_conformance")]
#[test]
fn integer_text_conformance_checks_the_value_kind_under_a_zero_ceiling() {
    use crate::conformance::validate_binary_v3_integer_text;

    checked(|| {
        let valid = integer_text_edition(Some("i32"));
        let invalid = integer_text_edition(Some("bool"));
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut invalid_scratch = vec![0; maximum_decoded_bytes];
        let mut workspace = validation_workspace::new();
        assert_eq!(
            validate_binary_v3_integer_text(&invalid, 0, &mut invalid_scratch, &mut workspace)
                .err(),
            Some(error::syntax)
        );
        let witness =
            validate_binary_v3_integer_text(&valid, 0, &mut scratch, &mut workspace).unwrap();
        assert_eq!(witness.profile(), 23);
        assert_eq!(witness.identity(), sha256(&valid));
        assert_eq!(witness.required_services(), 0);
        assert_eq!(witness.granted_services(), 0);
    });
}

fn annotated_v3_edition(
    body: &[(&str, &[&str])],
    intent: &str,
    helper: Option<(&str, &str)>,
) -> Vec<u8> {
    annotated_v3_edition_with_types(
        body,
        intent,
        helper.map(|(parameter, result)| ("array__push", parameter, result)),
        &[0; 8],
    )
}

fn annotated_v3_edition_with_types(
    body: &[(&str, &[&str])],
    intent: &str,
    helper: Option<(&str, &str, &str)>,
    types: &[u8],
) -> Vec<u8> {
    let mut functions = Vec::from((1 + u32::from(helper.is_some())).to_le_bytes());
    string(&mut functions, "main");
    functions.extend([0; 8]); // No parameters or generic parameters.
    string(&mut functions, "i64");
    functions.extend([0; 8]); // No flags or declaration line.
    functions.extend(1u32.to_le_bytes());
    string(&mut functions, intent);
    let body_length = body.len() as u32;
    functions.extend(body_length.to_le_bytes());
    for &(opcode, args) in body {
        instruction(&mut functions, opcode, args, 11);
    }
    if let Some((name, parameter, result)) = helper {
        // A declared two-argument function returns its first argument unchanged.
        string(&mut functions, name);
        functions.extend(2u32.to_le_bytes());
        string(&mut functions, parameter);
        string(&mut functions, "index: i64");
        functions.extend(0u32.to_le_bytes()); // No generic parameters.
        string(&mut functions, result);
        functions.extend([0; 12]); // No flags, declaration line or annotations.
        functions.extend(4u32.to_le_bytes());
        instruction(&mut functions, "STORE_LOCAL", &["index"], 12);
        instruction(&mut functions, "STORE_LOCAL", &["values"], 12);
        instruction(&mut functions, "LOAD_LOCAL", &["values"], 13);
        instruction(&mut functions, "RET", &[], 13);
    }
    let mut constants = Vec::from(1u32.to_le_bytes());
    string(&mut constants, "S0");
    string(&mut constants, "é");
    framed_edition_with_types(version::v3, types, &functions, &constants, body_length)
}

fn text_bytes_edition(body: &[(&str, &[&str])]) -> Vec<u8> {
    annotated_v3_edition(body, "@ai_context(\"Check text bytes\")", None)
}

#[test]
fn text_from_byte_admission_binds_wire_and_requires_no_grant() {
    use binary_v3::{event_option, text_from_byte};

    checked(|| {
        let edition = text_bytes_edition(&[
            ("PUSH_CONST", &["255"]),
            ("INTEROP_CALL", &["intrinsic", "text.from_byte", "1", "i64"]),
            ("STRLEN", &[]),
            ("RET", &[]),
        ]);
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        let mut prior_scratch = vec![0; maximum_decoded_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut build_scratch = vec![0; maximum_decoded_bytes];
        let mut workspace = validation_workspace::new();
        assert_eq!(
            event_option::encode(&edition, &mut image, &mut prior_scratch, &mut workspace),
            Err(error::unsupported)
        );
        assert!(image.iter().all(|&byte| byte == 0xa5));
        let size = text_from_byte::encode(&edition, &mut image, &mut build_scratch, &mut workspace)
            .unwrap();
        let package = &image[..size];
        assert_eq!(
            event_option::admit(package, 0, &mut scratch, &mut workspace).err(),
            Some(error::profile)
        );
        let mut admit_scratch = vec![0; maximum_decoded_bytes];
        let witness =
            text_from_byte::admit(package, 0, &mut admit_scratch, &mut workspace).unwrap();
        assert_eq!(witness.profile(), 30);
        assert_eq!(witness.edition(), edition);
        assert_eq!(witness.identity(), sha256(&edition));
        assert_eq!(witness.required_services(), 0);
        assert_eq!(witness.granted_services(), 0);
        let operation = witness.program().instructions()[1];
        assert_eq!(operation.operation, operation::text_from_byte);
        assert_eq!(operation.line, 11);
    });
}

#[test]
fn text_from_byte_admission_requires_a_typed_integer_operand() {
    use binary_v3::text_from_byte;

    checked(|| {
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        for operand in [
            &[][..],
            &[("PUSH_CONST_STR", &["S0"][..])][..],
            &[("PUSH_CONST", &["1"][..]), ("CAST", &["bool"][..])][..],
        ] {
            let mut instructions = operand.to_vec();
            instructions.extend([
                (
                    "INTEROP_CALL",
                    &["intrinsic", "text.from_byte", "1", "i64"][..],
                ),
                ("STRLEN", &[][..]),
                ("RET", &[][..]),
            ]);
            let edition = text_bytes_edition(&instructions);
            let mut scratch = vec![0; maximum_decoded_bytes];
            let mut workspace = validation_workspace::new();
            assert_eq!(
                text_from_byte::encode(&edition, &mut image, &mut scratch, &mut workspace),
                Err(error::syntax)
            );
            assert!(image.iter().all(|&byte| byte == 0xa5));
        }
    });
}

#[test]
fn text_byte_operations_bind_the_wire_edition_and_require_no_grant() {
    use binary_v3::{integer_text, text_bytes};

    checked(|| {
        let edition = text_bytes_edition(&[
            ("PUSH_CONST_STR", &["S0"]),
            ("STRLEN", &[]),
            ("POP", &[]),
            ("PUSH_CONST_STR", &["S0"]),
            ("PUSH_CONST", &["1"]),
            ("INTEROP_CALL", &["intrinsic", "text.byte_at", "2", "i64"]),
            ("RET", &[]),
        ]);
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        let mut prior_scratch = vec![0; maximum_decoded_bytes];
        let mut prior_admit_scratch = vec![0; maximum_decoded_bytes];
        let mut build_scratch = vec![0; maximum_decoded_bytes];
        let mut admit_scratch = vec![0; maximum_decoded_bytes];
        let mut workspace = validation_workspace::new();
        assert_eq!(
            integer_text::encode(&edition, &mut image, &mut prior_scratch, &mut workspace),
            Err(error::unsupported)
        );
        assert!(image.iter().all(|&byte| byte == 0xa5));
        let length =
            text_bytes::encode(&edition, &mut image, &mut build_scratch, &mut workspace).unwrap();
        let package = &image[..length];
        assert_eq!(
            integer_text::admit(package, 0, &mut prior_admit_scratch, &mut workspace).err(),
            Some(error::profile)
        );
        let witness = text_bytes::admit(package, 0, &mut admit_scratch, &mut workspace).unwrap();
        assert_eq!(witness.profile(), 24);
        assert_eq!(witness.edition(), edition);
        assert_eq!(witness.identity(), sha256(&edition));
        assert_eq!(witness.required_services(), 0);
        assert_eq!(witness.granted_services(), 0);
        let instructions = witness.program().instructions();
        assert_eq!(instructions[1].operation, operation::text_byte_length);
        assert_eq!(instructions[5].operation, operation::text_byte_at);
        assert_eq!(instructions[1].line, 11);
        assert_eq!(instructions[5].line, 11);
        let mut scratch = vec![0; maximum_decoded_bytes];
        let decoded =
            super::lowering::lower(&edition, &mut scratch, profile::v3_text_bytes).unwrap();
        let decoded = core::str::from_utf8(decoded).unwrap();
        // Check byte_at even after removing the earlier unsupported STRLEN.
        let without_length = decoded.replace("    STRLEN ; line 11\n", "");
        let mut text_workspace = validation_workspace::new();
        let mut text_image = vec![0; crate::maximum_image_bytes];
        for edition in [decoded, &without_length] {
            assert_eq!(
                choice_records::encode(edition.as_bytes(), &mut text_image, &mut text_workspace),
                Err(error::unsupported)
            );
        }
    });
}

#[cfg(feature = "host_conformance")]
#[test]
fn text_byte_operations_validate_the_receiver_and_signed_index_kinds() {
    use crate::conformance::validate_binary_v3_text_bytes;

    checked(|| {
        let extra_index = [
            ("PUSH_CONST_STR", &["S0"][..]),
            ("PUSH_CONST_STR", &["S0"]),
            ("INTEROP_CALL", &["intrinsic", "text.byte_at", "2", "i64"]),
            ("RET", &[]),
        ];
        let non_text = [("PUSH_CONST", &["2"][..]), ("STRLEN", &[]), ("RET", &[])];
        for body in [&extra_index[..], &non_text[..]] {
            let edition = text_bytes_edition(body);
            let mut scratch = vec![0; maximum_decoded_bytes];
            let mut workspace = validation_workspace::new();
            assert_eq!(
                validate_binary_v3_text_bytes(&edition, 0, &mut scratch, &mut workspace).err(),
                Some(error::syntax)
            );
        }
    });
}

#[test]
fn immutable_array_admission_binds_the_wire_edition_and_requires_no_grant() {
    use binary_v3::{immutable_arrays, text_bytes};

    checked(|| {
        let mut body = vec![("PUSH_CONST", &["42"][..]); crate::maximum_array_literal_values];
        let maximum = std::format!("{}", crate::maximum_array_literal_values);
        let literal = [maximum.as_str(), "i64"];
        body.extend([
            ("NEW_ARRAY_LITERAL", &literal[..]),
            ("PUSH_CONST", &["0"]),
            ("CALL", &["array__push", "2"]),
            ("LEN", &[]),
            ("POP", &[]),
            ("PUSH_CONST_STR", &["S0"]),
            ("NEW_ARRAY_LITERAL", &["1", "text"]),
            ("PUSH_CONST", &["0"]),
            ("GET_INDEX", &[]),
            ("STRLEN", &[]),
            ("RET", &[]),
        ]);
        let edition = annotated_v3_edition(
            &body,
            "@ai_context(\"Read arrays\")",
            Some(("values: array<i64>", "array<i64>")),
        );
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut admit_scratch = vec![0; maximum_decoded_bytes];
        assert_eq!(
            text_bytes::encode(
                &edition,
                &mut image,
                &mut scratch,
                &mut validation_workspace::new(),
            ),
            Err(error::unsupported)
        );
        assert_eq!(
            immutable_arrays::encode(
                &binary_edition(version::v5, true),
                &mut image,
                &mut scratch,
                &mut validation_workspace::new(),
            ),
            Err(error::version)
        );
        assert!(image.iter().all(|&byte| byte == 0xa5));
        let length = immutable_arrays::encode(
            &edition,
            &mut image,
            &mut scratch,
            &mut validation_workspace::new(),
        )
        .unwrap();
        let package = &image[..length];
        assert_eq!(
            text_bytes::admit(
                package,
                0,
                &mut admit_scratch,
                &mut validation_workspace::new(),
            )
            .err(),
            Some(error::profile)
        );
        let mut workspace = validation_workspace::new();
        let witness =
            immutable_arrays::admit(package, 0, &mut admit_scratch, &mut workspace).unwrap();
        assert_eq!(witness.profile(), 25);
        assert_eq!(witness.edition(), edition);
        assert_eq!(witness.identity(), sha256(&edition));
        assert_eq!(witness.intent(), "Read arrays");
        assert_eq!(witness.required_services(), 0);
        assert_eq!(witness.granted_services(), 0);
        let instructions = &witness.program().instructions()[crate::maximum_array_literal_values..];
        assert_eq!(
            instructions[0].operation,
            operation::array_literal {
                count: crate::maximum_array_literal_values,
                element: crate::kind::integer,
            }
        );
        assert_eq!(instructions[2].operation, operation::call(1));
        assert_eq!(instructions[3].operation, operation::array_len);
        assert_eq!(instructions[8].operation, operation::array_get);
        assert_eq!(instructions[8].line, 11);
        assert_eq!(instructions[9].operation, operation::text_byte_length);
    });
}

#[test]
fn immutable_array_admission_checks_the_exact_wire_forms_and_array_kinds() {
    use binary_v3::immutable_arrays;

    checked(|| {
        let over_maximum = std::format!("{}", crate::maximum_array_literal_values + 1);
        let invalid: &[(&str, &[&str], error)] = &[
            (
                "NEW_ARRAY_LITERAL",
                &[over_maximum.as_str(), "i64"],
                error::limit,
            ),
            ("NEW_ARRAY_LITERAL", &["-1", "i64"], error::syntax),
            ("NEW_ARRAY_LITERAL", &["0", "i32"], error::unsupported),
            ("NEW_ARRAY_LITERAL", &["0", "u8"], error::unsupported),
            ("NEW_ARRAY_LITERAL", &["0"], error::syntax),
            ("NEW_ARRAY_LITERAL", &["1", "text"], error::syntax),
            ("LEN", &["i64"], error::syntax),
            ("LEN", &[], error::syntax),
            ("GET_INDEX", &["i64"], error::syntax),
            ("SET_INDEX", &[], error::unsupported),
            ("ALLOC", &["i64"], error::unsupported),
            ("FREE", &[], error::unsupported),
        ];
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut encode = |edition: &[u8]| {
            immutable_arrays::encode(
                edition,
                &mut image,
                &mut scratch,
                &mut validation_workspace::new(),
            )
        };
        let intent = "@ai_context(\"Check array forms\")";
        for &(opcode, args, expected) in invalid {
            let body = [("PUSH_CONST", &["0"][..]), (opcode, args), ("RET", &[])];
            let edition = annotated_v3_edition(&body, intent, None);
            assert_eq!(encode(&edition), Err(expected), "{opcode} {args:?}");
        }
        let body = [
            ("NEW_ARRAY_LITERAL", &["0", "text"][..]),
            ("PUSH_CONST_STR", &["S0"]),
            ("GET_INDEX", &[]),
            ("POP", &[]),
            ("PUSH_CONST", &["0"]),
            ("RET", &[]),
        ];
        let edition = annotated_v3_edition(&body, intent, None);
        assert_eq!(encode(&edition), Err(error::syntax));
        let body = [("PUSH_CONST", &["0"][..]), ("RET", &[])];
        for signature in [
            ("values: array<i32>", "array<i64>"),
            ("values: array<array<i64>>", "array<i64>"),
            ("values: array<i64>", "array<i32>"),
            ("values: array<i64>", "array< i64 >"),
        ] {
            let edition = annotated_v3_edition(&body, intent, Some(signature));
            assert_eq!(encode(&edition), Err(error::syntax), "{signature:?}");
        }
        assert!(image.iter().all(|&byte| byte == 0xa5));
    });
}

#[test]
fn immutable_array_admission_keeps_the_undeclared_push_fallback_closed() {
    use binary_v3::immutable_arrays;

    checked(|| {
        let edition = annotated_v3_edition(
            &[
                ("NEW_ARRAY_LITERAL", &["0", "i64"]),
                ("PUSH_CONST", &["42"]),
                ("CALL", &["array__push", "2"]),
                ("PUSH_CONST", &["0"]),
                ("RET", &[]),
            ],
            "@ai_context(\"Check array append resolution\")",
            None,
        );
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut workspace = validation_workspace::new();
        assert_eq!(
            immutable_arrays::encode(&edition, &mut image, &mut scratch, &mut workspace),
            Err(error::unsupported)
        );
        assert!(image.iter().all(|&byte| byte == 0xa5));
        let decoded =
            super::lowering::lower(&edition, &mut scratch, profile::v3_immutable_arrays).unwrap();
        let mut text_workspace = validation_workspace::new();
        let length = choice_records::encode(decoded, &mut image, &mut text_workspace).unwrap();
        let witness = choice_records::admit(&image[..length], 0, &mut text_workspace).unwrap();
        assert_eq!(
            witness.program().instructions()[2].operation,
            operation::array_push
        );
    });
}

#[test]
fn text_array_append_admission_binds_the_edition_and_grants_no_service() {
    use binary_v3::{immutable_arrays, text_array_append};

    checked(|| {
        let edition = annotated_v3_edition(
            &[
                ("NEW_ARRAY_LITERAL", &["0", "text"]),
                ("STORE_LOCAL", &["parts"]),
                ("LOAD_LOCAL", &["parts"]),
                ("PUSH_CONST_STR", &["S0"]),
                ("CALL", &["array__push", "2"]),
                ("LOAD_LOCAL", &["parts"]),
                ("LEN", &[]),
                ("RET", &[]),
            ],
            "@ai_context(\"Append text\")",
            None,
        );
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut admit_scratch = vec![0; maximum_decoded_bytes];
        let mut workspace = validation_workspace::new();
        assert_eq!(
            immutable_arrays::encode(
                &edition,
                &mut image,
                &mut scratch,
                &mut validation_workspace::new(),
            ),
            Err(error::unsupported)
        );
        assert!(image.iter().all(|&byte| byte == 0xa5));
        let length =
            text_array_append::encode(&edition, &mut image, &mut scratch, &mut workspace).unwrap();
        assert_eq!(
            immutable_arrays::admit(
                &image[..length],
                0,
                &mut admit_scratch,
                &mut validation_workspace::new(),
            )
            .err(),
            Some(error::profile)
        );
        let witness =
            text_array_append::admit(&image[..length], 0, &mut admit_scratch, &mut workspace)
                .unwrap();
        assert_eq!(witness.profile(), 26);
        assert_eq!(witness.edition(), edition);
        assert_eq!(witness.identity(), sha256(&edition));
        assert_eq!(witness.intent(), "Append text");
        assert_eq!(witness.required_services(), 0);
        assert_eq!(witness.granted_services(), 0);
        let append = witness.program().instructions()[4];
        assert_eq!(append.operation, operation::array_push_text);
        assert_eq!(append.line, 11);
    });
}

#[test]
fn text_array_append_admission_checks_reachable_operand_types_and_exact_call_arity() {
    use binary_v3::text_array_append;

    checked(|| {
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut encode = |body: &[(&str, &[&str])]| {
            let edition = annotated_v3_edition(body, "@ai_context(\"Check append\")", None);
            text_array_append::encode(
                &edition,
                &mut image,
                &mut scratch,
                &mut validation_workspace::new(),
            )
        };
        for (receiver, value) in [
            ("i64", ("PUSH_CONST", &["42"][..])),
            ("i64", ("PUSH_CONST_STR", &["S0"][..])),
            ("text", ("PUSH_CONST", &["42"][..])),
        ] {
            assert_eq!(
                encode(&[
                    ("NEW_ARRAY_LITERAL", &["0", receiver]),
                    value,
                    ("CALL", &["array__push", "2"]),
                    ("PUSH_CONST", &["0"]),
                    ("RET", &[]),
                ]),
                Err(error::syntax),
                "{receiver} {value:?}"
            );
        }
        for operation in [
            ("CALL", &["array__push", "1"][..]),
            ("CALL", &["array__push", "3"][..]),
            ("SET_INDEX", &[][..]),
            ("ALLOC", &["i64"][..]),
        ] {
            assert_eq!(
                encode(&[("PUSH_CONST", &["0"]), ("RET", &[]), operation]),
                Err(error::unsupported),
                "{operation:?}"
            );
        }
        assert!(image.iter().all(|&byte| byte == 0xa5));
    });
}

#[test]
fn text_array_append_admission_preserves_local_and_declared_resolution() {
    use binary_v3::text_array_append;

    checked(|| {
        let intent = "@ai_context(\"Resolve append\")";
        let shadowed = annotated_v3_edition(
            &[
                ("PUSH_CONST", &["0"]),
                ("STORE_LOCAL", &["array__push"]),
                ("NEW_ARRAY_LITERAL", &["0", "text"]),
                ("PUSH_CONST_STR", &["S0"]),
                ("CALL", &["array__push", "2"]),
                ("PUSH_CONST", &["0"]),
                ("RET", &[]),
            ],
            intent,
            None,
        );
        let declared = annotated_v3_edition(
            &[
                ("NEW_ARRAY_LITERAL", &["0", "text"]),
                ("PUSH_CONST", &["0"]),
                ("CALL", &["array__push", "2"]),
                ("LEN", &[]),
                ("RET", &[]),
            ],
            intent,
            Some(("values: array<text>", "array<text>")),
        );
        let mut image = vec![0; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut admit_scratch = vec![0; maximum_decoded_bytes];
        let mut workspace = validation_workspace::new();
        assert_eq!(
            text_array_append::encode(
                &shadowed,
                &mut image,
                &mut scratch,
                &mut validation_workspace::new(),
            ),
            Err(error::syntax)
        );
        let length =
            text_array_append::encode(&declared, &mut image, &mut scratch, &mut workspace).unwrap();
        let witness =
            text_array_append::admit(&image[..length], 0, &mut admit_scratch, &mut workspace)
                .unwrap();
        assert_eq!(
            witness.program().instructions()[2].operation,
            operation::call(1)
        );
    });
}

fn typed_record_edition(
    layouts: &[(&str, &[(&str, &str)])],
    body: &[(&str, &[&str])],
    helper: Option<(&str, &str)>,
) -> Vec<u8> {
    let mut types = Vec::from((layouts.len() as u32).to_le_bytes());
    for &(name, fields) in layouts {
        string(&mut types, name);
        types.extend((fields.len() as u32).to_le_bytes());
        for &(field, kind) in fields {
            string(&mut types, field);
            string(&mut types, kind);
        }
    }
    types.extend([0; 4]); // No enums.
    annotated_v3_edition_with_types(
        body,
        "@ai_context(\"Check typed fields\")",
        helper.map(|(parameter, result)| ("array__push", parameter, result)),
        &types,
    )
}

#[test]
fn typed_record_fields_admission_binds_exact_nominal_and_field_kinds() {
    use crate::kind;
    use binary_v3::{text_array_append, typed_record_fields};

    checked(|| {
        let body: &[(&str, &[&str])] = &[
            ("NEW_STRUCT", &["pkg::decoder"]),
            ("PUSH_CONST_STR", &["S0"]),
            ("SET_FIELD", &["label"]),
            ("PUSH_CONST", &["1"]),
            ("CAST", &["bool"]),
            ("SET_FIELD", &["open"]),
            ("NEW_ARRAY_LITERAL", &["0", "text"]),
            ("SET_FIELD", &["parts"]),
            ("NEW_STRUCT", &["pkg::text"]),
            ("SET_FIELD", &["record"]),
            ("PUSH_CONST", &["0"]),
            ("CALL", &["array__push", "2"]),
            ("GET_FIELD", &["count"]),
            ("RET", &[]),
        ];
        let decoder: &[(&str, &str)] = &[
            ("count", "i64"),
            ("label", "text"),
            ("open", "bool"),
            ("parts", "array<text>"),
            ("record", "pkg::text"),
            ("legacy", "String"),
            ("wire_parts", "array<String>"),
        ];
        let edition = typed_record_edition(
            &[("pkg::decoder", decoder), ("pkg::text", &[])],
            body,
            Some(("values: pkg::decoder", "pkg::decoder")),
        );
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        assert_eq!(
            text_array_append::encode(
                &edition,
                &mut image,
                &mut scratch,
                &mut validation_workspace::new()
            ),
            Err(error::syntax)
        );
        assert!(image.iter().all(|&byte| byte == 0xa5));
        let length = typed_record_fields::encode(
            &edition,
            &mut image,
            &mut scratch,
            &mut validation_workspace::new(),
        )
        .unwrap();
        let mut admit_scratch = vec![0; maximum_decoded_bytes];
        assert_eq!(
            text_array_append::admit(
                &image[..length],
                0,
                &mut admit_scratch,
                &mut validation_workspace::new()
            )
            .err(),
            Some(error::profile)
        );
        let mut workspace = validation_workspace::new();
        let witness =
            typed_record_fields::admit(&image[..length], 0, &mut admit_scratch, &mut workspace)
                .unwrap();
        assert_eq!(witness.profile(), 27);
        assert_eq!(witness.edition(), edition);
        assert_eq!(witness.identity(), sha256(&edition));
        assert_eq!(witness.intent(), "Check typed fields");
        assert_eq!(witness.required_services(), 0);
        assert_eq!(witness.granted_services(), 0);
        assert_eq!(
            witness.program().record_layouts()[0].field_kinds(),
            &[
                kind::integer,
                kind::text,
                kind::boolean,
                kind::array_text,
                kind::record(1),
                kind::text,
                kind::array_text,
            ]
        );
        let helper = &witness.program().functions()[1];
        assert_eq!(helper.parameter_kinds(), &[kind::record(0), kind::integer]);
        assert_eq!(helper.return_kind, Some(kind::record(0)));
        assert_eq!(
            witness.program().instructions()[11].operation,
            operation::call(1)
        );
        assert_eq!(witness.program().instructions()[11].line, 11);
    });
}

#[test]
fn typed_record_fields_admission_rejects_ambiguous_and_noncanonical_declarations() {
    use binary_v3::{text_array_append, typed_record_fields};

    checked(|| {
        let body: &[(&str, &[&str])] = &[("PUSH_CONST", &["0"]), ("RET", &[])];
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        for field in ["text", "bool"] {
            let edition = typed_record_edition(&[("decoder", &[("field", field)])], body, None);
            assert_eq!(
                text_array_append::encode(
                    &edition,
                    &mut image,
                    &mut scratch,
                    &mut validation_workspace::new()
                ),
                Err(error::unsupported),
                "{field}"
            );
        }
        for name in ["text", "TEXT", "bool", "Bool"] {
            let edition = typed_record_edition(&[(name, &[])], body, None);
            assert_eq!(
                typed_record_fields::encode(
                    &edition,
                    &mut image,
                    &mut scratch,
                    &mut validation_workspace::new()
                ),
                Err(error::unsupported),
                "{name}"
            );
        }
        for (field, reason) in [
            ("array<i64>", error::syntax),
            ("array< text >", error::syntax),
            ("array<array<text>>", error::syntax),
            ("any", error::unsupported),
            ("u8", error::unsupported),
        ] {
            let edition = typed_record_edition(&[("decoder", &[("field", field)])], body, None);
            assert_eq!(
                typed_record_fields::encode(
                    &edition,
                    &mut image,
                    &mut scratch,
                    &mut validation_workspace::new()
                ),
                Err(reason),
                "{field}"
            );
        }
        assert!(image.iter().all(|&byte| byte == 0xa5));
    });
}

#[test]
fn typed_record_fields_admission_checks_reachable_writes_and_nominal_calls() {
    use binary_v3::typed_record_fields;

    checked(|| {
        let layouts: &[(&str, &[(&str, &str)])] = &[
            (
                "alpha",
                &[
                    ("text_item", "text"),
                    ("flag", "bool"),
                    ("items", "array<text>"),
                ],
            ),
            ("beta", &[("other", "text")]),
        ];
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        for (field, value) in [
            ("text_item", ("PUSH_CONST", &["0"][..])),
            ("flag", ("PUSH_CONST", &["1"][..])),
            ("items", ("NEW_ARRAY_LITERAL", &["0", "i64"][..])),
        ] {
            let edition = typed_record_edition(
                layouts,
                &[
                    ("NEW_STRUCT", &["alpha"]),
                    value,
                    ("SET_FIELD", &[field]),
                    ("POP", &[]),
                    ("PUSH_CONST", &["0"]),
                    ("RET", &[]),
                ],
                None,
            );
            assert_eq!(
                typed_record_fields::encode(
                    &edition,
                    &mut image,
                    &mut scratch,
                    &mut validation_workspace::new()
                ),
                Err(error::syntax),
                "{field}"
            );
        }
        let wrong_receiver = typed_record_edition(
            layouts,
            &[
                ("NEW_STRUCT", &["beta"]),
                ("PUSH_CONST_STR", &["S0"]),
                ("SET_FIELD", &["text_item"]),
                ("POP", &[]),
                ("PUSH_CONST", &["0"]),
                ("RET", &[]),
            ],
            None,
        );
        let wrong_call = typed_record_edition(
            layouts,
            &[
                ("NEW_STRUCT", &["beta"]),
                ("PUSH_CONST", &["0"]),
                ("CALL", &["array__push", "2"]),
                ("POP", &[]),
                ("PUSH_CONST", &["0"]),
                ("RET", &[]),
            ],
            Some(("values: alpha", "alpha")),
        );
        for edition in [&wrong_receiver, &wrong_call] {
            assert_eq!(
                typed_record_fields::encode(
                    edition,
                    &mut image,
                    &mut scratch,
                    &mut validation_workspace::new()
                ),
                Err(error::syntax)
            );
        }
        assert!(image.iter().all(|&byte| byte == 0xa5));
    });
}

#[test]
fn typed_record_fields_admit_uninitialized_reads_for_runtime_checks() {
    use binary_v3::typed_record_fields;

    checked(|| {
        let mut image = vec![0; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        for field_type in ["text", "bool", "array<text>", "array<String>"] {
            let edition = typed_record_edition(
                &[("decoder", &[("item", field_type)])],
                &[
                    ("NEW_STRUCT", &["decoder"]),
                    ("GET_FIELD", &["item"]),
                    ("POP", &[]),
                    ("PUSH_CONST", &["0"]),
                    ("RET", &[]),
                ],
                None,
            );
            assert!(
                typed_record_fields::encode(
                    &edition,
                    &mut image,
                    &mut scratch,
                    &mut validation_workspace::new()
                )
                .is_ok()
            );
        }
    });
}

#[test]
fn byte_substring_admission_preserves_wire_identity_and_requires_no_grant() {
    use binary_v3::{byte_substring, typed_record_fields};

    checked(|| {
        let edition = text_bytes_edition(&[
            ("PUSH_CONST_STR", &["S0"]),
            ("PUSH_CONST", &["0"]),
            ("PUSH_CONST", &["1"]),
            ("CALL", &["String__substr", "3"]),
            ("STRLEN", &[]),
            ("RET", &[]),
        ]);
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut admit_scratch = vec![0; maximum_decoded_bytes];
        let mut workspace = validation_workspace::new();
        assert_eq!(
            typed_record_fields::encode(
                &edition,
                &mut image,
                &mut scratch,
                &mut validation_workspace::new(),
            ),
            Err(error::unsupported)
        );
        assert!(image.iter().all(|&byte| byte == 0xa5));
        let length =
            byte_substring::encode(&edition, &mut image, &mut scratch, &mut workspace).unwrap();
        assert_eq!(
            typed_record_fields::admit(
                &image[..length],
                0,
                &mut admit_scratch,
                &mut validation_workspace::new(),
            )
            .err(),
            Some(error::profile)
        );
        let witness =
            byte_substring::admit(&image[..length], 0, &mut admit_scratch, &mut workspace).unwrap();
        assert_eq!(witness.profile(), 28);
        assert_eq!(witness.edition(), edition);
        assert_eq!(witness.identity(), sha256(&edition));
        assert_eq!(witness.intent(), "Check text bytes");
        assert_eq!(witness.required_services(), 0);
        assert_eq!(witness.granted_services(), 0);
        let substring = witness.program().instructions()[3];
        assert_eq!(substring.operation, operation::text_substring);
        assert_eq!(substring.line, 11);
    });
}

#[test]
fn byte_substring_admission_checks_exact_call_and_operand_kinds() {
    use binary_v3::byte_substring;

    checked(|| {
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut encode = |body: &[(&str, &[&str])]| {
            byte_substring::encode(
                &text_bytes_edition(body),
                &mut image,
                &mut scratch,
                &mut validation_workspace::new(),
            )
        };
        let operands: [(&str, &[&str]); 3] = [
            ("PUSH_CONST_STR", &["S0"]),
            ("PUSH_CONST", &["0"]),
            ("PUSH_CONST", &["1"]),
        ];
        for (position, wrong) in [
            ("PUSH_CONST", &["0"][..]),
            ("PUSH_CONST_STR", &["S0"][..]),
            ("PUSH_CONST_STR", &["S0"][..]),
        ]
        .into_iter()
        .enumerate()
        {
            let mut body = [
                operands[0],
                operands[1],
                operands[2],
                ("CALL", &["String__substr", "3"]),
                ("STRLEN", &[]),
                ("RET", &[]),
            ];
            body[position] = wrong;
            assert_eq!(encode(&body), Err(error::syntax), "{position}");
        }
        for target in [
            &["String__substr", "2"][..],
            &["String__substr", "4"][..],
            &["String__substring", "3"][..],
            &["string__substr", "3"][..],
        ] {
            assert_eq!(
                encode(&[("PUSH_CONST", &["0"]), ("RET", &[]), ("CALL", target)]),
                Err(error::unsupported),
                "{target:?}"
            );
        }
        assert!(image.iter().all(|&byte| byte == 0xa5));
    });
}

#[test]
fn byte_substring_admission_prefers_local_and_declared_targets() {
    use binary_v3::byte_substring;

    checked(|| {
        let shadowed = text_bytes_edition(&[
            ("PUSH_CONST", &["0"]),
            ("STORE_LOCAL", &["String__substr"]),
            ("PUSH_CONST_STR", &["S0"]),
            ("PUSH_CONST", &["0"]),
            ("PUSH_CONST", &["1"]),
            ("CALL", &["String__substr", "3"]),
            ("STRLEN", &[]),
            ("RET", &[]),
        ]);
        let mut image = vec![0; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut admit_scratch = vec![0; maximum_decoded_bytes];
        let mut workspace = validation_workspace::new();
        assert_eq!(
            byte_substring::encode(
                &shadowed,
                &mut image,
                &mut scratch,
                &mut validation_workspace::new(),
            ),
            Err(error::syntax)
        );
        let helper = Some(("String__substr", "values: text", "text"));
        let intent = "@ai_context(\"Resolve substring\")";
        let wrong_arity = annotated_v3_edition_with_types(
            &[
                ("PUSH_CONST_STR", &["S0"]),
                ("PUSH_CONST", &["1"]),
                ("PUSH_CONST", &["1"]),
                ("CALL", &["String__substr", "3"]),
                ("STRLEN", &[]),
                ("RET", &[]),
            ],
            intent,
            helper,
            &[0; 8],
        );
        assert_eq!(
            byte_substring::encode(
                &wrong_arity,
                &mut image,
                &mut scratch,
                &mut validation_workspace::new(),
            ),
            Err(error::syntax)
        );
        let declared = annotated_v3_edition_with_types(
            &[
                ("PUSH_CONST_STR", &["S0"]),
                ("PUSH_CONST", &["1"]),
                ("CALL", &["String__substr", "2"]),
                ("STRLEN", &[]),
                ("RET", &[]),
            ],
            intent,
            helper,
            &[0; 8],
        );
        let length =
            byte_substring::encode(&declared, &mut image, &mut scratch, &mut workspace).unwrap();
        let witness =
            byte_substring::admit(&image[..length], 0, &mut admit_scratch, &mut workspace).unwrap();
        assert_eq!(
            witness.program().instructions()[2].operation,
            operation::call(1)
        );
    });
}

#[test]
fn panic_admission_prefers_local_and_declared_targets() {
    use binary_v3::sse_batch_helpers;

    checked(|| {
        let call = ("CALL", &["panic", "1"][..]);
        let message = ("PUSH_CONST_STR", &["S0"][..]);
        let local = text_bytes_edition(&[message, ("STORE_LOCAL", &["panic"]), message, call]);
        let helper = |body: &[(&str, &[&str])]| {
            annotated_v3_edition_with_types(
                body,
                "@ai_context(\"Check panic resolution\")",
                Some(("panic", "values: text", "text")),
                &[0; 8],
            )
        };
        let wrong_arity = helper(&[message, call]);
        let declared = helper(&[
            message,
            ("PUSH_CONST", &["1"]),
            ("CALL", &["panic", "2"]),
            ("STRLEN", &[]),
            ("RET", &[]),
        ]);
        let mut image = vec![0; crate::maximum_image_bytes];
        for edition in [&local, &wrong_arity] {
            assert_eq!(
                sse_batch_helpers::encode(
                    edition,
                    &mut image,
                    &mut vec![0; maximum_decoded_bytes],
                    &mut validation_workspace::new(),
                ),
                Err(error::syntax)
            );
        }
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut admit_scratch = vec![0; maximum_decoded_bytes];
        let mut workspace = validation_workspace::new();
        let length =
            sse_batch_helpers::encode(&declared, &mut image, &mut scratch, &mut workspace).unwrap();
        let witness =
            sse_batch_helpers::admit(&image[..length], 0, &mut admit_scratch, &mut workspace)
                .unwrap();
        assert_eq!(
            witness.program().instructions()[2].operation,
            operation::call(1)
        );
    });
}

#[test]
fn stream_condition_rechecks_a_local_after_late_predecessor_widening() {
    use binary_v3::{accept_stream_conditions, sse_batch_helpers};

    checked(|| {
        let local = &["$ny.temp.logical_and.0"][..];
        let prefix: &[(&str, &[&str])] = &[
            ("PUSH_CONST", &["0"]),
            ("JMP_IF", &["boolean_path"]),
            ("PUSH_CONST", &["0"]),
            ("STORE_LOCAL", local),
            ("JMP", &["joined"]),
            ("LABEL", &["boolean_path"]),
            ("PUSH_CONST", &["1"]),
            ("CAST", &["bool"]),
            ("STORE_LOCAL", local),
            // Delay the second predecessor until the join has been visited.
            ("JMP", &["first_delay"]),
            ("LABEL", &["first_delay"]),
            ("JMP", &["second_delay"]),
            ("LABEL", &["second_delay"]),
            ("JMP", &["joined"]),
            ("LABEL", &["joined"]),
            ("LOAD_LOCAL", local),
        ];
        let branch = &[
            ("JMP_IF_NOT", &["branch_end"][..]),
            ("PUSH_CONST", &["1"]),
            ("RET", &[]),
            ("LABEL", &["branch_end"]),
            ("PUSH_CONST", &["0"]),
            ("RET", &[]),
        ][..];
        let valid = text_bytes_edition(&[prefix, branch].concat());
        let escaping =
            text_bytes_edition(&[prefix, &[("CAST", &["i64"][..]), ("RET", &[])]].concat());
        let mut image = vec![0; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut workspace = validation_workspace::new();
        assert_eq!(
            sse_batch_helpers::encode(&valid, &mut image, &mut scratch, &mut workspace),
            Err(error::syntax)
        );
        let mut scratch = vec![0; maximum_decoded_bytes];
        assert_eq!(
            accept_stream_conditions::encode(&escaping, &mut image, &mut scratch, &mut workspace,),
            Err(error::syntax)
        );
        let mut scratch = vec![0; maximum_decoded_bytes];
        let length =
            accept_stream_conditions::encode(&valid, &mut image, &mut scratch, &mut workspace)
                .unwrap();
        let mut scratch = vec![0; maximum_decoded_bytes];
        let witness =
            accept_stream_conditions::admit(&image[..length], 0, &mut scratch, &mut workspace)
                .unwrap();
        assert_eq!(witness.profile(), 34);
        assert_eq!(witness.required_services(), 0);
    });
}

#[test]
fn chat_event_array_field_resolves_the_forward_nominal_layout() {
    use crate::{binary_v3::chat_event_arrays, kind};

    checked(|| {
        let turn = "antimatter::local_chat::Chat_turn";
        let event = "antimatter::local_chat::Chat_event";
        let types = |element: &str| {
            let mut types = Vec::from(2u32.to_le_bytes());
            string(&mut types, turn);
            types.extend(1u32.to_le_bytes());
            string(&mut types, "events");
            string(&mut types, "array<antimatter::local_chat::Chat_event>");
            string(&mut types, element);
            types.extend([0; 8]); // No element fields or enum layouts.
            types
        };
        let intent = "@ai_context(\"Check nominal event arrays\")";
        let absent = annotated_v3_edition_with_types(
            &[("PUSH_CONST", &["0"]), ("RET", &[])],
            intent,
            None,
            &types("antimatter::local_chat::Other_event"),
        );
        let valid = annotated_v3_edition_with_types(
            &[
                ("NEW_STRUCT", &[turn]),
                ("NEW_ARRAY_LITERAL", &["0", event]),
                ("SET_FIELD", &["events"]),
                ("GET_FIELD", &["events"]),
                ("LEN", &[]),
                ("RET", &[]),
            ],
            intent,
            None,
            &types(event),
        );
        let mut image = vec![0; crate::maximum_image_bytes];
        let mut absent_scratch = vec![0; maximum_decoded_bytes];
        let mut workspace = validation_workspace::new();
        assert_eq!(
            chat_event_arrays::encode(&absent, &mut image, &mut absent_scratch, &mut workspace,),
            Err(error::unsupported)
        );
        let mut scratch = vec![0; maximum_decoded_bytes];
        let length =
            chat_event_arrays::encode(&valid, &mut image, &mut scratch, &mut workspace).unwrap();
        let mut admit_scratch = vec![0; maximum_decoded_bytes];
        let witness =
            chat_event_arrays::admit(&image[..length], 0, &mut admit_scratch, &mut workspace)
                .unwrap();
        let layouts = witness.program().record_layouts();
        assert_eq!(witness.profile(), 35);
        assert_eq!(layouts[0].name, turn);
        assert_eq!(layouts[0].field_kinds(), &[kind::array_record(1)]);
        assert_eq!(layouts[1].name, event);
        assert_eq!(
            witness.program().instructions()[1].operation,
            operation::array_literal {
                count: 0,
                element: kind::record(1),
            }
        );
    });
}

#[test]
fn package_clock_authority_is_scoped_to_the_selected_profile_and_derived_from_code() {
    use binary_v3::{genuine_json_sse, monotonic_clock};

    checked(|| {
        let edition = annotated_v3_edition(
            &[("PUSH_CONST", &["0"]), ("RET", &[])],
            "@ai_context(\"Check clock authority\")",
            None,
        );
        let clock = authority::monotonic_clock_read;
        let mut workspace = validation_workspace::new();
        let mut image = vec![0; genuine_json_sse::maximum_image_bytes];
        let mut build_scratch = vec![0; genuine_json_sse::maximum_decoded_bytes];
        let length =
            genuine_json_sse::encode(&edition, &mut image, &mut build_scratch, &mut workspace)
                .unwrap();
        let mut legacy_ceiling = vec![0; genuine_json_sse::maximum_decoded_bytes];
        assert_eq!(
            genuine_json_sse::admit(&image[..length], clock, &mut legacy_ceiling, &mut workspace)
                .err(),
            Some(error::ceiling)
        );
        let mut forged = image[..length].to_vec();
        forged[image_header_bytes + 16..image_header_bytes + 24]
            .copy_from_slice(&clock.to_le_bytes());
        let mut legacy_manifest = vec![0; genuine_json_sse::maximum_decoded_bytes];
        assert_eq!(
            genuine_json_sse::admit(&forged, 0, &mut legacy_manifest, &mut workspace).err(),
            Some(error::unsupported)
        );

        let tag = monotonic_clock::derivation_profile.to_le_bytes();
        let mut retagged = forged.clone();
        retagged[12..16].copy_from_slice(&tag);
        retagged[image_header_bytes + 12..image_header_bytes + 16].copy_from_slice(&tag);
        let mut new_manifest = vec![0; monotonic_clock::maximum_decoded_bytes];
        assert_eq!(
            monotonic_clock::admit(&retagged, clock, &mut new_manifest, &mut workspace).err(),
            Some(error::mismatch)
        );
    });
}

const sse_event: &str = "nilweb::http::sse::sse_event";
const sse_event_option: &str = "nil::std::core::Option<nilweb::http::sse::sse_event>";
const sse_event_option_alias: &str = "nilweb::http::sse::Option_nilweb__http__sse__sse_event_";

fn sse_event_option_edition(
    enumerations: &[(&str, &str)],
    body: &[(&str, &[&str])],
    helper: Option<(&str, &str, &str)>,
) -> Vec<u8> {
    let mut types = sse_record_types();
    types.extend((enumerations.len() as u32).to_le_bytes());
    for &(name, payload) in enumerations {
        string(&mut types, name);
        types.extend(2u32.to_le_bytes());
        string(&mut types, "Some");
        string(&mut types, payload);
        string(&mut types, "None");
        string(&mut types, "");
    }
    annotated_v3_edition_with_types(
        body,
        "@ai_context(\"Check SSE event Option\")",
        helper,
        &types,
    )
}

fn sse_record_types() -> Vec<u8> {
    let mut types = Vec::from(2u32.to_le_bytes());
    for name in [sse_event, "unrelated"] {
        string(&mut types, name);
        types.extend(3u32.to_le_bytes());
        for field in ["name", "data", "last_event_id"] {
            string(&mut types, field);
            string(&mut types, "text");
        }
    }
    types
}

#[test]
fn event_option_admission_resolves_exact_choices_and_binds_wire_identity() {
    use crate::kind;
    use binary_v3::{byte_substring, event_option};

    checked(|| {
        let edition = sse_event_option_edition(
            &[
                (sse_event_option, sse_event),
                (sse_event_option_alias, sse_event),
                (sse_event_option_alias, sse_event),
            ],
            &[
                (
                    "NEW_VARIANT",
                    &["Option::None", "0", sse_event_option, "void"],
                ),
                ("IS_VARIANT", &["Option::None", sse_event_option, "void"]),
                ("POP", &[]),
                ("NEW_STRUCT", &[sse_event]),
                (
                    "NEW_VARIANT",
                    &["Option::Some", "1", sse_event_option, sse_event],
                ),
                ("PUSH_CONST", &["0"]),
                ("CALL", &["round_trip", "2"]),
                ("UNWRAP_VARIANT", &["1", sse_event_option, sse_event]),
                ("POP", &[]),
                ("PUSH_CONST", &["0"]),
                ("RET", &[]),
            ],
            Some((
                "round_trip",
                "values: nil::std::core::Option<nilweb::http::sse::sse_event>",
                sse_event_option,
            )),
        );
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut admit_scratch = vec![0; maximum_decoded_bytes];
        let mut workspace = validation_workspace::new();
        assert_eq!(
            byte_substring::encode(
                &edition,
                &mut image,
                &mut scratch,
                &mut validation_workspace::new()
            ),
            Err(error::unsupported)
        );
        assert!(image.iter().all(|&byte| byte == 0xa5));
        let length =
            event_option::encode(&edition, &mut image, &mut scratch, &mut workspace).unwrap();
        assert_eq!(
            byte_substring::admit(
                &image[..length],
                0,
                &mut admit_scratch,
                &mut validation_workspace::new()
            )
            .err(),
            Some(error::profile)
        );
        let witness =
            event_option::admit(&image[..length], 0, &mut admit_scratch, &mut workspace).unwrap();
        assert_eq!(witness.profile(), 29);
        assert_eq!(witness.edition(), edition);
        assert_eq!(witness.identity(), sha256(&edition));
        assert_eq!(witness.intent(), "Check SSE event Option");
        assert_eq!(witness.required_services(), 0);
        assert_eq!(witness.granted_services(), 0);

        let program = witness.program();
        let [layout] = program.enum_layouts() else {
            panic!("the verified aliases must map to one layout");
        };
        assert_eq!(layout.name, sse_event_option);
        let [some, none] = layout.variants() else {
            panic!("the canonical layout must have two variants");
        };
        assert_eq!(
            (some.name, some.payload_kind),
            ("Some", Some(kind::record(0)))
        );
        assert_eq!((none.name, none.payload_kind), ("None", None));
        assert_eq!(
            program.functions()[1].parameter_kinds(),
            &[kind::enumeration(0), kind::integer]
        );
        assert_eq!(
            program.functions()[1].return_kind,
            Some(kind::enumeration(0))
        );
        assert_eq!(
            program.instructions()[7].operation,
            operation::enum_unwrap_typed {
                layout: 0,
                payload: Some(kind::record(0))
            }
        );
        assert_eq!(program.instructions()[7].line, 11);
    });
}

#[test]
fn event_option_admission_checks_the_nominal_payload_and_alias_shape() {
    use binary_v3::event_option;

    checked(|| {
        let wrong_payload = sse_event_option_edition(
            &[(sse_event_option, sse_event)],
            &[
                ("NEW_STRUCT", &["unrelated"]),
                (
                    "NEW_VARIANT",
                    &["Option::Some", "1", sse_event_option, sse_event],
                ),
                ("POP", &[]),
                ("PUSH_CONST", &["0"]),
                ("RET", &[]),
            ],
            None,
        );
        let wrong_alias = sse_event_option_edition(
            &[
                (sse_event_option, sse_event),
                (sse_event_option_alias, sse_event),
                (sse_event_option_alias, "unrelated"),
            ],
            &[("PUSH_CONST", &["0"]), ("RET", &[])],
            None,
        );
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        for edition in [&wrong_payload, &wrong_alias] {
            assert_eq!(
                event_option::encode(
                    edition,
                    &mut image,
                    &mut scratch,
                    &mut validation_workspace::new()
                ),
                Err(error::syntax)
            );
            assert!(image.iter().all(|&byte| byte == 0xa5));
        }
    });
}

const wire_sse_result: &str =
    "nil::std::core::Result<nil::std::core::Option<nilweb::http::sse::sse_event,text>>";
const wire_sse_parameter: &str =
    "values: nil::std::core::Result<nil::std::core::Option<nilweb::http::sse::sse_event,text>>";

#[test]
fn sse_result_admission_checks_nested_payload_and_exact_signature() {
    use crate::kind;
    use binary_v3::{sse_process_line, text_from_byte};

    checked(|| {
        let body: &[(&str, &[&str])] = &[
            ("NEW_VARIANT", &["Option::None", "0"]),
            ("NEW_VARIANT", &["Result::Ok", "1"]),
            ("PUSH_CONST", &["0"]),
            ("CALL", &["round_trip", "2"]),
            ("STORE_LOCAL", &["result"]),
            ("LOAD_LOCAL", &["result"]),
            ("IS_VARIANT", &["Result::Ok"]),
            ("JMP_IF_NOT", &["done"]),
            ("LOAD_LOCAL", &["result"]),
            ("UNWRAP_VARIANT", &["1"]),
            ("IS_VARIANT", &["Option::None"]),
            ("POP", &[]),
            ("LABEL", &["done"]),
            ("PUSH_CONST", &["0"]),
            ("RET", &[]),
        ];
        let signature = Some(("round_trip", wire_sse_parameter, wire_sse_result));
        let edition = sse_event_option_edition(&[(sse_event_option, sse_event)], body, signature);
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut admit_scratch = vec![0; maximum_decoded_bytes];
        let mut workspace = validation_workspace::new();
        assert_eq!(
            text_from_byte::encode(
                &edition,
                &mut image,
                &mut scratch,
                &mut validation_workspace::new()
            ),
            Err(error::syntax)
        );
        assert!(image.iter().all(|&byte| byte == 0xa5));
        let mut wrong_body = body.to_vec();
        wrong_body[0] = ("PUSH_CONST", &["1"]);
        let wrong_payload =
            sse_event_option_edition(&[(sse_event_option, sse_event)], &wrong_body, signature);
        assert_eq!(
            sse_process_line::encode(
                &wrong_payload,
                &mut image,
                &mut scratch,
                &mut validation_workspace::new()
            ),
            Err(error::syntax)
        );
        assert!(image.iter().all(|&byte| byte == 0xa5));
        let length =
            sse_process_line::encode(&edition, &mut image, &mut scratch, &mut workspace).unwrap();
        assert_eq!(
            text_from_byte::admit(
                &image[..length],
                0,
                &mut admit_scratch,
                &mut validation_workspace::new()
            )
            .err(),
            Some(error::profile)
        );
        let witness =
            sse_process_line::admit(&image[..length], 0, &mut admit_scratch, &mut workspace)
                .unwrap();
        assert_eq!(witness.profile(), 31);
        assert_eq!(witness.edition(), edition);
        assert_eq!(witness.identity(), sha256(&edition));
        assert_eq!(witness.required_services(), 0);
        assert_eq!(witness.granted_services(), 0);

        let program = witness.program();
        let [option, result] = program.enum_layouts() else {
            panic!("expected the event Option and one synthetic Result");
        };
        assert_eq!(option.name, sse_event_option);
        assert_eq!(result.name, choice_records::sse_result_schema);
        let [ok, failed] = result.variants() else {
            panic!("expected exactly the Ok and Error variants");
        };
        assert_eq!(
            (ok.name, ok.payload_kind),
            ("Ok", Some(kind::enumeration(0)))
        );
        assert_eq!(
            (failed.name, failed.payload_kind),
            ("Error", Some(kind::text))
        );
        assert_eq!(
            program.functions()[1].parameter_kinds(),
            &[kind::enumeration(1), kind::integer]
        );
        assert_eq!(
            program.functions()[1].return_kind,
            Some(kind::enumeration(1))
        );
        assert_eq!(
            program.instructions()[9].operation,
            operation::enum_unwrap_typed {
                layout: 1,
                payload: Some(kind::enumeration(0)),
            }
        );
        assert_eq!(program.instructions()[9].line, 11);
    });
}

#[test]
fn sse_result_schema_and_signature_stay_outside_the_text_choice_profile() {
    assert_eq!(
        choice_records::schema(choice_records::sse_result_schema, edition_syntax::text),
        Err(error::syntax)
    );
    assert_eq!(
        choice_records::signature(choice_records::sse_result_signature, edition_syntax::text),
        Err(error::syntax)
    );
}

fn sse_feed_edition(body: &[(&str, &[&str])], helper: Option<(&str, &str, &str)>) -> Vec<u8> {
    let mut types = sse_record_types();
    types.extend(1u32.to_le_bytes());
    string(&mut types, choice_records::sse_feed_result_schema);
    types.extend(2u32.to_le_bytes());
    for (tag, payload) in [("Ok", choice_records::sse_event_array), ("Error", "text")] {
        string(&mut types, tag);
        string(&mut types, payload);
    }
    annotated_v3_edition_with_types(
        body,
        "@ai_context(\"Check SSE event batch\")",
        helper,
        &types,
    )
}

#[test]
fn sse_feed_admission_keeps_event_array_identity_through_calls_and_result_extraction() {
    use crate::{
        choice_records::{sse_event_array, sse_feed_result_schema},
        kind,
    };
    use binary_v3::{sse_feed, sse_process_line};

    checked(|| {
        let edition = sse_feed_edition(
            &[
                ("NEW_STRUCT", &[sse_event]),
                ("NEW_ARRAY_LITERAL", &["1", sse_event]),
                ("STORE_LOCAL", &["events"]),
                ("LOAD_LOCAL", &["events"]),
                ("NEW_STRUCT", &[sse_event]),
                ("CALL", &["array__push", "2"]),
                ("LOAD_LOCAL", &["events"]),
                ("PUSH_CONST", &["0"]),
                ("CALL", &["round_trip", "2"]),
                (
                    "NEW_VARIANT",
                    &["Result::Ok", "1", sse_feed_result_schema, sse_event_array],
                ),
                (
                    "UNWRAP_VARIANT",
                    &["1", sse_feed_result_schema, sse_event_array],
                ),
                ("STORE_LOCAL", &["batch"]),
                ("LOAD_LOCAL", &["batch"]),
                ("LEN", &[]),
                ("POP", &[]),
                ("LOAD_LOCAL", &["batch"]),
                ("PUSH_CONST", &["0"]),
                ("GET_INDEX", &[]),
                ("GET_FIELD", &["name"]),
                ("POP", &[]),
                ("PUSH_CONST", &["0"]),
                ("RET", &[]),
            ],
            Some((
                "round_trip",
                "values: array<nilweb::http::sse::sse_event>",
                sse_event_array,
            )),
        );
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut admit_scratch = vec![0; maximum_decoded_bytes];
        let mut workspace = validation_workspace::new();
        assert!(
            sse_process_line::encode(
                &edition,
                &mut image,
                &mut scratch,
                &mut validation_workspace::new()
            )
            .is_err()
        );
        assert!(image.iter().all(|&byte| byte == 0xa5));
        let length = sse_feed::encode(&edition, &mut image, &mut scratch, &mut workspace).unwrap();
        assert_eq!(
            sse_process_line::admit(
                &image[..length],
                0,
                &mut admit_scratch,
                &mut validation_workspace::new()
            )
            .err(),
            Some(error::profile)
        );
        let witness =
            sse_feed::admit(&image[..length], 0, &mut admit_scratch, &mut workspace).unwrap();
        assert_eq!(witness.profile(), 32);
        assert_eq!(witness.edition(), edition);
        assert_eq!(witness.identity(), sha256(&edition));
        assert_eq!(witness.intent(), "Check SSE event batch");
        assert_eq!(witness.required_services(), 0);
        assert_eq!(witness.granted_services(), 0);

        let program = witness.program();
        let [result] = program.enum_layouts() else {
            panic!("expected one explicit SSE batch Result");
        };
        assert_eq!(result.name, sse_feed_result_schema);
        let [ok, failed] = result.variants() else {
            panic!("expected the exact batch Result variants");
        };
        assert_eq!(
            (ok.name, ok.payload_kind),
            ("Ok", Some(kind::array_record(0)))
        );
        assert_eq!(
            (failed.name, failed.payload_kind),
            ("Error", Some(kind::text))
        );
        let helper = &program.functions()[1];
        assert_eq!(
            helper.parameter_kinds(),
            &[kind::array_record(0), kind::integer]
        );
        assert_eq!(helper.return_kind, Some(kind::array_record(0)));
        assert_eq!(
            program.instructions()[5].operation,
            operation::array_push_text_or_record
        );
        assert_eq!(
            program.instructions()[10].operation,
            operation::enum_unwrap_typed {
                layout: 0,
                payload: Some(kind::array_record(0)),
            }
        );
    });
}

#[test]
fn sse_feed_admission_refuses_unrelated_records_and_incorrect_result_payloads() {
    use crate::choice_records::{sse_event_array, sse_feed_result_schema};
    use binary_v3::sse_feed;

    checked(|| {
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        let mut scratch = vec![0; maximum_decoded_bytes];
        let wrong_literal: &[(&str, &[&str])] = &[
            ("NEW_STRUCT", &["unrelated"]),
            ("NEW_ARRAY_LITERAL", &["1", sse_event]),
            ("POP", &[]),
        ];
        let wrong_append: &[(&str, &[&str])] = &[
            ("NEW_ARRAY_LITERAL", &["0", sse_event]),
            ("NEW_STRUCT", &["unrelated"]),
            ("CALL", &["array__push", "2"]),
        ];
        let wrong_batch: &[(&str, &[&str])] = &[
            ("NEW_ARRAY_LITERAL", &["0", "text"]),
            (
                "NEW_VARIANT",
                &["Result::Ok", "1", sse_feed_result_schema, sse_event_array],
            ),
            ("POP", &[]),
        ];
        for instructions in [wrong_literal, wrong_append, wrong_batch] {
            let mut body = instructions.to_vec();
            body.extend([("PUSH_CONST", &["0"][..]), ("RET", &[])]);
            let edition = sse_feed_edition(&body, None);
            assert_eq!(
                sse_feed::encode(
                    &edition,
                    &mut image,
                    &mut scratch,
                    &mut validation_workspace::new()
                ),
                Err(error::syntax)
            );
            assert!(image.iter().all(|&byte| byte == 0xa5));
        }
    });
}
