//! Checked lowering of the supported binary wire records into the existing plan grammar.
//! Only the surrounding syntax is synthesized. Every source field is validated
//! or quoted before it can become part of a declaration or instruction.

use core::fmt::{self, Write};

use super::profile;
use crate::binary_framing::{cursor, framing, section, version};
use crate::choice_records::{
    i64_result_schema, i64_result_signature, sse_event_array, sse_feed_result_schema,
    sse_feed_result_signature,
};
use crate::{
    error, generated_fallthrough_marker, identifier, maximum_constants,
    maximum_declared_record_fields, maximum_instructions, maximum_intent_bytes, maximum_parameters,
    maximum_record_fields, maximum_record_layouts, record_identifier, source_debug, trim,
};

mod event_option;
mod sse_process_line;

pub(super) fn lower<'a>(
    edition: &[u8],
    scratch: &'a mut [u8],
    profile: profile,
) -> Result<&'a [u8], error> {
    let framed = framing::parse(edition, profile.edition_bytes())?;
    let format = profile.wire_version();
    if framed.version != format {
        return Err(error::version);
    }
    if framed.annotates_types {
        return Err(error::unsupported);
    }

    let debug = if format == version::v5 {
        let mut classes = framed.section(section::classes)?;
        empty_table(&mut classes)?;
        classes.finish()?;
        Some(framed.section(section::source_debug)?)
    } else {
        None
    };
    let mut symbols = framed.section(section::symbols)?;
    empty_table(&mut symbols)?;
    symbols.finish()?;

    let mut module = framed.section(section::module)?;
    let name = module.string()?;
    for part in name.split('.') {
        identifier(part)?;
    }
    empty_table(&mut module)?; // Test-entry metadata is outside this execution profile.
    module.finish()?;

    let capacity = scratch.len().min(profile.edition_syntax().decoded_limit());
    let mut text = writer {
        scratch: &mut scratch[..capacity],
        length: 0,
    };
    text.put(format_args!("# NIL Textual Module\nmodule {name}\n"))?;
    lower_constants(framed.section(section::constants)?, &mut text)?;
    lower_records(framed.section(section::types)?, &mut text, profile)?;
    lower_functions(
        framed.section(section::functions)?,
        debug,
        &mut text,
        profile,
    )?;
    Ok(&text.scratch[..text.length])
}

fn empty_table(rows: &mut cursor<'_>) -> Result<(), error> {
    if rows.u32()? != 0 {
        return Err(error::unsupported);
    }
    Ok(())
}

fn bounded_count(rows: &mut cursor<'_>, maximum: usize) -> Result<usize, error> {
    let count = usize::try_from(rows.u32()?).map_err(|_| error::limit)?;
    if count > maximum {
        return Err(error::limit);
    }
    Ok(count)
}

fn lower_constants(mut rows: cursor<'_>, text: &mut writer<'_>) -> Result<(), error> {
    let count = bounded_count(&mut rows, maximum_constants)?;
    text.put(format_args!("# String constants\n"))?;
    for _ in 0..count {
        let name = rows.string()?;
        identifier(name)?;
        text.put(format_args!("const {name} = "))?;
        text.quoted(rows.string()?, true)?;
        text.put(format_args!("\n"))?;
    }
    rows.finish()
}

fn lower_records(
    mut rows: cursor<'_>,
    text: &mut writer<'_>,
    profile: profile,
) -> Result<(), error> {
    let count = bounded_count(&mut rows, maximum_record_layouts)?;
    let mut total_fields = 0;
    let mut alias_records = [false; event_option::aliases.len()];
    let mut value_alias_records = [false; event_option::value_aliases.len()];
    let syntax = profile.edition_syntax();
    text.put(format_args!("# Struct definitions\n"))?;
    for _ in 0..count {
        let name = rows.string()?;
        record_identifier(name)?;
        if profile.event_option()
            && let Some(index) = event_option::alias_index(name)
        {
            alias_records[index] = true;
        }
        if profile.chat_json_decoder()
            && let Some(index) = event_option::value_alias_index(name)
        {
            value_alias_records[index] = true;
        }
        let field_count = bounded_count(&mut rows, maximum_record_fields)?;
        total_fields += field_count;
        if total_fields > maximum_declared_record_fields {
            return Err(error::limit);
        }
        text.put(format_args!("struct {name}\n"))?;
        for _ in 0..field_count {
            let field = rows.string()?;
            let kind = rows.string()?;
            identifier(field)?;
            if syntax.typed_record_field(kind).is_none()
                && !syntax.chat_event_array_field(name, field, kind)
            {
                record_identifier(kind)?;
            }
            text.put(format_args!("    {field}: {kind}\n"))?;
        }
        text.put(format_args!("end struct\n"))?;
    }
    if profile.event_option() {
        event_option::lower_schema(&mut rows, text, alias_records, value_alias_records, profile)?;
    } else {
        empty_table(&mut rows)?;
    }
    rows.finish()
}

fn signature_kind(kind: &str, profile: profile) -> Result<&str, error> {
    if profile.sse_process_line() && kind == sse_process_line::wire_result {
        return Ok(crate::choice_records::sse_result_signature);
    }
    if profile.event_option() && kind == event_option::schema {
        return Ok(event_option::signature);
    }
    if profile.chat_packet_results() && kind == event_option::chat_packet_result_schema {
        return Ok(event_option::chat_packet_result_signature);
    }
    if profile.chat_json_decoder()
        && let Some(signature) = event_option::decoder_signature(kind)
    {
        return Ok(signature);
    }
    if profile.sse_feed() {
        match kind {
            sse_feed_result_schema => return Ok(sse_feed_result_signature),
            sse_event_array => return Ok(kind),
            _ => {}
        }
    }
    if profile.array_ops() && matches!(kind, "array<i64>" | "array<text>") {
        return Ok(kind);
    }
    record_identifier(kind)?;
    Ok(kind)
}

