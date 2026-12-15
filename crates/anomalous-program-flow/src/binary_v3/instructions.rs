//! Serialized operand shapes from the pinned NIL loader, limited to the
//! Antimatter Next opcode families and their adjacent call and console forms.

use super::type_spelling;
use crate::{
    error, identifier, local_identifier, parse_profile, record_identifier, typed_scalars, unsigned,
};

const maximum_call_arity: usize = 65_536;
const maximum_array_elements: usize = 1_000_000;
const nonvoid_fallthrough: &str = "$ny.generated.nonvoid-fallthrough";

pub(super) fn validate(opcode: &str, args: &[&str]) -> Result<(), error> {
    match (opcode, args) {
        (
            "CMP_EQ" | "CMP_NE" | "CMP_LT" | "CMP_LE" | "CMP_GT" | "CMP_GE" | "CONSOLE_WRITE"
            | "CONSOLE_WRITELN" | "GET_INDEX" | "LEN" | "NOP" | "NOT" | "POP" | "RET" | "SET_INDEX"
            | "STRLEN" | "STR_CONCAT" | "TIME_NOW" | "TIME_SLEEP" | "TO_STRING",
            [],
        )
        | ("RET", [nonvoid_fallthrough]) => Ok(()),
        ("ADD" | "SUB" | "MUL" | "DIV" | "MOD" | "NEG", [] | ["i32" | "i64" | "u8" | "f64"])
        | ("BIT_AND" | "BIT_OR" | "BIT_XOR" | "SHL" | "SHR", [] | ["i32" | "i64" | "u8"]) => Ok(()),
        (
            "CAST" | "TO_STRING",
            ["i32" | "int" | "i64" | "u8" | "bool" | "f64" | "text" | "string" | "String"],
        ) => Ok(()),
        ("PUSH_CONST", [value]) => {
            // The pinned binary loader permits a leading plus on decimal
            // integers as well as hexadecimal integers and binary64 literals.
            let spelling = if let Some(magnitude) = value.strip_prefix('+') {
                if magnitude.starts_with(['+', '-']) {
                    return Err(error::syntax);
                }
                magnitude
            } else {
                value
            };
            typed_scalars::literal(spelling).map(|_| ())
        }
        ("PUSH_CONST_STR" | "JMP" | "JMP_IF" | "JMP_IF_NOT" | "LABEL", [name]) => identifier(name),
        ("GET_FIELD" | "SET_FIELD", [name]) if name.starts_with(|ch: char| ch.is_ascii_digit()) => {
            // Tuple slots use decimal field keys in the serialized body.
            unsigned(name).map(|_| ())
        }
        ("GET_FIELD" | "SET_FIELD", [name]) => identifier(name),
        ("LOAD_LOCAL" | "STORE_LOCAL", [name]) => {
            local_identifier(name, parse_profile::hygienic_locals)
        }
        (
            "LOAD_GLOBAL" | "STORE_GLOBAL",
            [name]
            | [
                name,
                "text" | "bool" | "u8" | "i32" | "i64" | "f64" | "anything",
            ],
        ) => record_identifier(name),
        ("CALL", [target, arity]) => {
            call_target(target)?;
            count(arity, maximum_call_arity).map(|_| ())
        }
        ("PUSH_FN_PTR", [target]) => call_target(target),
        ("NEW_STRUCT", [name]) => type_spelling(name),
        ("NEW_ARRAY_LITERAL", [arity, element]) => {
            count(arity, maximum_array_elements)?;
            type_spelling(element)
        }
        ("NEW_ARRAY_LITERAL", [arity]) => count(arity, maximum_array_elements).map(|_| ()),
        ("IS_VARIANT", [tag]) => record_identifier(tag),
        ("IS_VARIANT", [tag, kind, payload]) => {
            record_identifier(tag)?;
            type_spelling(kind)?;
            type_spelling(payload)
        }
        ("NEW_VARIANT", [tag, arity, metadata @ ..]) if matches!(metadata.len(), 0 | 2) => {
            record_identifier(tag)?;
            variant_payload(arity, metadata)
        }
        ("UNWRAP_VARIANT", []) => Ok(()),
        ("UNWRAP_VARIANT", [arity, metadata @ ..]) if matches!(metadata.len(), 0 | 2) => {
            variant_payload(arity, metadata)
        }
        ("INTEROP_CALL", _) => interop(args),
        _ => Err(error::unsupported),
    }
}

fn call_target(value: &str) -> Result<(), error> {
    // Runtime CALL resolves a function name or a local containing a function
    // name. Reserved dispatch operands are not names in this inspection slice.
    if value.starts_with('@') {
        return Err(error::unsupported);
    }
    local_identifier(value, parse_profile::hygienic_locals)
}

fn count(value: &str, maximum: usize) -> Result<usize, error> {
    let count = unsigned(value.strip_prefix('+').unwrap_or(value))?;
    if count > maximum {
        return Err(error::limit);
    }
    Ok(count)
}

