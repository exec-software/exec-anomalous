extern crate std;

use super::*;
use std::{format, string::String, vec};

const intent: &str = "@ai_context(\"Exercise typed choice record fields\")\n";
const source_header: &str = "# NIL Textual Module\nmodule root\n# String constants\nconst label = \"label\"\n# Struct definitions\nstruct app::Item\nname: String\nend struct\nstruct Slot\nmaybe: Option<app::Item>\noutcome: Result<app::Item, String>\ntext_result: Result<String, String>\nend struct\n# Enum definitions\nenum nil::std::core::Option<app::Item>\nNone\nSome: app::Item\nend enum\nenum nil::std::core::Result<app::Item,text>\nOk: app::Item\nError: text\nend enum\nenum nil::std::core::Result<text,text>\nOk: text\nError: text\nend enum\n";
const helper: &str = "# declaration_line 1\nfunction carry(outcome: Result<app::Item,text>, code: i64) -> Result<app::Item,text>:\nPOP\nRET\nend function\n";
const result_record_ops: &str = "NEW_STRUCT Slot\nNEW_STRUCT app::Item\nNEW_VARIANT Result::Ok 1 nil::std::core::Result<app::Item,text> app::Item\nPUSH_CONST 42\nCALL carry 2\nSET_FIELD outcome\nGET_FIELD outcome\nUNWRAP_VARIANT 1 nil::std::core::Result<app::Item,text> app::Item\nPOP\nPUSH_CONST_STR label\nPUSH_CONST_STR label\nCMP_EQ\nRET";