fn lower_functions(
    mut rows: cursor<'_>,
    mut debug: Option<cursor<'_>>,
    text: &mut writer<'_>,
    profile: profile,
) -> Result<(), error> {
    let function_limit = profile.edition_syntax().function_limit();
    let count = bounded_count(&mut rows, function_limit)?;
    if let Some(debug) = debug.as_mut()
        && bounded_count(debug, function_limit)? != count
    {
        return Err(error::syntax);
    }
    let mut instruction_count = 0;
    let definitions_end = text.length;
    let mut has_sse_result = false;
    for _ in 0..count {
        let name = rows.string()?;
        record_identifier(name)?;
        let parameter_count = bounded_count(&mut rows, maximum_parameters)?;
        let mut parameters = [("", ""); maximum_parameters];
        for (name, kind) in &mut parameters[..parameter_count] {
            let (left, right) = rows.string()?.split_once(':').ok_or(error::syntax)?;
            let left = trim(left);
            identifier(left)?;
            let right = trim(right);
            let kind_name = if profile.owned_memory()
                && let Some(nominal) = crate::owned_memory_flow::reference_nominal(right)
            {
                record_identifier(nominal)?;
                right
            } else {
                signature_kind(right, profile)?
            };
            (*name, *kind) = (left, kind_name);
        }
        empty_table(&mut rows)?; // Only closed serialized functions can execute.
        let result = signature_kind(rows.string()?, profile)?;
        has_sse_result |= result == crate::choice_records::sse_result_signature
            || parameters[..parameter_count]
                .iter()
                .any(|(_, kind)| *kind == crate::choice_records::sse_result_signature);
        let flags = rows.u32()?;
        if flags != 0 && !(profile.context_interop() && flags == 1) {
            return Err(error::unsupported); // Inline and test metadata are outside this profile.
        }
        let declaration_line = line(&mut rows)?;
        let wrapper = lower_annotations(
            &mut rows,
            text,
            profile,
            name,
            &parameters[..parameter_count],
            result,
            flags,
        )?;
        text.put(format_args!(
            "# declaration_line {declaration_line}\nfunction {name}"
        ))?;
        if parameter_count != 0 {
            text.put(format_args!("("))?;
            for (index, (parameter, kind)) in parameters[..parameter_count].iter().enumerate() {
                if index != 0 {
                    text.put(format_args!(", "))?;
                }
                text.put(format_args!("{parameter}: {kind}"))?;
            }
            text.put(format_args!(")"))?;
        }
        text.put(format_args!(" -> {result}:\n"))?;
        let body_length = bounded_count(&mut rows, maximum_instructions)?;
        if wrapper.is_some_and(|wrapper| body_length != wrapper.body_length()) {
            return Err(error::unsupported);
        }
        if let Some(debug) = debug.as_mut()
            && bounded_count(debug, maximum_instructions)? != body_length
        {
            return Err(error::syntax);
        }
        instruction_count += body_length;
        if instruction_count > maximum_instructions {
            return Err(error::limit);
        }
        let body_start = rows.position();
        let mut history = [0; 4];
        for index in 0..body_length {
            if let Some(debug) = debug.as_mut() {
                lower_debug(debug, text, index)?;
            }
            let slot = index % history.len();
            let preceding = if profile.sse_process_line() && index >= history.len() {
                rows.consumed_since(history[slot])?
            } else {
                &[]
            };
            history[slot] = rows.position();
            lower_instruction_with_history(&mut rows, text, profile, preceding)?;
        }
        if let Some(wrapper) = wrapper {
            wrapper.verify(cursor::new(rows.consumed_since(body_start)?))?;
        }
        text.put(format_args!("end function\n"))?;
    }
    rows.finish()?;
    if let Some(debug) = debug {
        debug.finish()?;
    }
    if has_sse_result {
        sse_process_line::insert_schema(text, definitions_end)?;
    }
    Ok(())
}

fn lower_annotations(
    rows: &mut cursor<'_>,
    text: &mut writer<'_>,
    profile: profile,
    name: &str,
    parameters: &[(&str, &str)],
    result: &str,
    flags: u32,
) -> Result<Option<compiler_wrapper>, error> {
    let count = rows.u32()?;
    if flags != 0 {
        if count != 1 || rows.string()? != "@inline" {
            return Err(error::unsupported);
        }
        text.put(format_args!("@inline\n"))?;
        return Ok(None);
    }
    match count {
        0 => Ok(None),
        1 if name == "main" => {
            lower_context_annotation(rows.string()?, text)?;
            Ok(None)
        }
        2 if profile.context_interop() && name != "main" => {
            lower_context_annotation(rows.string()?, text)?;
            lower_context_annotation(rows.string()?, text)?;
            Ok(None)
        }
        1 if profile.parallel_time() => {
            let time_wrapper = crate::parallel_time_flow::time_wrapper::for_name(name);
            if !profile.context_interop()
                && time_wrapper.is_none_or(|wrapper| !wrapper.signature(parameters, result))
            {
                return Err(error::unsupported);
            }
            let annotation = rows.string()?;
            if profile.context_interop() && annotation == "@intrinsic(\"console.writeln\")" {
                if parameters != [("line", "text")] || result != "void" {
                    return Err(error::unsupported);
                }
                text.put(format_args!("{annotation}\n"))?;
                return Ok(None);
            }
            let wrapper = time_wrapper.ok_or(error::unsupported)?;
            if !wrapper.signature(parameters, result) || annotation != wrapper.annotation() {
                return Err(error::unsupported);
            }
            // The common textual validator verifies the complete declaration
            // and excludes it from the executable plan.
            text.put(format_args!("{}\n", wrapper.annotation()))?;
            Ok(None)
        }
        1 if profile.text_byte_ops() && name == "nil__std__text__byte_at" => {
            if parameters != [("s", "text"), ("index", "i64")]
                || result != "i64"
                || rows.string()? != "@intrinsic(\"text.byte_at\")"
            {
                return Err(error::unsupported);
            }
            Ok(Some(compiler_wrapper::text_byte_at))
        }
        1 if profile.edition_syntax().text_from_byte() && name == "nil__std__text__from_byte" => {
            if parameters != [("code", "i64")]
                || result != "text"
                || rows.string()? != "@intrinsic(\"text.from_byte\")"
            {
                return Err(error::unsupported);
            }
            Ok(Some(compiler_wrapper::text_from_byte))
        }
        1 if profile.nildata_request() && name == "nil__std__nildata___nildata_request" => {
            if parameters
                != [
                    ("operation", "text"),
                    ("source", "text"),
                    ("argument", "text"),
                    ("index", "i64"),
                ]
                || result != "array<text>"
                || rows.string()? != "@intrinsic(\"nildata.request\")"
            {
                return Err(error::unsupported);
            }
            Ok(Some(compiler_wrapper::nildata_request))
        }
        1 if profile.chat_json_decoder() && name == "nil__std__core___convert_try_to_i64" => {
            if parameters != [("value", "text")]
                || result != i64_result_signature
                || rows.string()? != "@intrinsic(\"convert.try_to_i64\")"
            {
                return Err(error::unsupported);
            }
            Ok(Some(compiler_wrapper::convert_try_to_i64))
        }
        1 if profile.edition_syntax().monotonic_clock()
            && name == "nil__std__datetime__monotonic_milliseconds" =>
        {
            if !parameters.is_empty()
                || result != "i64"
                || rows.string()? != "@interop(\"std_time\")"
            {
                return Err(error::unsupported);
            }
            Ok(Some(compiler_wrapper::monotonic_clock))
        }
        1 if profile.integer_text_ops() => {
            let (target, width) = match name {
                "nil__std__text___int_to_string" => ("_int_to_string", "i32"),
                "nil__std__text___int64_to_string" => ("_int64_to_string", "i64"),
                _ => return Err(error::unsupported),
            };
            if parameters != [("n", width)]
                || result != "text"
                || rows.string()? != "@interop(\"runtime\")"
            {
                return Err(error::unsupported);
            }
            // This marker describes a pinned compiler wrapper. The complete
            // body must match before the decoded plan can leave this decoder.
            Ok(Some(compiler_wrapper::integer_text { target, width }))
        }
        _ => Err(error::unsupported),
    }
}

fn lower_context_annotation(annotation: &str, text: &mut writer<'_>) -> Result<(), error> {
    let context = annotation
        .strip_prefix("@ai_context(\"")
        .and_then(|value| value.strip_suffix("\")"))
        .ok_or(error::unsupported)?;
    if context.is_empty()
        || context
            .chars()
            .any(|ch| ch.is_control() || matches!(ch, '"' | '\\'))
    {
        return Err(error::intent);
    }
    if context.len() > maximum_intent_bytes {
        return Err(error::limit);
    }
    text.put(format_args!("{annotation}\n"))
}

#[derive(Clone, Copy)]
enum compiler_wrapper {
    integer_text {
        target: &'static str,
        width: &'static str,
    },
    text_byte_at,
    text_from_byte,
    nildata_request,
    convert_try_to_i64,
    monotonic_clock,
}

