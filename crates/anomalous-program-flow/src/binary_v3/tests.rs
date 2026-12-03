extern crate std;

use super::*;
use std::vec::Vec;

fn word(section: &mut Vec<u8>, value: u32) {
    section.extend(value.to_le_bytes());
}

fn string(section: &mut Vec<u8>, value: &str) {
    word(section, value.len() as u32);
    section.extend(value.as_bytes());
}

fn edition(flags: u32, sections: [&[u8]; 5]) -> Vec<u8> {
    let mut bytes = Vec::from(*b"NIL\0");
    word(&mut bytes, 3);
    word(&mut bytes, flags);
    word(&mut bytes, 5);
    let mut offset = 116;
    for (index, section) in sections.iter().enumerate() {
        word(&mut bytes, (index + 1) as u32);
        bytes.extend((offset as u64).to_le_bytes());
        bytes.extend((section.len() as u64).to_le_bytes());
        offset += section.len();
    }
    for section in sections {
        bytes.extend(section);
    }
    bytes
}

fn types() -> Vec<u8> {
    let mut bytes = Vec::new();
    word(&mut bytes, 1);
    string(&mut bytes, "tuple<text,i64>");
    word(&mut bytes, 2);
    for (name, kind) in [("0", "text"), ("1", "i64")] {
        string(&mut bytes, name);
        string(&mut bytes, kind);
    }
    word(&mut bytes, 1);
    string(&mut bytes, "@nil_tuple");
    word(&mut bytes, 1);
    string(&mut bytes, "Choice");
    word(&mut bytes, 1);
    string(&mut bytes, "None");
    string(&mut bytes, "");
    word(&mut bytes, 0);
    bytes
}

fn functions(instruction: &str, operands: &[&str]) -> Vec<u8> {
    let mut bytes = Vec::new();
    word(&mut bytes, 1);
    string(&mut bytes, "main");
    word(&mut bytes, 1);
    string(&mut bytes, "label: text");
    word(&mut bytes, 0);
    string(&mut bytes, "void");
    word(&mut bytes, 0);
    word(&mut bytes, 12);
    word(&mut bytes, 1);
    string(&mut bytes, "@ai_context(\"Describe a console call\")");
    word(&mut bytes, 1);
    string(&mut bytes, instruction);
    word(&mut bytes, operands.len() as u32);
    for operand in operands {
        string(&mut bytes, operand);
    }
    word(&mut bytes, 13);
    bytes
}

fn sample(types: &[u8], functions: &[u8]) -> Vec<u8> {
    let mut constants = Vec::new();
    word(&mut constants, 1);
    string(&mut constants, "S0");
    word(&mut constants, 2);
    constants.extend([0, 0xff]);
    let mut module = Vec::new();
    string(&mut module, "root");
    word(&mut module, 0);
    edition(2, [types, functions, &constants, &[0; 4], &module])
}

#[derive(Default)]
struct receipt<'a> {
    instruction: Option<(&'a str, u32, &'a str, &'a str, u32)>,
    annotation: Option<(type_kind, &'a str, &'a str)>,
}

impl<'a> observer<'a> for receipt<'a> {
    fn type_annotation(&mut self, kind: type_kind, owner: &'a str, annotation: &'a str) {
        self.annotation = Some((kind, owner, annotation));
    }

    fn instruction(
        &mut self,
        function: &'a str,
        index: u32,
        opcode: &'a str,
        operands: &[&'a str],
        line: u32,
    ) {
        self.instruction = Some((function, index, opcode, operands[1], line));
    }
}

struct ignore;

impl observer<'_> for ignore {}

