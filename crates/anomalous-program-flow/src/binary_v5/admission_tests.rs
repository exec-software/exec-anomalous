extern crate std;

use super::*;
use crate::tests::checked;
use crate::{authority, choice_records, image_header_bytes, sha256};
use std::{vec, vec::Vec};

fn string(bytes: &mut Vec<u8>, value: &str) {
    bytes.extend((value.len() as u32).to_le_bytes());
    bytes.extend(value.as_bytes());
}

fn binary_edition() -> Vec<u8> {
    let empty = 0u32.to_le_bytes();
    let mut functions = Vec::from(1u32.to_le_bytes());
    string(&mut functions, "main");
    functions.extend([0; 8]); // No parameters or generic parameters.
    string(&mut functions, "i64");
    functions.extend(empty); // No inline or test flags.
    functions.extend(1u32.to_le_bytes());
    functions.extend(1u32.to_le_bytes());
    string(&mut functions, "@ai_context(\"Check binary admission\")");
    functions.extend(4u32.to_le_bytes());
    for (opcode, args, source_line) in [
        ("PUSH_CONST", &["11"][..], 13u32),
        ("CALL", &["println", "1"][..], 13),
        ("PUSH_CONST", &["3"][..], 14),
        ("RET", &[][..], 14),
    ] {
        string(&mut functions, opcode);
        functions.extend((args.len() as u32).to_le_bytes());
        for arg in args {
            string(&mut functions, arg);
        }
        functions.extend(source_line.to_le_bytes());
    }
    let mut debug = Vec::from(1u32.to_le_bytes());
    debug.extend(4u32.to_le_bytes());
    for _ in 0..4 {
        string(&mut debug, "example.matrix");
        debug.extend(empty);
    }
    let mut module = Vec::new();
    string(&mut module, "root");
    module.extend(empty);
    let sections: [(u32, &[u8]); 7] = [
        (1, &[0; 8]),
        (7, &empty),
        (2, &functions),
        (3, &empty),
        (4, &empty),
        (5, &module),
        (8, &debug),
    ];
    let mut bytes = Vec::from(*b"NIL\0");
    bytes.extend(5u32.to_le_bytes());
    bytes.extend(empty);
    bytes.extend((sections.len() as u32).to_le_bytes());
    let mut offset = 16 + 20 * sections.len() as u64;
    for (kind, payload) in sections {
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

fn encode_edition(edition: &[u8], image: &mut [u8], capacity: usize) -> Result<usize, error> {
    let mut scratch = vec![0; capacity];
    let mut workspace = validation_workspace::new();
    encode(edition, image, &mut scratch, &mut workspace)
}

#[test]
fn binary_admission_binds_the_original_edition_and_wire_source_line() {
    checked(|| {
        let edition = binary_edition();
        let mut image = vec![0; crate::maximum_image_bytes];
        let length = encode_edition(&edition, &mut image, maximum_decoded_bytes).unwrap();
        let image = &image[..length];
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut workspace = validation_workspace::new();
        assert_eq!(
            choice_records::admit(image, authority::known, &mut workspace).err(),
            Some(error::profile)
        );
        let witness = admit(image, authority::known, &mut scratch, &mut workspace).unwrap();
        assert_eq!(witness.profile(), derivation_profile);
        assert_eq!(witness.edition(), edition);
        assert_eq!(witness.identity(), sha256(&edition));
        assert_eq!(witness.intent(), "Check binary admission");
        assert_eq!(witness.required_services(), authority::console_write);
        assert_eq!(witness.program().instructions()[0].line, 13);
        assert_eq!(
            witness.program().source_debug(0).unwrap().path().escaped(),
            "example.matrix"
        );
    });
}

#[test]
fn insufficient_decode_storage_cannot_publish_an_envelope() {
    checked(|| {
        let edition = binary_edition();
        let mut image = vec![0xa5; crate::maximum_image_bytes];
        assert_eq!(encode_edition(&edition, &mut image, 8), Err(error::output));
        assert!(image.iter().all(|&byte| byte == 0xa5));
    });
}

#[test]
fn binary_admission_rejects_a_mismatch_between_manifest_and_code() {
    checked(|| {
        let edition = binary_edition();
        let mut image = vec![0; crate::maximum_image_bytes];
        let length = encode_edition(&edition, &mut image, maximum_decoded_bytes).unwrap();
        let image = &mut image[..length];
        image[image_header_bytes + 16..image_header_bytes + 24].fill(0);
        let mut scratch = vec![0; maximum_decoded_bytes];
        let mut workspace = validation_workspace::new();
        assert_eq!(
            admit(image, 0, &mut scratch, &mut workspace).err(),
            Some(error::mismatch)
        );
    });
}
