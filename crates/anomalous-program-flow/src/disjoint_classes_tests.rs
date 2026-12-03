extern crate std;

use super::*;
use std::{format, string::String, vec};

const intent: &str = "@ai_context(\"Exercise disjoint class inheritance\")\n";
const joined_body: &str = "LOAD_LOCAL self\nCALL_METHOD joined tag_of 1\nRET";
const main_calls: &str = "NEW_STRUCT joined\nCALL_METHOD joined identity 1\nPOP\nNEW_STRUCT joined\nCLASS_UPCAST reader_root\nCALL_METHOD reader_root sample 1\nRET";

fn checked(test: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

fn source(first: &str, second: &str, body: &str) -> String {
    format!(
        "# NIL Textual Module\nmodule root\n# Struct definitions\nstruct reader_root\nlevel: i64\nend struct\nstruct reader\nlevel: i64\nend struct\nstruct tag_root\ntag: String\nend struct\nstruct tagged\ntag: String\nend struct\nstruct joined\ntag: String\nlevel: i64\nend struct\nstruct spare\ntag: String\nlevel: i64\nend struct\nclass reader_root 1\nmethod sample - \"reader_root\" \"i64\" 1 1 0\nend class\nclass reader 0\nbase reader_root\nmethod sample reader::sample \"reader\" \"i64\" 1 0 0\nend class\nclass tag_root 0\nmethod tag_of tag_root::tag_of \"tag_root\" \"text\" 0 0 0\nend class\nclass tagged 0\nbase tag_root\nend class\nclass joined 0\nbase {first}\nbase {second}\nmethod sample joined::sample \"joined\" \"i64\" 1 0 0\nmethod identity joined::identity \"joined\" \"text\" 0 0 0\nend class\nclass spare 0\nend class\n# declaration_line 1\nfunction reader::sample(self: reader) -> i64:\nGET_FIELD level\nRET\nend function\n# declaration_line 2\nfunction tag_root::tag_of(self: tag_root) -> text:\nGET_FIELD tag\nRET\nend function\n# declaration_line 3\nfunction joined::sample(self: joined) -> i64:\nGET_FIELD level\nRET\nend function\n# declaration_line 4\nfunction joined::identity(self: joined) -> text:\nSTORE_LOCAL self\n{joined_body}\nend function\n{intent}# declaration_line 5\nfunction main -> i64:\n{body}\nend function\n"
    )
}

fn validate(edition: &str) -> Result<(), error> {
    let mut workspace = validation_workspace::new();
    let mut output = vec![0xa5; maximum_image_bytes];
    let result = disjoint_classes::encode(edition.as_bytes(), &mut output, &mut workspace);
    if result.is_err() {
        assert!(output.iter().all(|byte| *byte == 0xa5));
    }
    result.map(|_| ())
}

#[test]
fn disjoint_classes_selects_same_inherited_owners_in_either_base_order() {
    checked(|| {
        for (first, second) in [("reader", "tagged"), ("tagged", "reader")] {
            let edition = source(first, second, main_calls);
            let mut workspace = validation_workspace::new();
            let mut output = vec![0; maximum_image_bytes];
            assert_eq!(
                class_twins::encode(edition.as_bytes(), &mut output, &mut workspace),
                Err(error::unsupported)
            );
            let size =
                disjoint_classes::encode(edition.as_bytes(), &mut output, &mut workspace).unwrap();
            let image = &output[..size];
            assert_eq!(get32(image, 12), 19);
            assert_eq!(get32(image, image_header_bytes + 12), 19);
            assert_eq!(
                class_twins::admit(image, 0, &mut workspace).err(),
                Some(error::profile)
            );
            let witness = disjoint_classes::admit(image, 0, &mut workspace).unwrap();
            let program = witness.program();
            assert_eq!(witness.identity(), sha256(edition.as_bytes()));
            assert!((0..4).all(|layout| program.class_assignable(layout, 4)));
            assert!(!program.class_assignable(5, 4));
            assert!(!program.class_assignable(1, 3));
            for (view, expected) in [(4, (1, 2)), (0, (2, 4))] {
                let slot = program
                    .instructions()
                    .iter()
                    .find_map(|instruction| {
                        if let operation::method_call {
                            static_layout,
                            slot,
                            arguments: 1,
                        } = instruction.operation
                            && static_layout == view
                        {
                            Some(slot)
                        } else {
                            None
                        }
                    })
                    .unwrap();
                assert_eq!(
                    program.method_target(view, slot, 4),
                    Some(method_target {
                        function: expected.0,
                        receiver_layout: expected.1
                    })
                );
                assert_eq!(program.method_target(view, slot, 5), None);
            }
        }
    });
}

#[test]
fn disjoint_classes_refuses_inherited_field_and_method_collisions_in_both_orders() {
    checked(|| {
        let sample = "method sample tag_root::sample \"tag_root\" \"i64\" 1 0 0\n";
        let function = "# declaration_line 6\nfunction tag_root::sample(self: tag_root) -> i64:\nPOP\nPUSH_CONST 0\nRET\nend function\n";
        for (first, second) in [("reader", "tagged"), ("tagged", "reader")] {
            let edition = source(first, second, "PUSH_CONST 0\nRET");
            let field_collision = edition
                .replace(
                    "struct tag_root\ntag: String",
                    "struct tag_root\ntag: String\nlevel: i64",
                )
                .replace(
                    "struct tagged\ntag: String",
                    "struct tagged\ntag: String\nlevel: i64",
                );
            assert_eq!(validate(&field_collision), Err(error::unsupported));
            // The joined class already declares sample, but that declaration
            // does not make duplicate inherited names eligible for admission.
            let method_collision = edition
                .replace("class tag_root 0\n", &format!("class tag_root 0\n{sample}"))
                .replace(intent, &format!("{function}{intent}"));
            assert_eq!(validate(&method_collision), Err(error::unsupported));
        }
    });
}

#[test]
fn disjoint_classes_refuses_overlapping_branches_wide_ancestry_and_wrong_views() {
    checked(|| {
        let edition = source("reader", "tagged", "PUSH_CONST 0\nRET");
        for changed in [
            source("reader", "reader", "PUSH_CONST 0\nRET"),
            source("reader", "reader_root", "PUSH_CONST 0\nRET"),
            edition.replace(
                "base tagged\nmethod sample",
                "base tagged\nbase spare\nmethod sample",
            ),
            edition.replace("class spare 0\n", "class spare 0\nbase joined\n"),
            edition
                .replace(
                    "struct tagged\ntag: String",
                    "struct tagged\ntag: String\nlevel: i64",
                )
                .replace(
                    "class tagged 0\nbase tag_root",
                    "class tagged 0\nbase reader_root",
                ),
            edition.replace("struct joined\ntag: String", "struct joined\ntag: i64"),
            source(
                "reader",
                "tagged",
                "NEW_STRUCT joined\nCLASS_UPCAST reader\nCLASS_UPCAST tagged\nPOP\nPUSH_CONST 0\nRET",
            ),
            source(
                "reader",
                "tagged",
                "NEW_STRUCT joined\nCLASS_UPCAST reader\nGET_FIELD tag\nPOP\nPUSH_CONST 0\nRET",
            ),
        ] {
            assert_ne!(changed, edition);
            assert!(validate(&changed).is_err());
        }
    });
}

#[cfg(feature = "host_conformance")]
#[test]
fn disjoint_classes_raw_validation_keeps_intent_and_console_authority_separate() {
    checked(|| {
        let edition = source("reader", "tagged", "PUSH_CONST 0\nRET")
            .replace(intent, "")
            .replace(
                joined_body,
                &format!("PUSH_CONST 1\nCALL println 1\n{joined_body}"),
            );
        let mut workspace = validation_workspace::new();
        assert_eq!(validate(&edition), Err(error::intent));
        assert_eq!(
            conformance::validate_disjoint_classes(edition.as_bytes(), 0, &mut workspace).err(),
            Some(error::ceiling)
        );
        let witness = conformance::validate_disjoint_classes(
            edition.as_bytes(),
            authority::console_write,
            &mut workspace,
        )
        .unwrap();
        assert_eq!(witness.profile(), 19);
        assert_eq!(witness.intent(), None);
        assert_eq!(witness.identity(), sha256(edition.as_bytes()));
        assert_eq!(witness.required_services(), authority::console_write);
    });
}