fn variant_payload(arity: &str, metadata: &[&str]) -> Result<(), error> {
    let arity = count(arity, maximum_call_arity)?;
    if let [kind, payload] = metadata {
        type_spelling(kind)?;
        type_spelling(payload)?;
        // A tuple<A,B> is a single value. Parenthesized lists of multiple
        // payload values need a separate shape.
        if payload.starts_with('(') {
            return Err(error::unsupported);
        }
        if arity != usize::from(*payload != "void") {
            return Err(error::syntax);
        }
    }
    Ok(())
}

fn interop(args: &[&str]) -> Result<(), error> {
    let [provider, target, arity, result, metadata @ ..] = args else {
        return Err(error::syntax);
    };
    identifier(provider)?;
    for segment in target.split('.') {
        identifier(segment)?;
    }
    let arity = count(arity, maximum_call_arity)?;
    if let Some(ret) = result.strip_prefix("struct:") {
        let (size, name) = ret.split_once(':').ok_or(error::syntax)?;
        if count(size, i32::MAX as usize)? == 0 {
            return Err(error::syntax);
        }
        type_spelling(name)?;
    } else {
        type_spelling(result)?;
    }
    match metadata {
        [] => Ok(()),
        [types] if *provider != "intrinsic" => {
            // The pinned FFI consumes a flat comma-separated list. Intrinsics
            // with an additional element-type operand have a separate shape.
            let mut parameters = 0;
            for parameter in types.split(',') {
                type_spelling(parameter)?;
                if parameter == "void" || parameter != parameter.trim() {
                    return Err(error::syntax);
                }
                parameters += 1;
            }
            if parameters != arity {
                return Err(error::syntax);
            }
            Ok(())
        }
        _ => Err(error::unsupported),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_present_type_and_operand_shapes() {
        for (opcode, args) in [
            ("PUSH_CONST", &["+42"][..]),
            ("PUSH_CONST", &["-0x8000000000000000"]),
            ("PUSH_CONST", &["1e-320"]),
            ("STORE_LOCAL", &["$ny.local.2.answer"]),
            ("LOAD_GLOBAL", &["app::globals::flag", "bool"]),
            ("NEW_STRUCT", &["tuple<text,i64>"]),
            ("GET_FIELD", &["0"]),
            (
                "NEW_VARIANT",
                &["Option::None", "0", "Option<text>", "void"],
            ),
            (
                "UNWRAP_VARIANT",
                &["1", "Option<array<text>>", "array<text>"],
            ),
            ("RET", &[nonvoid_fallthrough]),
        ] {
            assert_eq!(validate(opcode, args), Ok(()));
        }
    }

    #[test]
    fn distinguishes_closed_service_shapes() {
        assert_eq!(
            validate("INTEROP_CALL", &["std_sys", "arg", "1", "text", "i64"]),
            Ok(())
        );
        assert_eq!(
            validate(
                "INTEROP_CALL",
                &["intrinsic", "file.read", "3", "Result<array<u8>,text>"]
            ),
            Ok(())
        );
        for args in [
            &["std_sys", "arg", "-1", "text"][..],
            &["std_sys", "arg", "2", "text", "i64"],
            &["std_sys", "arg", "2", "text", "i64,"],
            &["std_sys", "arg", "1", "text", "void"],
            &["std_sys", "arg", "1", "text", " i64"],
            &["intrinsic", "file..read", "1", "text"],
            &["intrinsic", "file.read", "1", "Result<array<u8>,text"],
            &["intrinsic", "file.read", "1"],
            &["intrinsic", "file.read", "1", "text", "i64"],
        ] {
            assert!(validate("INTEROP_CALL", args).is_err());
        }
    }

    #[test]
    fn refuses_invalid_literals_counts_tags_and_dispatches() {
        for (opcode, args) in [
            ("PUSH_CONST", &["+-1"][..]),
            ("PUSH_CONST", &["0x8000000000000000"]),
            ("PUSH_CONST", &["1.0e-999"]),
            ("CALL", &["main", "65537"]),
            ("CALL", &["@intrinsic(\"time.now\")", "0"]),
            ("PUSH_FN_PTR", &["@interop(\"lib\")"]),
            ("NEW_ARRAY_LITERAL", &["1000001", "text"]),
            (
                "NEW_VARIANT",
                &["Option::None", "1", "Option<text>", "void"],
            ),
            ("NEW_VARIANT", &["Option::Some", "2", "Option<i64>", "i64"]),
            ("IS_VARIANT", &["Option::None", "Option<text>"]),
            ("RET", &["ordinary"]),
            ("TIME_NOW", &["wall"]),
            ("INLINE_ASM", &[]),
        ] {
            assert!(validate(opcode, args).is_err());
        }
    }
}