impl compiler_wrapper {
    fn body_length(self) -> usize {
        match self {
            Self::integer_text { .. } | Self::text_from_byte => 7,
            Self::text_byte_at => 9,
            Self::nildata_request => 13,
            Self::convert_try_to_i64 => 4,
            Self::monotonic_clock => 2,
        }
    }

    fn verify(self, rows: cursor<'_>) -> Result<(), error> {
        match self {
            Self::integer_text { target, width } => verify_wrapper(
                rows,
                &[
                    ("STORE_LOCAL", &["n"]),
                    ("LOAD_LOCAL", &["n"]),
                    ("CAST", &[width]),
                    ("STORE_LOCAL", &["n"]),
                    ("LOAD_LOCAL", &["n"]),
                    ("INTEROP_CALL", &["runtime", target, "1", "text", width]),
                    ("RET", &[]),
                ],
            ),
            Self::text_byte_at => verify_wrapper(
                rows,
                &[
                    ("STORE_LOCAL", &["index"]),
                    ("STORE_LOCAL", &["s"]),
                    ("LOAD_LOCAL", &["index"]),
                    ("CAST", &["i64"]),
                    ("STORE_LOCAL", &["index"]),
                    ("LOAD_LOCAL", &["s"]),
                    ("LOAD_LOCAL", &["index"]),
                    ("INTEROP_CALL", &["intrinsic", "text.byte_at", "2", "i64"]),
                    ("RET", &[]),
                ],
            ),
            Self::text_from_byte => verify_wrapper(
                rows,
                &[
                    ("STORE_LOCAL", &["code"]),
                    ("LOAD_LOCAL", &["code"]),
                    ("CAST", &["i64"]),
                    ("STORE_LOCAL", &["code"]),
                    ("LOAD_LOCAL", &["code"]),
                    ("INTEROP_CALL", &["intrinsic", "text.from_byte", "1", "i64"]),
                    ("RET", &[]),
                ],
            ),
            Self::nildata_request => verify_wrapper(
                rows,
                &[
                    ("STORE_LOCAL", &["index"]),
                    ("STORE_LOCAL", &["argument"]),
                    ("STORE_LOCAL", &["source"]),
                    ("STORE_LOCAL", &["operation"]),
                    ("LOAD_LOCAL", &["index"]),
                    ("CAST", &["i64"]),
                    ("STORE_LOCAL", &["index"]),
                    ("LOAD_LOCAL", &["operation"]),
                    ("LOAD_LOCAL", &["source"]),
                    ("LOAD_LOCAL", &["argument"]),
                    ("LOAD_LOCAL", &["index"]),
                    (
                        "INTEROP_CALL",
                        &["intrinsic", "nildata.request", "4", "array<text>"],
                    ),
                    ("RET", &[]),
                ],
            ),
            Self::convert_try_to_i64 => verify_wrapper(
                rows,
                &[
                    ("STORE_LOCAL", &["value"]),
                    ("LOAD_LOCAL", &["value"]),
                    (
                        "INTEROP_CALL",
                        &["intrinsic", "convert.try_to_i64", "1", i64_result_schema],
                    ),
                    ("RET", &[]),
                ],
            ),
            Self::monotonic_clock => verify_wrapper(
                rows,
                &[
                    (
                        "INTEROP_CALL",
                        &["std_time", "monotonic_milliseconds", "0", "i64"],
                    ),
                    ("RET", &[]),
                ],
            ),
        }
    }
}

fn verify_wrapper(mut rows: cursor<'_>, body: &[(&str, &[&str])]) -> Result<(), error> {
    for &(opcode, args) in body {
        if rows.string()? != opcode || rows.u32()? as usize != args.len() {
            return Err(error::unsupported);
        }
        for arg in args {
            if rows.string()? != *arg {
                return Err(error::unsupported);
            }
        }
        line(&mut rows)?;
    }
    rows.finish()
}

fn lower_debug(rows: &mut cursor<'_>, text: &mut writer<'_>, index: usize) -> Result<(), error> {
    let path = rows.string()?;
    let count = bounded_count(rows, source_debug::maximum_bindings)?;
    if path.is_empty() {
        return if count == 0 {
            Ok(())
        } else {
            Err(error::syntax)
        };
    }
    if path.len() > source_debug::maximum_path_bytes {
        return Err(error::limit);
    }
    text.put(format_args!("    # source_debug {index} "))?;
    text.quoted(path, false)?;
    text.put(format_args!(" {count}"))?;
    for _ in 0..count {
        for _ in 0..3 {
            let field = rows.string()?;
            if field.is_empty() {
                return Err(error::syntax);
            }
            if field.len() > source_debug::maximum_binding_bytes {
                return Err(error::limit);
            }
            text.put(format_args!(" "))?;
            text.quoted(field, false)?;
        }
        let depth = bounded_count(rows, source_debug::maximum_scope_depth)?;
        text.put(format_args!(" {depth}"))?;
    }
    text.put(format_args!("\n"))
}

fn line(rows: &mut cursor<'_>) -> Result<u32, error> {
    let value = rows.u32()?;
    if value > i32::MAX as u32 {
        return Err(error::syntax);
    }
    Ok(value)
}

#[cfg(test)]
fn lower_instruction(
    rows: &mut cursor<'_>,
    text: &mut writer<'_>,
    profile: profile,
) -> Result<(), error> {
    lower_instruction_with_history(rows, text, profile, &[])
}

fn lower_instruction_with_history(
    rows: &mut cursor<'_>,
    text: &mut writer<'_>,
    profile: profile,
    preceding: &[u8],
) -> Result<(), error> {
    let opcode = rows.string()?;
    let count = rows.u32()?;
    let source_line = if profile.sse_process_line()
        && matches!(
            (opcode, count),
            ("NEW_VARIANT", 2) | ("IS_VARIANT" | "UNWRAP_VARIANT", 1)
        ) {
        sse_process_line::lower_instruction(rows, text, opcode, preceding)?
    } else {
        lower_instruction_operands(rows, text, profile, opcode, count)?;
        line(rows)?
    };
    if source_line != 0 {
        text.put(format_args!(" ; line {source_line}"))?;
    }
    text.put(format_args!("\n"))
}

fn lower_instruction_operands(
    rows: &mut cursor<'_>,
    text: &mut writer<'_>,
    profile: profile,
    opcode: &str,
    count: u32,
) -> Result<(), error> {
    match opcode {
        "INTEROP_CALL" if profile.integer_text_ops() => {
            lower_interop_call(rows, text, count, profile)?;
        }
        "INTEROP_CALL" if profile.parallel_time() => {
            if count != 4 {
                return Err(error::unsupported);
            }
            let args = [
                rows.string()?,
                rows.string()?,
                rows.string()?,
                rows.string()?,
            ];
            let row = match args {
                ["intrinsic", "time.now", "0", "i64"] => "intrinsic time.now 0 i64",
                ["intrinsic", "time.sleep", "1", "void"] => "intrinsic time.sleep 1 void",
                ["intrinsic", "console.writeln", "1", "void"] if profile.context_interop() => {
                    "intrinsic console.writeln 1 void"
                }
                ["nilaix", "register_ai_context_internal", "5", "void"]
                    if profile.context_interop() =>
                {
                    "nilaix register_ai_context_internal 5 void"
                }
                _ => return Err(error::unsupported),
            };
            text.put(format_args!("    INTEROP_CALL {row}"))?;
        }
        "STRLEN" if profile.text_byte_ops() => {
            if count != 0 {
                return Err(error::syntax);
            }
            text.put(format_args!("    STRLEN"))?;
        }
        "NEW_VARIANT" | "IS_VARIANT" | "UNWRAP_VARIANT" if profile.event_option() => {
            event_option::lower_instruction(rows, text, opcode, count, profile)?;
        }
        "RET" if count == 1 && (profile.sse_batch_helpers() || profile.typed_faults()) => {
            if rows.string()? != generated_fallthrough_marker {
                return Err(error::syntax);
            }
            text.put(format_args!("    RET {generated_fallthrough_marker}"))?;
        }
        _ => lower_standard_instruction(rows, text, opcode, count, profile)?,
    }
    Ok(())
}

