extern crate std;

use super::*;
use std::{format, string::String, vec};

const intent: &str = "@ai_context(\"Exercise bounded virtual dispatch\")\n";
const records: &str = "# Struct definitions\nstruct tour::base\noffset: i64\nend struct\nstruct tour::derived\nbonus: i64\noffset: i64\nend struct\nstruct tour::plain\noffset: i64\nend struct\n";
const base_method: &str = "method sample tour::base::sample \"tour::base\" \"i64\" 1 0 1 \"i64\"\n";
const override_method: &str =
    "method sample tour::derived::sample \"tour::derived\" \"i64\" 1 0 1 \"i64\"\n";
const base_body: &str = "# declaration_line 1\nfunction tour::base::sample(self: tour::base, raw: i64) -> i64:\nSTORE_LOCAL raw\nGET_FIELD offset\nLOAD_LOCAL raw\nADD i64\nRET\nend function\n";
const override_body: &str = "# declaration_line 2\nfunction tour::derived::sample(self: tour::derived, raw: i64) -> i64:\nSTORE_LOCAL raw\nGET_FIELD bonus\nLOAD_LOCAL raw\nADD i64\nRET\nend function\n";
const invoke: &str = "NEW_STRUCT tour::derived\nCLASS_UPCAST tour::base\nPUSH_CONST 40\nCALL_METHOD tour::base sample 2\nRET";