fn checked(test: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

fn edition(body: &str) -> String {
    format!(
        "{source_header}{helper}{intent}# declaration_line 2\nfunction main -> i64:\n{body}\nend function\n"
    )
}

fn validate(source: &str) -> Result<(), error> {
    let mut workspace = validation_workspace::new();
    let mut output = vec![0xa5; maximum_image_bytes];
    let result = choice_records::encode(source.as_bytes(), &mut output, &mut workspace);
    if result.is_err() {
        assert!(output.iter().all(|byte| *byte == 0xa5));
    }
    result.map(|_| ())
}

#[test]
fn choice_records_seals_canonical_aliases_payloads_and_text_equality() {
    checked(|| {
        let source = edition(result_record_ops);
        let mut workspace = validation_workspace::new();
        let mut image = vec![0; maximum_image_bytes];
        assert!(disjoint_classes::encode(source.as_bytes(), &mut image, &mut workspace).is_err());
        let size = choice_records::encode(source.as_bytes(), &mut image, &mut workspace).unwrap();
        let image = &image[..size];
        assert_eq!(get32(image, 12), 20);
        assert_eq!(get32(image, image_header_bytes + 12), 20);
        assert_eq!(
            disjoint_classes::admit(image, 0, &mut workspace).err(),
            Some(error::profile)
        );
        let witness = choice_records::admit(image, 0, &mut workspace).unwrap();
        assert_eq!(witness.identity(), sha256(source.as_bytes()));
        let plan = witness.program();
        assert_eq!(
            plan.record_layouts()[1].field_kinds(),
            &[
                kind::enumeration(0),
                kind::enumeration(1),
                kind::enumeration(2)
            ]
        );
        assert_eq!(plan.enum_layouts()[0].variants()[0].payload_kind, None);
        assert_eq!(
            plan.enum_layouts()[0].variants()[1].payload_kind,
            Some(kind::record(0))
        );
        assert_eq!(
            plan.enum_layouts()[1].variants()[1].payload_kind,
            Some(kind::text)
        );
        assert_eq!(
            plan.functions()[0].parameter_kinds(),
            &[kind::enumeration(1), kind::integer]
        );
        assert!(
            plan.instructions()
                .iter()
                .any(|instruction| instruction.operation
                    == operation::enum_unwrap_typed {
                        layout: 1,
                        payload: Some(kind::record(0))
                    })
        );
        assert!(
            plan.instructions()
                .iter()
                .any(|instruction| instruction.operation == operation::text_equal)
        );
    });
}

#[test]
fn choice_records_rejects_unbound_wrappers_payload_types_and_variant_metadata() {
    checked(|| {
        let source = edition("PUSH_CONST 0\nRET");
        for (old, new) in [
            (
                "maybe: Option<app::Item>",
                "maybe: Option<Option<app::Item>>",
            ),
            ("maybe: Option<app::Item>", "maybe: Option<i64>"),
            (
                "outcome: Result<app::Item, String>",
                "outcome: Result<app::Item,text>",
            ),
            (
                "outcome: Result<app::Item, String>",
                "outcome: Result<app::Item, text>",
            ),
            ("struct app::Item", "struct app::Other"),
            ("enum nil::std::core::Option", "enum other::Option"),
            ("None\nSome: app::Item\n", "None\n"),
            ("Some: app::Item", "Some: i64"),
            ("Some: app::Item", "Some: app::Item\nThird"),
            ("Error: text", "Error: String"),
            (
                "outcome: Result<app::Item,text>,",
                "outcome: Result<app::Item, text>,",
            ),
        ] {
            let changed = source.replacen(old, new, 1);
            assert_ne!(changed, source);
            assert!(validate(&changed).is_err(), "{old} to {new}");
        }
    });
}

#[test]
fn choice_records_checks_variant_and_operand_shapes_without_assuming_a_variant() {
    checked(|| {
        for body in [
            "PUSH_CONST 1\nNEW_VARIANT Option::Some 1 nil::std::core::Option<app::Item> app::Item\nPOP\nPUSH_CONST 0\nRET",
            "PUSH_CONST 1\nNEW_VARIANT Option::Some 1 nil::std::core::Option<app::Item> i64\nPOP\nPUSH_CONST 0\nRET",
            "NEW_VARIANT Option::None 0 nil::std::core::Option<app::Item> void\nUNWRAP_VARIANT 1 nil::std::core::Option<app::Item> i64\nRET",
            "NEW_VARIANT Option::None 0 nil::std::core::Option<app::Item> void\nIS_VARIANT Result::Ok nil::std::core::Result<app::Item,text> app::Item\nRET",
            "NEW_VARIANT Option::None 0 nil::std::core::Option<app::Item> void\nIS_VARIANT Option::None Option<app::Item> void\nRET",
            "PUSH_CONST_STR label\nPUSH_CONST 0\nCMP_EQ\nRET",
            "PUSH_CONST_STR label\nPUSH_CONST_STR label\nCMP_NE\nRET",
        ] {
            assert!(validate(&edition(body)).is_err(), "{body}");
        }
        // A valid requested kind describes the operation, not a proven case.
        // The executor refuses this particular None when asked for a record.
        let unchecked_case = "NEW_VARIANT Option::None 0 nil::std::core::Option<app::Item> void\nUNWRAP_VARIANT 1 nil::std::core::Option<app::Item> app::Item\nPOP\nPUSH_CONST 0\nRET";
        assert_eq!(validate(&edition(unchecked_case)), Ok(()));
    });
}

#[cfg(feature = "host_conformance")]
#[test]
fn choice_records_raw_witness_preserves_identity_intent_and_authority() {
    checked(|| {
        let raw = edition("PUSH_CONST 1\nCALL println 1\nPUSH_CONST 0\nRET").replace(intent, "");
        let mut workspace = validation_workspace::new();
        assert_eq!(validate(&raw), Err(error::intent));
        assert_eq!(
            conformance::validate_choice_records(raw.as_bytes(), 0, &mut workspace).err(),
            Some(error::ceiling)
        );
        let witness = conformance::validate_choice_records(
            raw.as_bytes(),
            authority::console_write,
            &mut workspace,
        )
        .unwrap();
        assert_eq!(witness.identity(), sha256(raw.as_bytes()));
        assert_eq!(witness.intent(), None);
        assert_eq!(witness.profile(), 20);
        assert_eq!(witness.required_services(), authority::console_write);
    });
}