#[test]
fn reports_borrowed_schema_annotations_and_structured_operands() {
    let bytes = sample(
        &types(),
        &functions("INTEROP_CALL", &["intrinsic", "console.write", "1", "void"]),
    );
    let mut receipt = receipt::default();
    let report = inspect(&bytes, bytes.len(), &mut receipt).unwrap();
    assert_eq!(report.module, "root");
    assert!(report.annotates_types);
    assert_eq!(
        (report.structs, report.fields, report.enums, report.variants),
        (1, 2, 1, 1)
    );
    assert_eq!(
        (report.functions, report.instructions, report.constants),
        (1, 1, 1)
    );
    assert_eq!(
        (report.type_annotations, report.ai_context_annotations),
        (1, 1)
    );
    assert_eq!(report.identity, sha256(&bytes));
    assert_eq!(
        receipt.annotation,
        Some((type_kind::structure, "tuple<text,i64>", "@nil_tuple"))
    );
    assert_eq!(
        receipt.instruction,
        Some(("main", 0, "INTEROP_CALL", "console.write", 13))
    );
}

#[test]
fn size_bound_applies_independently_of_the_executable_edition_limits() {
    let bytes = sample(&types(), &functions("RET", &[]));
    for cap in [0, bytes.len() - 1, maximum_inspection_bytes + 1] {
        assert_eq!(
            inspect(&bytes, cap, &mut ignore).unwrap_err(),
            inspection_error {
                section: "header",
                offset: 0,
                reason: error::limit
            }
        );
    }
}

#[test]
fn refuses_unconsumed_section_bytes_and_malformed_operands() {
    let mut types = types();
    types.push(0);
    let bytes = sample(&types, &functions("RET", &[]));
    let error = inspect(&bytes, bytes.len(), &mut ignore).unwrap_err();
    assert_eq!(
        (error.section, error.offset, error.reason),
        ("types", types.len() - 1, error::layout)
    );
    types.pop();
    let bytes = sample(&types, &functions("INTEROP_CALL", &["intrinsic"]));
    let error = inspect(&bytes, bytes.len(), &mut ignore).unwrap_err();
    assert_eq!((error.section, error.reason), ("functions", error::syntax));
    assert!(error.offset > 0);
}

#[test]
fn identical_compiler_enum_rows_are_kept_and_conflicts_are_refused() {
    for (second_variant, expected) in [("None", Ok(2)), ("Some", Err(error::syntax))] {
        let mut types = Vec::new();
        word(&mut types, 0);
        word(&mut types, 2);
        for tag in ["None", second_variant] {
            string(&mut types, "Choice");
            word(&mut types, 1);
            string(&mut types, tag);
            string(&mut types, "");
            word(&mut types, 0);
        }
        let bytes = sample(&types, &functions("RET", &[]));
        assert_eq!(
            inspect(&bytes, bytes.len(), &mut ignore)
                .map(|report| report.enums)
                .map_err(|failure| failure.reason),
            expected
        );
    }
}

#[test]
fn tuple_fields_must_match_their_ordered_types() {
    let mut wrong_types = types();
    let field = wrong_types
        .windows(8)
        .position(|value| value == b"\x04\0\0\0text")
        .unwrap()
        + 4;
    wrong_types[field..field + 4].copy_from_slice(b"bool");
    let bytes = sample(&wrong_types, &functions("RET", &[]));
    let error = inspect(&bytes, bytes.len(), &mut ignore).unwrap_err();
    assert_eq!((error.section, error.reason), ("types", error::syntax));

    let mut elements = Some("Option<array<text>>, i64");
    assert_eq!(tuple_element(&mut elements), Ok("Option<array<text>>"));
    assert_eq!(tuple_element(&mut elements), Ok("i64"));
    assert_eq!(elements, None);
}

#[test]
fn refuses_excessive_type_depth_unbalanced_delimiters_and_empty_return_types() {
    assert_eq!(type_spelling("Option<fn(i64) -> text>"), Ok(()));
    for malformed in ["Option<[i64)>", "fn(i64) -> ", " "] {
        assert_eq!(type_spelling(malformed), Err(error::syntax));
    }
    let deep = [b'<'; maximum_type_depth + 1];
    assert_eq!(
        type_spelling(core::str::from_utf8(&deep).unwrap()),
        Err(error::limit)
    );
}