fn lower_standard_instruction(
    rows: &mut cursor<'_>,
    text: &mut writer<'_>,
    opcode: &str,
    count: u32,
    profile: profile,
) -> Result<(), error> {
    let exact_count = match opcode {
        "CMP_EQ" | "CMP_NE" | "CMP_LT" | "CMP_LE" | "CMP_GT" | "CMP_GE" | "NOT" | "STR_CONCAT"
        | "CONSOLE_WRITE" | "CONSOLE_WRITELN" | "POP" | "NOP" | "RET" => 0,
        "ADD" if count == 0 => 0,
        "PUSH_CONST" | "PUSH_CONST_STR" | "LOAD_LOCAL" | "STORE_LOCAL" | "CAST" | "NEG" | "ADD"
        | "SUB" | "MUL" | "DIV" | "MOD" | "BIT_AND" | "BIT_OR" | "BIT_XOR" | "SHL" | "SHR"
        | "NEW_STRUCT" | "GET_FIELD" | "SET_FIELD" | "LABEL" | "JMP" | "JMP_IF" | "JMP_IF_NOT" => 1,
        "CALL" => 2,
        "FAULT_ENTER" | "FAULT_MATCH" | "FAULT_BIND" if profile.typed_faults() => 2,
        "FAULT_LEAVE" | "FAULT_RAISE" | "FAULT_SAVE" | "FAULT_DROP" | "FAULT_RESUME"
        | "FAULT_RETHROW"
            if profile.typed_faults() =>
        {
            1
        }
        "NEW_ARRAY_LITERAL" if profile.array_ops() || profile.parallel_time() => 2,
        "LEN" | "GET_INDEX" if profile.array_ops() || profile.parallel_time() => 0,
        "PARALLEL_MAP" if profile.parallel_time() => 3,
        "TIME_NOW" | "TIME_SLEEP" if profile.parallel_time() => 0,
        "INLINE_ASM" if profile.context_interop() => 4,
        "OWN_ENTER" | "OWN_LEAVE" | "PTR_ADD" | "READ_PTR" | "WRITE_PTR" | "GET_INDEX"
        | "SET_INDEX" | "FREE"
            if profile.owned_memory() =>
        {
            0
        }
        "OWN_ALLOC" | "ALLOC" | "OWN_BIND" | "OWN_MOVE" | "REF_LOCAL" if profile.owned_memory() => {
            1
        }
        _ => return Err(error::unsupported),
    };
    if count != exact_count {
        return Err(error::syntax);
    }
    text.put(format_args!("    {opcode}"))?;
    for index in 0..count {
        let value = rows.string()?;
        if (opcode == "OWN_ALLOC"
            && value != "i64"
            && !(profile.fault_ownership() && value == "u8"))
            || matches!((opcode, value), ("ALLOC", value) if value != "u8")
            || (profile.parallel_time()
                && opcode == "NEW_ARRAY_LITERAL"
                && index == 1
                && value != "i64")
        {
            return Err(error::unsupported);
        }
        // Binary arguments are already delimited. Never let one argument
        // produce two words, syntax punctuation or a generated line suffix.
        if value.is_empty()
            || !value.bytes().all(|byte| {
                byte.is_ascii_alphanumeric()
                    || matches!(byte, b'_' | b':' | b'.' | b'+' | b'-' | b'$')
            })
        {
            return Err(error::syntax);
        }
        text.put(format_args!(" {value}"))?;
    }
    Ok(())
}

fn lower_interop_call(
    rows: &mut cursor<'_>,
    text: &mut writer<'_>,
    count: u32,
    profile: profile,
) -> Result<(), error> {
    if !matches!(count, 4 | 5) {
        return Err(error::syntax);
    }
    let mut args = [""; 5];
    let args = &mut args[..count as usize];
    for arg in args.iter_mut() {
        *arg = rows.string()?;
    }
    match &*args {
        ["runtime", "_int_to_string", "1", "text"]
        | ["runtime", "_int_to_string", "1", "text", "i32"]
        | ["runtime", "_int64_to_string", "1", "text"]
        | ["runtime", "_int64_to_string", "1", "text", "i64"] => {
            // Both VM helpers format the supplied signed i64. Only an
            // explicit CAST i32 in the wire stream narrows the integer.
            text.put(format_args!("    CAST text"))
        }
        ["intrinsic", "text.byte_at", "2", "i64"] if profile.text_byte_ops() => text.put(
            format_args!("    INTEROP_CALL intrinsic text.byte_at 2 i64"),
        ),
        ["intrinsic", "text.from_byte", "1", "i64"]
            if profile.edition_syntax().text_from_byte() =>
        {
            text.put(format_args!(
                "    INTEROP_CALL intrinsic text.from_byte 1 i64"
            ))
        }
        ["intrinsic", "nildata.request", "4", "array<text>"] if profile.nildata_request() => text
            .put(format_args!(
                "    INTEROP_CALL intrinsic nildata.request 4 array<text>"
            )),
        ["intrinsic", "convert.try_to_i64", "1", i64_result_schema]
            if profile.chat_json_decoder() =>
        {
            text.put(format_args!(
                "    INTEROP_CALL intrinsic convert.try_to_i64 1 {i64_result_schema}"
            ))
        }
        ["std_time", "monotonic_milliseconds", "0", "i64"]
            if profile.edition_syntax().monotonic_clock() =>
        {
            text.put(format_args!(
                "    INTEROP_CALL std_time monotonic_milliseconds 0 i64"
            ))
        }
        _ => Err(error::unsupported),
    }
}

struct writer<'a> {
    scratch: &'a mut [u8],
    length: usize,
}

impl writer<'_> {
    fn put(&mut self, args: fmt::Arguments<'_>) -> Result<(), error> {
        self.write_fmt(args).map_err(|_| error::output)
    }

    fn quoted(&mut self, value: &str, constant: bool) -> Result<(), error> {
        self.put(format_args!("\""))?;
        for ch in value.chars() {
            let escape = match ch {
                '"' => "\\\"",
                '\\' => "\\\\",
                '\n' if constant => "\\n",
                '\r' if constant => "\\r",
                '\t' if constant => "\\t",
                '\u{b}' if constant => "\\v",
                '\u{c}' if constant => "\\f",
                // Textual NIL preserves the literal `\b` spelling. There is
                // no lossless spelling for a raw binary backspace.
                _ if ch.is_control() => return Err(error::syntax),
                _ => {
                    self.put(format_args!("{ch}"))?;
                    continue;
                }
            };
            self.put(format_args!("{escape}"))?;
        }
        self.put(format_args!("\""))
    }
}

