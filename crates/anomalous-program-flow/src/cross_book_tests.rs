extern crate std;

use super::*;
use std::{format, string::String, vec};

const intent: &str = "@ai_context(\"Exercise cross-book record and console forms\")\n";
const records: &str =
    "# Struct definitions\nstruct tour::surface\nlabel: String\nscale: i64\nend struct\n";
const class: &str = "class tour::surface 0\nend class\n";
const record_body: &str = "NEW_STRUCT tour::surface\nPUSH_CONST_STR text_value\nSET_FIELD label\nGET_FIELD label\nCALL println 1\nPUSH_CONST 0\nRET";

fn checked(test: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(8 * 1024 * 1024)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

fn authored(prefix: &str, body: &str) -> String {
    format!(
        "# NIL Textual Module\nmodule root\n# String constants\nconst text_value = \"text\"\n{prefix}{intent}# declaration_line 1\nfunction main -> i64:\n{body}\nend function\n"
    )
}

fn validate(source: &str, profile: parse_profile) -> Result<(), error> {
    let mut workspace = validation_workspace::new();
    let mut output = vec![0xa5; maximum_image_bytes];
    let result = encode_profile(source.as_bytes(), &mut output, &mut workspace, profile);
    if result.is_err() {
        assert!(output.iter().all(|byte| *byte == 0xa5));
    }
    result.map(|_| ())
}

#[test]
fn cross_book_tags_nominal_text_layout_and_console_authority() {
    checked(|| {
        let source = authored(&format!("{records}{class}"), record_body);
        let mut workspace = validation_workspace::new();
        let mut output = vec![0; maximum_image_bytes];
        let size = cross_book::encode(source.as_bytes(), &mut output, &mut workspace).unwrap();
        let image = &output[..size];
        assert_eq!(get32(image, 12), 16);
        assert_eq!(get32(image, image_header_bytes + 12), 16);
        assert_eq!(
            boolean_control::admit(image, authority::console_write, &mut workspace).err(),
            Some(error::profile)
        );
        assert_eq!(
            cross_book::admit(image, 0, &mut workspace).err(),
            Some(error::ceiling)
        );
        let witness = cross_book::admit(image, authority::console_write, &mut workspace).unwrap();
        assert_eq!(witness.profile(), 16);
        assert_eq!(witness.edition(), source.as_bytes());
        assert_eq!(witness.identity(), sha256(source.as_bytes()));
        assert_eq!(witness.required_services(), authority::console_write);
        let layouts = witness.program().record_layouts();
        assert_eq!(layouts.len(), 1);
        assert_eq!(layouts[0].name, "tour::surface");
        assert_eq!(layouts[0].field_kinds(), &[kind::text, kind::integer]);

        for tag_offset in [12, image_header_bytes + 12] {
            let mut changed = image.to_vec();
            put32(&mut changed, tag_offset, 15);
            let mut workspace = validation_workspace::new();
            assert_eq!(
                cross_book::admit(&changed, authority::console_write, &mut workspace).err(),
                Some(error::profile)
            );
        }
    });
}

#[test]
fn cross_book_refuses_nonempty_abstract_duplicate_unbound_and_wrapped_classes() {
    checked(|| {
        for marker in [
            "class tour::surface 1\nend class\n",
            "class tour::surface 0\nbase tour::base\nend class\n",
            "class tour::surface 0\nmethod paint - tour::surface void 0 0 0\nend class\n",
            "class tour::other 0\nend class\n",
            "class tour::surface<i64> 0\nend class\n",
            "class ref<tour::surface> 0\nend class\n",
            "class tour::surface 0\n",
            "class tour::surface 0\nend class\nclass tour::surface 0\nend class\n",
        ] {
            let source = authored(&format!("{records}{marker}"), "PUSH_CONST 0\nRET");
            assert!(
                validate(&source, parse_profile::cross_book).is_err(),
                "{marker}"
            );
        }
        let numeric = records.replace("label: String", "label: i64");
        let source = authored(&format!("{numeric}{class}"), "PUSH_CONST 0\nRET");
        assert_eq!(validate(&source, parse_profile::cross_book), Ok(()));
        assert_eq!(
            validate(&source, parse_profile::boolean_control),
            Err(error::unsupported)
        );
    });
}

#[test]
fn cross_book_keeps_text_field_kinds_and_previous_grammar_exact() {
    checked(|| {
        let text = authored(records, record_body);
        assert_eq!(validate(&text, parse_profile::cross_book), Ok(()));
        assert_eq!(
            validate(&text, parse_profile::boolean_control),
            Err(error::unsupported)
        );
        for bad in [
            text.replace("PUSH_CONST_STR text_value", "PUSH_CONST 1"),
            text.replace("SET_FIELD label", "SET_FIELD scale"),
            text.replace(
                "GET_FIELD label\nCALL println 1",
                "GET_FIELD label\nNEG i64\nPOP",
            ),
        ] {
            assert_eq!(
                validate(&bad, parse_profile::cross_book),
                Err(error::syntax)
            );
        }
        let wrong_spelling = text.replace("label: String", "label: text");
        assert_eq!(
            validate(&wrong_spelling, parse_profile::cross_book),
            Err(error::unsupported)
        );
    });
}

#[test]
fn cross_book_boolean_output_uses_only_builtin_call_resolution() {
    checked(|| {
        for output in [
            "CALL println 1",
            "CALL console__write 1",
            "CONSOLE_WRITELN",
            "INTEROP_CALL intrinsic console.write 1 void",
        ] {
            let source = authored(
                "",
                &format!("PUSH_CONST 1\nCAST bool\n{output}\nPUSH_CONST 0\nRET"),
            );
            let expected = if output.starts_with("CALL ") {
                Ok(())
            } else {
                Err(error::syntax)
            };
            assert_eq!(validate(&source, parse_profile::cross_book), expected);
            assert_eq!(
                validate(&source, parse_profile::boolean_control),
                Err(error::syntax)
            );
        }
    });
}

#[cfg(feature = "host_conformance")]
#[test]
fn cross_book_raw_witness_still_requires_ceiling_and_cannot_supply_authored_intent() {
    checked(|| {
        let raw = authored(&format!("{records}{class}"), record_body).replace(intent, "");
        let mut workspace = validation_workspace::new();
        assert_eq!(
            conformance::validate_cross_book(raw.as_bytes(), 0, &mut workspace).err(),
            Some(error::ceiling)
        );
        let witness = conformance::validate_cross_book(
            raw.as_bytes(),
            authority::console_write,
            &mut workspace,
        )
        .unwrap();
        assert_eq!(witness.profile(), 16);
        assert_eq!(witness.edition(), raw.as_bytes());
        assert_eq!(witness.intent(), None);
        assert_eq!(witness.identity(), sha256(raw.as_bytes()));
        assert_eq!(witness.required_services(), authority::console_write);
        assert_eq!(
            validate(&raw, parse_profile::cross_book),
            Err(error::intent)
        );
    });
}
