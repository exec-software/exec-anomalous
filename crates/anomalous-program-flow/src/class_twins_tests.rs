extern crate std;

use super::*;
use std::{format, string::String, vec};

const intent: &str = "@ai_context(\"Exercise abstract and inherited slots\")\n";
const abstract_slot: &str = "method sample - \"reader\" \"i64\" 1 1 0\n";
const relay_slot: &str = "method relay reader::relay \"reader\" \"i64\" 0 0 0\n";
const middle_slot: &str =
    "method sample constant_reader::sample \"constant_reader\" \"i64\" 1 0 0\n";
const leaf_slot: &str = "method sample offset_reader::sample \"offset_reader\" \"i64\" 1 0 0\n";
const relay_body: &str = "# declaration_line 1\nfunction reader::relay(self: reader) -> i64:\nCALL_METHOD reader sample 1\nRET\nend function\n";
const middle_body: &str = "# declaration_line 2\nfunction constant_reader::sample(self: constant_reader) -> i64:\nGET_FIELD level\nRET\nend function\n";
const leaf_body: &str = "# declaration_line 3\nfunction offset_reader::sample(self: offset_reader) -> i64:\nGET_FIELD offset\nRET\nend function\n";
const main_calls: &str = "NEW_STRUCT offset_reader\nCALL_METHOD offset_reader relay 1\nPOP\nNEW_STRUCT offset_reader\nCLASS_UPCAST reader\nCALL_METHOD reader sample 1\nRET";