fn checked(test: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

fn source(override_slot: bool, body: &str) -> String {
    let (derived_method, derived_body) = if override_slot {
        (override_method, override_body)
    } else {
        ("", "")
    };
    format!(
        "# NIL Textual Module\nmodule root\n{records}class tour::base 0\n{base_method}end class\nclass tour::derived 0\nbase tour::base\n{derived_method}end class\n{base_body}{derived_body}{intent}# declaration_line 3\nfunction main -> i64:\n{body}\nend function\n"
    )
}

fn validate(edition: &str) -> Result<(), error> {
    let mut workspace = validation_workspace::new();
    let mut output = vec![0xa5; maximum_image_bytes];
    let result = cross_language::encode(edition.as_bytes(), &mut output, &mut workspace);
    if result.is_err() {
        assert!(output.iter().all(|byte| *byte == 0xa5));
    }
    result.map(|_| ())
}

#[test]
fn cross_language_binds_exact_override_and_same_slot_inherited_methods() {
    checked(|| {
        for overrides in [true, false] {
            let body = if overrides {
                invoke
            } else {
                "NEW_STRUCT tour::derived\nCLASS_UPCAST tour::derived\nPUSH_CONST 40\nCALL_METHOD tour::derived sample 2\nRET"
            };
            let edition = source(overrides, body);
            let mut workspace = validation_workspace::new();
            let mut output = vec![0; maximum_image_bytes];
            let length =
                cross_language::encode(edition.as_bytes(), &mut output, &mut workspace).unwrap();
            let image = &output[..length];
            assert_eq!(get32(image, 12), 17);
            assert_eq!(get32(image, image_header_bytes + 12), 17);
            assert_eq!(
                cross_book::admit(image, 0, &mut workspace).err(),
                Some(error::profile)
            );
            let witness = cross_language::admit(image, 0, &mut workspace).unwrap();
            assert_eq!(witness.identity(), sha256(edition.as_bytes()));
            let program = witness.program();
            let (view, slot, arity) = program
                .instructions()
                .iter()
                .find_map(|instruction| match instruction.operation {
                    operation::method_call {
                        static_layout,
                        slot,
                        arguments,
                    } => Some((static_layout, slot, arguments)),
                    _ => None,
                })
                .unwrap();
            assert_eq!(arity, 2);
            assert!(program.class_assignable(0, 0));
            assert!(program.class_assignable(0, 1));
            assert!(!program.class_assignable(1, 0));
            assert!(!program.class_assignable(2, 2));
            assert!(!program.class_assignable(0, u8::MAX));
            let expected_owner = u8::from(overrides);
            assert_eq!(
                program.method_target(view, slot, 1),
                Some(method_target {
                    function: usize::from(expected_owner),
                    receiver_layout: expected_owner,
                })
            );
            assert_eq!(program.method_target(view, slot, 2), None);
            assert_eq!(program.method_target(view, u8::MAX, 1), None);
        }
    });
}

#[test]
fn cross_language_refuses_forged_views_and_dead_method_shape_errors() {
    checked(|| {
        for body in [
            "NEW_STRUCT tour::derived\nPUSH_CONST 40\nCALL_METHOD tour::base sample 2\nRET",
            "NEW_STRUCT tour::derived\nCLASS_UPCAST tour::base\nPUSH_CONST 40\nCALL_METHOD tour::derived sample 2\nRET",
            "NEW_STRUCT tour::base\nCLASS_UPCAST tour::derived\nPUSH_CONST 0\nRET",
            "NEW_STRUCT tour::plain\nCLASS_UPCAST tour::base\nPUSH_CONST 0\nRET",
            "NEW_STRUCT tour::derived\nCLASS_UPCAST tour::base\nGET_FIELD bonus\nRET",
            "NEW_STRUCT tour::derived\nCLASS_UPCAST tour::base\nPUSH_CONST 1\nCAST bool\nCALL_METHOD tour::base sample 2\nRET",
            "PUSH_CONST 0\nRET\nCALL_METHOD tour::base sample 1",
            "PUSH_CONST 0\nRET\nCALL_METHOD tour::base absent 2",
            "NEW_STRUCT tour::base\nPUSH_CONST 40\nCALL tour::base::sample 2\nRET",
        ] {
            assert!(validate(&source(true, body)).is_err(), "{body}");
        }
    });
}

#[test]
fn cross_language_refuses_invalid_class_graphs_and_exact_signature_mismatches() {
    checked(|| {
        let edition = source(true, "PUSH_CONST 0\nRET");
        for (old, new) in [
            ("class tour::base 0", "class tour::base 1"),
            ("base tour::base", "base tour::plain"),
            ("base tour::base", "base tour::derived"),
            ("base tour::base", "base tour::base\nbase tour::base"),
            ("bonus: i64\noffset: i64", "bonus: i64"),
            ("bonus: i64\noffset: i64", "bonus: i64\noffset: String"),
            (" \"i64\" 1 0 1 \"i64\"", " \"i64\" 0 0 1 \"i64\""),
            (" \"i64\" 1 0 1 \"i64\"", " \"i64\" 1 0 0 \"i64\""),
            (" \"i64\" 1 0 1 \"i64\"", " \"i32\" 1 0 1 \"i64\""),
            ("self: tour::derived", "self: tour::base"),
            ("tour::derived::sample", "tour::base::sample"),
            (override_method, ""),
        ] {
            let changed = edition.replacen(old, new, 1);
            assert_ne!(changed, edition);
            assert!(validate(&changed).is_err(), "{old} to {new}");
        }
        let rewritten_override = edition.replace(
            override_method,
            &override_method.replace("1 \"i64\"", "1 \"i32\""),
        );
        assert_eq!(
            validate(&rewritten_override.replace(
                "self: tour::derived, raw: i64",
                "self: tour::derived, raw: i32"
            )),
            Err(error::syntax)
        );
        let chained = edition.replace(
            "class tour::base 0\n",
            "class tour::plain 0\nend class\nclass tour::base 0\nbase tour::plain\n",
        );
        assert_eq!(validate(&chained), Err(error::unsupported));
    });
}

#[cfg(feature = "host_conformance")]
#[test]
fn cross_language_authority_includes_unused_virtual_bodies_and_keeps_raw_intent_separate() {
    checked(|| {
        let authored = source(true, "PUSH_CONST 0\nRET").replace(
            "STORE_LOCAL raw\nGET_FIELD bonus",
            "STORE_LOCAL raw\nPUSH_CONST 1\nCALL println 1\nGET_FIELD bonus",
        );
        let edition = authored.replace(intent, "");
        assert_eq!(validate(&edition), Err(error::intent));
        let mut workspace = validation_workspace::new();
        assert_eq!(
            conformance::validate_cross_language(edition.as_bytes(), 0, &mut workspace).err(),
            Some(error::ceiling)
        );
        let witness = conformance::validate_cross_language(
            edition.as_bytes(),
            authority::console_write,
            &mut workspace,
        )
        .unwrap();
        assert_eq!(witness.edition(), edition.as_bytes());
        assert_eq!(witness.profile(), 17);
        assert_eq!(witness.intent(), None);
        assert_eq!(witness.required_services(), authority::console_write);
    });
}