impl Write for writer<'_> {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        let end = self.length.checked_add(value.len()).ok_or(fmt::Error)?;
        self.scratch
            .get_mut(self.length..end)
            .ok_or(fmt::Error)?
            .copy_from_slice(value.as_bytes());
        self.length = end;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use std::vec::Vec;

    fn put_string(data: &mut Vec<u8>, value: &str) {
        data.extend((value.len() as u32).to_le_bytes());
        data.extend(value.as_bytes());
    }

    fn instruction(opcode: &str, args: &[&str], line: u32) -> Vec<u8> {
        let mut data = Vec::new();
        put_string(&mut data, opcode);
        data.extend((args.len() as u32).to_le_bytes());
        for arg in args {
            put_string(&mut data, arg);
        }
        data.extend(line.to_le_bytes());
        data
    }

    #[test]
    fn event_option_lowering_validates_alias_rows_before_coalescing() {
        let event = "nilweb::http::sse::sse_event";
        let canonical = event_option::schema;
        let [standalone, application] = event_option::aliases;
        let decode = |records: &[&str], enums: &[(&str, &str)]| {
            let mut data = Vec::from((records.len() as u32).to_le_bytes());
            for record in records {
                put_string(&mut data, record);
                data.extend(0u32.to_le_bytes());
            }
            data.extend((enums.len() as u32).to_le_bytes());
            for (name, payload) in enums {
                put_string(&mut data, name);
                data.extend(2u32.to_le_bytes());
                for field in ["Some", payload, "None", ""] {
                    put_string(&mut data, field);
                }
            }
            let mut scratch = [0; 512];
            let mut text = writer {
                scratch: &mut scratch,
                length: 0,
            };
            lower_records(cursor::new(&data), &mut text, profile::v3_event_option)?;
            Ok(std::string::String::from_utf8(text.scratch[..text.length].to_vec()).unwrap())
        };
        for enums in [
            &[(canonical, event)][..],
            &[(canonical, event), (standalone, event), (standalone, event)],
            &[
                (canonical, event),
                (application, event),
                (application, event),
            ],
        ] {
            let output = decode(&[], enums).unwrap();
            assert_eq!(
                output,
                std::format!(
                    "# Struct definitions\n# Enum definitions\nenum {canonical}\n    Some: {event}\n    None\nend enum\n"
                )
            );
        }
        for (records, enums, failure) in [
            (
                &[standalone][..],
                &[(canonical, event), (standalone, event)][..],
                error::syntax,
            ),
            (
                &[],
                &[(canonical, event), (canonical, event)],
                error::syntax,
            ),
            (&[], &[(standalone, event)], error::syntax),
            (
                &[],
                &[(canonical, event), (standalone, "i64")],
                error::syntax,
            ),
            (
                &[],
                &[
                    (canonical, event),
                    (standalone, event),
                    (application, event),
                ],
                error::syntax,
            ),
            (
                &[],
                &[(canonical, event), ("other::Option_alias", event)],
                error::unsupported,
            ),
        ] {
            assert_eq!(decode(records, enums), Err(failure));
        }
    }

    #[test]
    fn event_option_variant_lowering_preserves_exact_operand_boundaries() {
        let schema = event_option::schema;
        let event = "nilweb::http::sse::sse_event";
        let mut scratch = [0; 256];
        let mut text = writer {
            scratch: &mut scratch,
            length: 0,
        };
        for (opcode, args, failure) in [
            (
                "NEW_VARIANT",
                &["Option::Some", "1", schema, event][..],
                Ok(()),
            ),
            ("IS_VARIANT", &["Option::None", schema, "void"], Ok(())),
            ("UNWRAP_VARIANT", &["1", schema, event], Ok(())),
            ("UNWRAP_VARIANT", &["0", schema, "void"], Err(error::syntax)),
            (
                "NEW_VARIANT",
                &["Option::Some", "01", schema, event],
                Err(error::syntax),
            ),
            (
                "NEW_VARIANT",
                &["Option::None", "1", schema, event],
                Err(error::syntax),
            ),
            (
                "IS_VARIANT",
                &["Option::Some", schema, "void"],
                Err(error::syntax),
            ),
            ("IS_VARIANT", &["Option::Some"], Err(error::syntax)),
            (
                "IS_VARIANT",
                &["Result::Ok", schema, event],
                Err(error::unsupported),
            ),
            (
                "IS_VARIANT",
                &["Option::Some", event_option::signature, event],
                Err(error::unsupported),
            ),
        ] {
            let data = instruction(opcode, args, 7);
            let mut rows = cursor::new(&data);
            assert_eq!(
                lower_instruction(&mut rows, &mut text, profile::v3_event_option),
                failure
            );
            if failure.is_ok() {
                rows.finish().unwrap();
                assert_eq!(
                    &text.scratch[..text.length],
                    std::format!("    {opcode} {} ; line 7\n", args.join(" ")).as_bytes()
                );
            }
            text.length = 0;
            assert_eq!(
                lower_instruction(
                    &mut cursor::new(&data),
                    &mut text,
                    profile::v3_byte_substring
                ),
                Err(error::unsupported)
            );
        }
    }

    #[test]
    fn sse_feed_lowers_only_the_exact_explicit_batch_schema() {
        let decode = |variants: &[[&str; 4]], profile| {
            let mut data = Vec::from(0u32.to_le_bytes());
            data.extend((variants.len() as u32).to_le_bytes());
            for row in variants {
                put_string(&mut data, sse_feed_result_schema);
                data.extend(2u32.to_le_bytes());
                for value in row {
                    put_string(&mut data, value);
                }
            }
            let mut scratch = [0; 512];
            let mut text = writer {
                scratch: &mut scratch,
                length: 0,
            };
            lower_records(cursor::new(&data), &mut text, profile)?;
            Ok(std::string::String::from_utf8(text.scratch[..text.length].to_vec()).unwrap())
        };
        let valid = ["Ok", sse_event_array, "Error", "text"];
        let output = decode(&[valid], profile::v3_sse_feed).unwrap();
        assert_eq!(
            output,
            std::format!(
                "# Struct definitions\n# Enum definitions\nenum {sse_feed_result_schema}\n    Ok: {sse_event_array}\n    Error: text\nend enum\n"
            )
        );
        assert_eq!(
            decode(&[valid], profile::v3_sse_process_line),
            Err(error::unsupported)
        );
        assert_eq!(
            decode(&[valid, valid], profile::v3_sse_feed),
            Err(error::syntax)
        );
        assert_eq!(
            decode(
                &[["Ok", "array<i64>", "Error", "text"]],
                profile::v3_sse_feed,
            ),
            Err(error::syntax)
        );
    }

    #[test]
    fn chat_packet_result_preserves_the_existing_choice_table_at_capacity() {
        let alias = event_option::aliases[0];
        let options = ["Some", event_option::event, "None", ""];
        let choices = [
            (
                event_option::chat_packet_result_schema,
                [
                    "Ok",
                    "antimatter::chat_protocol::Chat_packet",
                    "Error",
                    "text",
                ],
            ),
            (alias, options),
            (event_option::schema, options),
            (alias, options),
            (
                sse_feed_result_schema,
                ["Ok", sse_event_array, "Error", "text"],
            ),
        ];
        let mut data = Vec::from(0u32.to_le_bytes());
        data.extend((choices.len() as u32).to_le_bytes());
        for (layout, variants) in choices {
            put_string(&mut data, layout);
            data.extend(2u32.to_le_bytes());
            for operand in variants {
                put_string(&mut data, operand);
            }
        }
        let mut scratch = [0; 512];
        let mut text = writer {
            scratch: &mut scratch,
            length: 0,
        };
        lower_records(
            cursor::new(&data),
            &mut text,
            profile::v3_chat_packet_results,
        )
        .unwrap();
        let layouts: Vec<_> = core::str::from_utf8(&text.scratch[..text.length])
            .unwrap()
            .lines()
            .filter_map(|line| line.strip_prefix("enum "))
            .collect();
        assert_eq!(
            layouts,
            [
                event_option::schema,
                sse_feed_result_schema,
                event_option::chat_packet_result_schema,
            ]
        );
    }

    #[test]
    fn sse_feed_matches_typed_batch_operands_before_writing() {
        let mut scratch = [0; 256];
        let mut text = writer {
            scratch: &mut scratch,
            length: 0,
        };
        for (opcode, args, expected) in [
            (
                "NEW_VARIANT",
                &["Result::Ok", "1", sse_feed_result_schema, sse_event_array][..],
                Ok(()),
            ),
            (
                "IS_VARIANT",
                &["Result::Error", sse_feed_result_schema, "text"],
                Ok(()),
            ),
            (
                "UNWRAP_VARIANT",
                &["1", sse_feed_result_schema, sse_event_array],
                Ok(()),
            ),
            (
                "UNWRAP_VARIANT",
                &["1", sse_feed_result_schema, "text"],
                Ok(()),
            ),
            (
                "NEW_VARIANT",
                &["Result::Ok", "1", sse_feed_result_schema, "text"],
                Err(error::syntax),
            ),
            (
                "IS_VARIANT",
                &["Option::Some", sse_feed_result_schema, sse_event_array],
                Err(error::unsupported),
            ),
            (
                "UNWRAP_VARIANT",
                &["1", sse_feed_result_schema, "array<i64>"],
                Err(error::syntax),
            ),
        ] {
            let data = instruction(opcode, args, 12);
            let mut rows = cursor::new(&data);
            assert_eq!(
                lower_instruction(&mut rows, &mut text, profile::v3_sse_feed),
                expected
            );
            if expected.is_ok() {
                rows.finish().unwrap();
                assert_eq!(
                    &text.scratch[..text.length],
                    std::format!("    {opcode} {} ; line 12\n", args.join(" ")).as_bytes()
                );
            } else {
                assert_eq!(text.length, 0);
            }
            text.length = 0;
        }
    }

    #[test]
    fn erased_unwrap_requires_the_compiler_same_local_guard() {
        let data = instruction("UNWRAP_VARIANT", &["1"], 19);
        let mut scratch = [0; 256];
        let mut text = writer {
            scratch: &mut scratch,
            length: 0,
        };
        for (tag, branch, reload, reload_line, expected_payload) in [
            (
                "Result::Ok",
                "JMP_IF_NOT",
                "$ny.temp.match_target.0",
                19,
                Some(crate::choice_records::sse_option_signature),
            ),
            (
                "Result::Error",
                "JMP_IF_NOT",
                "$ny.temp.match_target.0",
                19,
                Some("text"),
            ),
            (
                "Option::None",
                "JMP_IF_NOT",
                "$ny.temp.match_target.0",
                19,
                None,
            ),
            (
                "Result::Ok",
                "JMP_IF_NOT",
                "$ny.temp.match_target.1",
                19,
                None,
            ),
            (
                "Result::Ok",
                "JMP_IF_NOT",
                "$ny.temp.match_target.0",
                20,
                None,
            ),
            ("Result::Ok", "JMP_IF", "$ny.temp.match_target.0", 19, None),
        ] {
            let mut preceding = instruction("LOAD_LOCAL", &["$ny.temp.match_target.0"], 19);
            preceding.extend(instruction("IS_VARIANT", &[tag], 19));
            preceding.extend(instruction(branch, &["failed"], 19));
            preceding.extend(instruction("LOAD_LOCAL", &[reload], reload_line));
            text.length = 0;
            let result = lower_instruction_with_history(
                &mut cursor::new(&data),
                &mut text,
                profile::v3_sse_process_line,
                &preceding,
            );
            if let Some(payload) = expected_payload {
                result.unwrap();
                let schema = crate::choice_records::sse_result_schema;
                assert_eq!(
                    &text.scratch[..text.length],
                    std::format!("    UNWRAP_VARIANT 1 {schema} {payload} ; line 19\n").as_bytes(),
                );
            } else {
                assert_eq!(result, Err(error::unsupported));
                assert_eq!(text.length, 0);
            }
        }
        assert_eq!(
            lower_instruction(
                &mut cursor::new(&data),
                &mut text,
                profile::v3_sse_process_line,
            ),
            Err(error::unsupported)
        );
    }

    #[test]
    fn lowering_requires_exact_binary_opcode_and_argument_boundaries() {
        for (opcode, args, error) in [
            ("CALL", &["println 1", ""][..], error::syntax),
            ("CALL", &["println", "1; line 8"], error::syntax),
            ("CALL", &["println"], error::syntax),
            ("PUSH_CONST", &["1\n    CONSOLE_WRITE"], error::syntax),
            ("PUSH_CONST 1", &[], error::unsupported),
            ("READ_PTR", &[], error::unsupported),
            ("TIME_NOW", &[], error::unsupported),
            (
                "INTEROP_CALL",
                &["intrinsic", "console.write", "1", "void"],
                error::unsupported,
            ),
        ] {
            let data = instruction(opcode, args, 0);
            let mut scratch = [0; 64];
            let mut out = writer {
                scratch: &mut scratch,
                length: 0,
            };
            assert_eq!(
                lower_instruction(&mut cursor::new(&data), &mut out, profile::v3),
                Err(error)
            );
        }
    }

    #[test]
    fn typed_fault_rows_require_the_selected_profile_and_exact_operands() {
        let mut scratch = [0; 256];
        let mut text = writer {
            scratch: &mut scratch,
            length: 0,
        };
        let enter = instruction("FAULT_ENTER", &["record_attempt", "record_handler"], 19);
        assert_eq!(
            lower_instruction(&mut cursor::new(&enter), &mut text, profile::v5),
            Err(error::unsupported)
        );
        assert_eq!(text.length, 0);
        lower_instruction(
            &mut cursor::new(&enter),
            &mut text,
            profile::v5_typed_faults,
        )
        .unwrap();
        assert_eq!(
            &text.scratch[..text.length],
            b"    FAULT_ENTER record_attempt record_handler ; line 19\n"
        );
        let extra = instruction(
            "FAULT_ENTER",
            &["record_attempt", "record_handler", "extra"],
            19,
        );
        assert_eq!(
            lower_instruction(
                &mut cursor::new(&extra),
                &mut text,
                profile::v5_typed_faults
            ),
            Err(error::syntax)
        );
        let injection = instruction("FAULT_RAISE", &["Failure ; line 5"], 19);
        assert_eq!(
            lower_instruction(
                &mut cursor::new(&injection),
                &mut text,
                profile::v5_typed_faults
            ),
            Err(error::syntax)
        );
    }

    #[test]
    fn only_the_four_runtime_integer_text_records_lower_to_the_pure_cast() {
        for args in [
            &["runtime", "_int_to_string", "1", "text"][..],
            &["runtime", "_int_to_string", "1", "text", "i32"],
            &["runtime", "_int64_to_string", "1", "text"],
            &["runtime", "_int64_to_string", "1", "text", "i64"],
        ] {
            let data = instruction("INTEROP_CALL", args, 19);
            let mut scratch = [0; 64];
            let mut out = writer {
                scratch: &mut scratch,
                length: 0,
            };
            let mut rows = cursor::new(&data);
            lower_instruction(&mut rows, &mut out, profile::v3_integer_text).unwrap();
            rows.finish().unwrap();
            assert_eq!(&out.scratch[..out.length], b"    CAST text ; line 19\n");
        }
        for (args, expected) in [
            (&["runtime", "_int_to_string", "1"][..], error::syntax),
            (
                &["runtime", "_int_to_string", "1", "text", "i32", "extra"],
                error::syntax,
            ),
            (&["host", "_int_to_string", "1", "text"], error::unsupported),
            (
                &["runtime", "_char_from_code", "1", "text"],
                error::unsupported,
            ),
            (
                &["runtime", "_int_to_string", "01", "text"],
                error::unsupported,
            ),
            (
                &["runtime", "_int_to_string", "1", "void"],
                error::unsupported,
            ),
            (
                &["runtime", "_int_to_string", "1", "text", "i64"],
                error::unsupported,
            ),
            (
                &["runtime", "_int64_to_string", "1", "text", "i32"],
                error::unsupported,
            ),
        ] {
            let data = instruction("INTEROP_CALL", args, 0);
            let mut scratch = [0; 64];
            let mut out = writer {
                scratch: &mut scratch,
                length: 0,
            };
            assert_eq!(
                lower_instruction(&mut cursor::new(&data), &mut out, profile::v3_integer_text),
                Err(expected)
            );
        }
    }

    fn wrapper_function(
        name: &str,
        parameters: &[&str],
        result: &str,
        marker: &str,
        body: &[(&str, &[&str])],
    ) -> Vec<u8> {
        let mut bytes = Vec::from(1u32.to_le_bytes());
        put_string(&mut bytes, name);
        bytes.extend((parameters.len() as u32).to_le_bytes());
        for parameter in parameters {
            put_string(&mut bytes, parameter);
        }
        bytes.extend([0; 4]); // No generic parameters.
        put_string(&mut bytes, result);
        bytes.extend([0; 8]); // No flags or declaration line.
        bytes.extend(1u32.to_le_bytes());
        put_string(&mut bytes, marker);
        bytes.extend((body.len() as u32).to_le_bytes());
        for &(opcode, args) in body {
            bytes.extend(instruction(opcode, args, 19));
        }
        bytes
    }

    #[test]
    fn passive_runtime_marker_requires_the_exact_wrapper_name_signature_and_body() {
        let name = "nil__std__text___int_to_string";
        let parameter = "n: i32";
        let marker = "@interop(\"runtime\")";
        let call = ["runtime", "_int_to_string", "1", "text", "i32"];
        let wrapper = |name, parameter, result, marker, call| {
            wrapper_function(
                name,
                &[parameter],
                result,
                marker,
                &[
                    ("STORE_LOCAL", &["n"]),
                    ("LOAD_LOCAL", &["n"]),
                    ("CAST", &["i32"]),
                    ("STORE_LOCAL", &["n"]),
                    ("LOAD_LOCAL", &["n"]),
                    ("INTEROP_CALL", call),
                    ("RET", &[]),
                ],
            )
        };
        let valid = wrapper(name, parameter, "text", marker, &call);
        let mut scratch = [0; 512];
        let mut text = writer {
            scratch: &mut scratch,
            length: 0,
        };
        lower_functions(
            cursor::new(&valid),
            None,
            &mut text,
            profile::v3_integer_text,
        )
        .unwrap();
        let decoded = core::str::from_utf8(&text.scratch[..text.length]).unwrap();
        assert!(decoded.contains("    CAST i32 ; line 19\n"));
        assert!(decoded.contains("    CAST text ; line 19\n"));
        assert!(!decoded.contains(marker));

        for bytes in [
            wrapper("other", parameter, "text", marker, &call),
            wrapper(name, "n: i64", "text", marker, &call),
            wrapper(name, parameter, "i64", marker, &call),
            wrapper(name, parameter, "text", "@interop(\"host\")", &call),
            wrapper(name, parameter, "text", marker, &call[..4]),
            wrapper(
                name,
                parameter,
                "text",
                marker,
                &["runtime", "_int64_to_string", "1", "text", "i64"],
            ),
        ] {
            text.length = 0;
            assert_eq!(
                lower_functions(
                    cursor::new(&bytes),
                    None,
                    &mut text,
                    profile::v3_integer_text
                ),
                Err(error::unsupported)
            );
        }
    }

    #[test]
    fn text_byte_ops_require_exact_wire_records_and_the_selected_profile() {
        let mut scratch = [0; 96];
        let mut text = writer {
            scratch: &mut scratch,
            length: 0,
        };
        for (opcode, args, expected) in [
            ("STRLEN", &[][..], "    STRLEN ; line 7\n"),
            (
                "INTEROP_CALL",
                &["intrinsic", "text.byte_at", "2", "i64"],
                "    INTEROP_CALL intrinsic text.byte_at 2 i64 ; line 7\n",
            ),
        ] {
            let data = instruction(opcode, args, 7);
            for profile in [profile::v5, profile::v3, profile::v3_integer_text] {
                assert_eq!(
                    lower_instruction(&mut cursor::new(&data), &mut text, profile),
                    Err(error::unsupported)
                );
            }
            let mut rows = cursor::new(&data);
            lower_instruction(&mut rows, &mut text, profile::v3_text_bytes).unwrap();
            rows.finish().unwrap();
            assert_eq!(&text.scratch[..text.length], expected.as_bytes());
            text.length = 0;
        }
        for (opcode, args, failure) in [
            ("STRLEN", &["extra"][..], error::syntax),
            (
                "INTEROP_CALL",
                &["intrinsic", "text.byte_at", "1", "i64"],
                error::unsupported,
            ),
            (
                "INTEROP_CALL",
                &["intrinsic", "text.byte_at", "2", "text"],
                error::unsupported,
            ),
            (
                "INTEROP_CALL",
                &["intrinsic", "text.byte_at", "2", "i64", "i64"],
                error::unsupported,
            ),
            (
                "INTEROP_CALL",
                &["intrinsic", "text.from_byte", "1", "text"],
                error::unsupported,
            ),
        ] {
            let data = instruction(opcode, args, 0);
            assert_eq!(
                lower_instruction(&mut cursor::new(&data), &mut text, profile::v3_text_bytes),
                Err(failure)
            );
        }
    }

    #[test]
    fn passive_byte_at_marker_requires_the_exact_compiler_wrapper() {
        let name = "nil__std__text__byte_at";
        let marker = "@intrinsic(\"text.byte_at\")";
        let parameters = ["s: text", "index: i64"];
        let mut body: [(&str, &[&str]); 9] = [
            ("STORE_LOCAL", &["index"]),
            ("STORE_LOCAL", &["s"]),
            ("LOAD_LOCAL", &["index"]),
            ("CAST", &["i64"]),
            ("STORE_LOCAL", &["index"]),
            ("LOAD_LOCAL", &["s"]),
            ("LOAD_LOCAL", &["index"]),
            ("INTEROP_CALL", &["intrinsic", "text.byte_at", "2", "i64"]),
            ("RET", &[]),
        ];
        let mut scratch = [0; 512];
        let mut text = writer {
            scratch: &mut scratch,
            length: 0,
        };
        let good = wrapper_function(name, &parameters, "i64", marker, &body);
        lower_functions(cursor::new(&good), None, &mut text, profile::v3_text_bytes).unwrap();
        let decoded = core::str::from_utf8(&text.scratch[..text.length]).unwrap();
        assert!(decoded.contains("    INTEROP_CALL intrinsic text.byte_at 2 i64 ; line 19\n"));
        assert!(!decoded.contains(marker));

        let bad_signature =
            wrapper_function(name, &["s: text", "index: i32"], "i64", marker, &body);
        let bad_marker = wrapper_function(name, &parameters, "i64", "@interop(\"runtime\")", &body);
        body[3] = ("CAST", &["i32"]);
        let bad_cast = wrapper_function(name, &parameters, "i64", marker, &body);
        for data in [&bad_signature, &bad_marker, &bad_cast] {
            text.length = 0;
            assert_eq!(
                lower_functions(cursor::new(data), None, &mut text, profile::v3_text_bytes),
                Err(error::unsupported)
            );
        }
    }

    #[test]
    fn nildata_request_wrapper_preserves_the_order_of_same_kind_arguments() {
        let name = "nil__std__nildata___nildata_request";
        let marker = "@intrinsic(\"nildata.request\")";
        let parameters = [
            "operation: text",
            "source: text",
            "argument: text",
            "index: i64",
        ];
        let mut body: [(&str, &[&str]); 13] = [
            ("STORE_LOCAL", &["index"]),
            ("STORE_LOCAL", &["argument"]),
            ("STORE_LOCAL", &["source"]),
            ("STORE_LOCAL", &["operation"]),
            ("LOAD_LOCAL", &["index"]),
            ("CAST", &["i64"]),
            ("STORE_LOCAL", &["index"]),
            ("LOAD_LOCAL", &["operation"]),
            ("LOAD_LOCAL", &["source"]),
            ("LOAD_LOCAL", &["argument"]),
            ("LOAD_LOCAL", &["index"]),
            (
                "INTEROP_CALL",
                &["intrinsic", "nildata.request", "4", "array<text>"],
            ),
            ("RET", &[]),
        ];
        let canonical = wrapper_function(name, &parameters, "array<text>", marker, &body);
        let mut scratch = [0; 1024];
        let mut text = writer {
            scratch: &mut scratch,
            length: 0,
        };
        lower_functions(
            cursor::new(&canonical),
            None,
            &mut text,
            profile::v3_nildata_request,
        )
        .unwrap();

        // Both operands are text, so only wrapper verification detects the swap.
        body.swap(7, 8);
        let swapped = wrapper_function(name, &parameters, "array<text>", marker, &body);
        text.length = 0;
        assert_eq!(
            lower_functions(
                cursor::new(&swapped),
                None,
                &mut text,
                profile::v3_nildata_request,
            ),
            Err(error::unsupported)
        );
    }

    #[test]
    fn from_byte_marker_requires_the_exact_compiler_wrapper() {
        let name = "nil__std__text__from_byte";
        let marker = "@intrinsic(\"text.from_byte\")";
        let mut body: [(&str, &[&str]); 7] = [
            ("STORE_LOCAL", &["code"]),
            ("LOAD_LOCAL", &["code"]),
            ("CAST", &["i64"]),
            ("STORE_LOCAL", &["code"]),
            ("LOAD_LOCAL", &["code"]),
            ("INTEROP_CALL", &["intrinsic", "text.from_byte", "1", "i64"]),
            ("RET", &[]),
        ];
        let mut scratch = [0; 512];
        let mut text = writer {
            scratch: &mut scratch,
            length: 0,
        };
        let good = wrapper_function(name, &["code: i64"], "text", marker, &body);
        lower_functions(
            cursor::new(&good),
            None,
            &mut text,
            profile::v3_text_from_byte,
        )
        .unwrap();
        let decoded = core::str::from_utf8(&text.scratch[..text.length]).unwrap();
        assert!(decoded.contains("    INTEROP_CALL intrinsic text.from_byte 1 i64 ; line 19\n"));
        assert!(!decoded.contains(marker));
        text.length = 0;
        assert_eq!(
            lower_functions(
                cursor::new(&good),
                None,
                &mut text,
                profile::v3_event_option
            ),
            Err(error::unsupported)
        );
        let bad_name = wrapper_function("other", &["code: i64"], "text", marker, &body);
        let bad_marker = wrapper_function(
            name,
            &["code: i64"],
            "text",
            "@intrinsic(\"text.byte_at\")",
            &body,
        );
        let bad_parameter = wrapper_function(name, &["value: i64"], "text", marker, &body);
        let bad_result = wrapper_function(name, &["code: i64"], "i64", marker, &body);
        let mut console_body = body;
        console_body[5] = ("CALL", &["println", "1"]);
        let bad_console = wrapper_function(name, &["code: i64"], "text", marker, &console_body);
        body[2] = ("CAST", &["i32"]);
        let bad_cast = wrapper_function(name, &["code: i64"], "text", marker, &body);
        for data in [
            &bad_name,
            &bad_marker,
            &bad_parameter,
            &bad_result,
            &bad_console,
            &bad_cast,
        ] {
            text.length = 0;
            assert_eq!(
                lower_functions(
                    cursor::new(data),
                    None,
                    &mut text,
                    profile::v3_text_from_byte
                ),
                Err(error::unsupported)
            );
        }
    }

    #[test]
    fn wire_source_lines_have_exactly_one_representation() {
        for (line, expected) in [(0, "    RET\n"), (7, "    RET ; line 7\n")] {
            let data = instruction("RET", &[], line);
            let mut scratch = [0; 64];
            let mut out = writer {
                scratch: &mut scratch,
                length: 0,
            };
            lower_instruction(&mut cursor::new(&data), &mut out, profile::v3).unwrap();
            assert_eq!(&out.scratch[..out.length], expected.as_bytes());
        }
    }

    #[test]
    fn debug_binding_data_stays_in_quoted_fields() {
        let mut data = Vec::new();
        put_string(&mut data, "folder\\\"x.matrix");
        data.extend(1u32.to_le_bytes());
        for binding in ["visible", "$ny.temp.field_value.0", "book::Meter"] {
            put_string(&mut data, binding);
        }
        data.extend(3u32.to_le_bytes());
        let mut scratch = [0; 160];
        let mut out = writer {
            scratch: &mut scratch,
            length: 0,
        };
        let mut rows = cursor::new(&data);
        lower_debug(&mut rows, &mut out, 2).unwrap();
        rows.finish().unwrap();
        let text = core::str::from_utf8(&out.scratch[..out.length]).unwrap();
        source_debug::validate(text.trim(), 2).unwrap();
        let record = source_debug::view(text.trim()).unwrap();
        assert!(
            record
                .path()
                .bytes()
                .eq(b"folder\\\"x.matrix".iter().copied())
        );
        assert_eq!(record.bindings().next().unwrap().scope_depth, 3);
    }

    #[test]
    fn string_constants_escape_raw_binary_text_before_parsing() {
        let mut data = Vec::from(1u32.to_le_bytes());
        put_string(&mut data, "S1");
        put_string(&mut data, "é\\tab\t\n\"");
        let mut scratch = [0; 96];
        let mut out = writer {
            scratch: &mut scratch,
            length: 0,
        };
        lower_constants(cursor::new(&data), &mut out).unwrap();
        assert_eq!(
            &out.scratch[..out.length],
            "# String constants\nconst S1 = \"é\\\\tab\\t\\n\\\"\"\n".as_bytes(),
        );
    }

    #[test]
    fn raw_backspace_is_refused_without_rewriting_it_as_text() {
        let mut scratch = [0; 32];
        let mut out = writer {
            scratch: &mut scratch,
            length: 0,
        };
        assert_eq!(out.quoted("a\u{8}b", true), Err(error::syntax));
    }
}