fn checked(test: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

fn source(body: &str) -> String {
    format!(
        "# NIL Textual Module\nmodule root\n# Struct definitions\nstruct reader\nlevel: i64\nend struct\nstruct constant_reader\nlevel: i64\nend struct\nstruct offset_reader\noffset: i64\nlevel: i64\nend struct\nstruct spare\nlevel: i64\nend struct\nclass reader 1\n{abstract_slot}{relay_slot}end class\nclass constant_reader 0\nbase reader\n{middle_slot}end class\nclass offset_reader 0\nbase constant_reader\n{leaf_slot}end class\nclass spare 0\nend class\n{relay_body}{middle_body}{leaf_body}{intent}# declaration_line 4\nfunction main -> i64:\n{body}\nend function\n"
    )
}

fn validate(edition: &str) -> Result<(), error> {
    let mut workspace = validation_workspace::new();
    let mut output = vec![0xa5; maximum_image_bytes];
    let result = class_twins::encode(edition.as_bytes(), &mut output, &mut workspace);
    if result.is_err() {
        assert!(output.iter().all(|byte| *byte == 0xa5));
    }
    result.map(|_| ())
}

#[test]
fn class_twins_admits_abstract_signature_and_inherited_nonvirtual_body() {
    checked(|| {
        let edition = source(main_calls);
        let mut workspace = validation_workspace::new();
        let mut output = vec![0; maximum_image_bytes];
        assert_eq!(
            cross_language::encode(edition.as_bytes(), &mut output, &mut workspace),
            Err(error::unsupported)
        );
        let length = class_twins::encode(edition.as_bytes(), &mut output, &mut workspace).unwrap();
        let image = &output[..length];
        assert_eq!(get32(image, 12), 18);
        assert_eq!(get32(image, image_header_bytes + 12), 18);
        assert_eq!(
            cross_language::admit(image, 0, &mut workspace).err(),
            Some(error::profile)
        );
        let witness = class_twins::admit(image, 0, &mut workspace).unwrap();
        assert_eq!(witness.identity(), sha256(edition.as_bytes()));
        let program = witness.program();
        assert!(program.class_assignable(0, 2));
        assert!(!program.class_assignable(2, 0));
        assert!(!program.class_assignable(0, 3));
        let mut calls = program.instructions().iter().filter_map(|instruction| {
            if let operation::method_call {
                static_layout,
                slot,
                arguments,
            } = instruction.operation
            {
                Some((static_layout, slot, arguments))
            } else {
                None
            }
        });
        let (view, slot, arguments) = calls.next().unwrap();
        assert_eq!((view, arguments), (0, 1));
        assert_eq!(program.method_target(view, slot, 0), None);
        assert_eq!(
            program.method_target(view, slot, 2),
            Some(method_target {
                function: 2,
                receiver_layout: 2
            })
        );
        let (view, slot, arguments) = calls.next().unwrap();
        assert_eq!((view, arguments), (2, 1));
        assert_eq!(
            program.method_target(view, slot, 2),
            Some(method_target {
                function: 0,
                receiver_layout: 0
            })
        );
    });
}

#[test]
fn class_twins_rejects_invalid_abstract_slots_construction_and_static_calls() {
    checked(|| {
        for body in [
            "NEW_STRUCT reader\nPOP\nPUSH_CONST 0\nRET",
            "PUSH_CONST 0\nRET\nNEW_STRUCT reader",
            "NEW_STRUCT offset_reader\nCALL_METHOD reader sample 1\nRET",
            "NEW_STRUCT offset_reader\nCLASS_UPCAST reader\nCLASS_UPCAST constant_reader\nPOP\nPUSH_CONST 0\nRET",
            "PUSH_CONST 0\nRET\nCALL_METHOD reader sample 2",
        ] {
            assert!(validate(&source(body)).is_err(), "{body}");
        }
        let edition = source("PUSH_CONST 0\nRET");
        for changed in [
            edition.replace("class reader 1", "class reader 0"),
            edition.replace(abstract_slot, &abstract_slot.replace(" 1 1 ", " 0 1 ")),
            edition.replace(
                abstract_slot,
                &abstract_slot.replace("sample -", "sample reader::sample"),
            ),
            edition.replace(
                abstract_slot,
                &abstract_slot.replace("\"i64\"", "\"unknown\""),
            ),
            edition.replace(middle_slot, &middle_slot.replace(" 1 0 ", " 0 0 ")),
            edition.replace(middle_slot, "").replace(middle_body, ""),
        ] {
            assert_ne!(changed, edition);
            assert!(validate(&changed).is_err());
        }
    });
}

#[test]
fn class_twins_checks_depth_cycles_and_transitive_signature_identity() {
    checked(|| {
        let edition = source("PUSH_CONST 0\nRET");
        for (old, new) in [
            (
                "base constant_reader\n",
                "base constant_reader\nbase spare\n",
            ),
            ("class spare 0\n", "class spare 0\nbase offset_reader\n"),
            ("class reader 1\n", "class reader 1\nbase offset_reader\n"),
            ("class reader 1\n", "class reader 1\nbase reader\n"),
            ("offset: i64\nlevel: i64", "offset: i64\nlevel: String"),
        ] {
            let changed = edition.replace(old, new);
            assert_ne!(changed, edition);
            assert!(validate(&changed).is_err(), "{old} to {new}");
        }
        let inherited_abstract = edition
            .replace("class constant_reader 0", "class constant_reader 1")
            .replace(middle_slot, "")
            .replace(middle_body, "");
        assert_eq!(validate(&inherited_abstract), Ok(()));
        let incompatible = inherited_abstract
            .replace(leaf_slot, &leaf_slot.replace("\"i64\"", "\"i32\""))
            .replace(leaf_body, &leaf_body.replace("-> i64:", "-> i32:"));
        assert_eq!(validate(&incompatible), Err(error::syntax));
    });
}

#[cfg(feature = "host_conformance")]
#[test]
fn class_twins_keeps_raw_identity_and_whole_edition_console_ceiling() {
    checked(|| {
        let edition = source("PUSH_CONST 0\nRET").replace(intent, "").replace(
            "GET_FIELD offset\nRET",
            "GET_FIELD offset\nPUSH_CONST 1\nCALL println 1\nRET",
        );
        let mut workspace = validation_workspace::new();
        assert_eq!(validate(&edition), Err(error::intent));
        assert_eq!(
            conformance::validate_class_twins(edition.as_bytes(), 0, &mut workspace).err(),
            Some(error::ceiling)
        );
        let witness = conformance::validate_class_twins(
            edition.as_bytes(),
            authority::console_write,
            &mut workspace,
        )
        .unwrap();
        assert_eq!(witness.profile(), 18);
        assert_eq!(witness.intent(), None);
        assert_eq!(witness.identity(), sha256(edition.as_bytes()));
        assert_eq!(witness.required_services(), authority::console_write);
    });
}
