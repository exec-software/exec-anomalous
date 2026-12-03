//! Report validated v3 wire records in the pinned SDK inventory format.
#![forbid(unsafe_code)]
#![allow(non_camel_case_types)]

use anomalous_program_flow::binary_v3::{self, observer, summary, type_kind};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::process::ExitCode;

#[derive(Default)]
struct inventory<'a> {
    functions: BTreeSet<&'a str>,
    opcodes: BTreeMap<&'a str, u32>,
    interop: BTreeMap<(&'a str, &'a str), u32>,
    interop_signatures: BTreeMap<Vec<&'a str>, u32>,
    callable_dispatches: BTreeMap<Vec<&'a str>, u32>,
    reserved_operands: BTreeMap<&'a str, u32>,
    direct_calls: BTreeMap<&'a str, u32>,
    declarations: Vec<declaration<'a>>,
}

enum declaration<'a> {
    structure(&'a str),
    field(&'a str, &'a str, &'a str),
    enumeration(&'a str),
    variant(&'a str, &'a str, &'a str),
    annotation(&'a str, &'a str),
    function_annotation(&'a str, &'a str),
}

impl<'a> observer<'a> for inventory<'a> {
    fn function(&mut self, name: &'a str) {
        self.functions.insert(name);
    }

    fn function_annotation(&mut self, function: &'a str, annotation: &'a str) {
        self.declarations
            .push(declaration::function_annotation(function, annotation));
    }

    fn instruction(
        &mut self,
        _function: &'a str,
        _index: u32,
        opcode: &'a str,
        operands: &[&'a str],
        _line: u32,
    ) {
        *self.opcodes.entry(opcode).or_default() += 1;
        match (opcode, operands) {
            ("INTEROP_CALL", [namespace, target, ..]) => {
                *self.interop.entry((namespace, target)).or_default() += 1;
                count_signature(&mut self.interop_signatures, operands);
            }
            ("CALL" | "PUSH_FN_PTR", [target, ..]) => {
                if opcode == "CALL" {
                    *self.direct_calls.entry(target).or_default() += 1;
                }
                if reserved(target) {
                    count_signature(&mut self.callable_dispatches, operands);
                }
            }
            _ => {}
        }
        for operand in operands.iter().copied().filter(|operand| reserved(operand)) {
            *self.reserved_operands.entry(operand).or_default() += 1;
        }
    }

    fn structure(&mut self, name: &'a str) {
        self.declarations.push(declaration::structure(name));
    }

    fn field(&mut self, structure: &'a str, name: &'a str, kind: &'a str) {
        self.declarations
            .push(declaration::field(structure, name, kind));
    }

    fn enumeration(&mut self, name: &'a str) {
        self.declarations.push(declaration::enumeration(name));
    }

    fn variant(&mut self, enumeration: &'a str, name: &'a str, payload: &'a str) {
        self.declarations
            .push(declaration::variant(enumeration, name, payload));
    }

    fn type_annotation(&mut self, _kind: type_kind, owner: &'a str, annotation: &'a str) {
        self.declarations
            .push(declaration::annotation(owner, annotation));
    }
}

fn reserved(operand: &str) -> bool {
    operand.starts_with("@intrinsic") || operand.starts_with("@interop")
}

fn count_signature<'a>(counts: &mut BTreeMap<Vec<&'a str>, u32>, operands: &[&'a str]) {
    if let Some(count) = counts.get_mut(operands) {
        *count += 1;
    } else {
        counts.insert(operands.to_vec(), 1);
    }
}

struct quoted<'a>(&'a str);

impl fmt::Display for quoted<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("\"")?;
        for ch in self.0.chars() {
            match ch {
                '"' | '\\' => write!(formatter, "\\{ch}")?,
                ch if ch.is_control() => write!(formatter, "{}", ch.escape_default())?,
                _ => write!(formatter, "{ch}")?,
            }
        }
        formatter.write_str("\"")
    }
}

impl inventory<'_> {
    fn write(
        &self,
        artifact: &str,
        result: summary<'_>,
        output: &mut impl Write,
    ) -> io::Result<()> {
        writeln!(output, "artifact\t{}", quoted(artifact))?;
        writeln!(output, "module\t{}", quoted(result.module))?;
        writeln!(output, "functions\t{}", result.functions)?;
        writeln!(output, "encoded_instructions\t{}", result.instructions)?;
        // The pinned SDK wraps each function with a skip jump and two labels.
        let flattened = u64::from(result.instructions) + 3 * u64::from(result.functions);
        writeln!(output, "flattened_instructions\t{flattened}")?;
        writeln!(output, "string_constants\t{}", result.constants)?;
        writeln!(output, "structs\t{}", result.structs)?;
        writeln!(output, "classes\t0")?;
        writeln!(output, "enums\t{}", result.enums)?;
        writeln!(
            output,
            "ai_context_annotations\t{}",
            result.ai_context_annotations
        )?;
        let interop_sites = self.opcodes.get("INTEROP_CALL").copied().unwrap_or(0);
        writeln!(output, "direct_interop_sites\t{interop_sites}")?;
        writeln!(
            output,
            "unique_direct_interop_targets\t{}",
            self.interop.len()
        )?;
        writeln!(
            output,
            "unique_direct_call_signatures\t{}",
            self.interop_signatures.len()
        )?;
        writeln!(
            output,
            "unique_reserved_dispatch_operands\t{}",
            self.reserved_operands.len()
        )?;
        writeln!(
            output,
            "unique_callable_dispatches\t{}",
            self.callable_dispatches.len()
        )?;

        for (opcode, count) in &self.opcodes {
            writeln!(output, "opcode\t{count}\t{opcode}")?;
        }
        for ((namespace, target), count) in &self.interop {
            writeln!(
                output,
                "interop\t{count}\t{}\t{}",
                quoted(namespace),
                quoted(target)
            )?;
        }
        for (category, signatures) in [
            ("interop_signature", &self.interop_signatures),
            ("callable_dispatch", &self.callable_dispatches),
        ] {
            for (operands, count) in signatures {
                write!(output, "{category}\t{count}")?;
                for operand in operands {
                    write!(output, "\t{}", quoted(operand))?;
                }
                writeln!(output)?;
            }
        }
        for (operand, count) in &self.reserved_operands {
            writeln!(
                output,
                "reserved_dispatch_operand\t{count}\t{}",
                quoted(operand)
            )?;
        }
        for (target, count) in &self.direct_calls {
            if !self.functions.contains(target) {
                writeln!(
                    output,
                    "call_target_outside_function_table\t{count}\t{}",
                    quoted(target)
                )?;
            }
        }
        for declaration in &self.declarations {
            match declaration {
                declaration::structure(name) => writeln!(output, "struct_decl\t{}", quoted(name))?,
                declaration::field(owner, name, kind) => {
                    writeln!(
                        output,
                        "struct_field\t{}\t{}\t{}",
                        quoted(owner),
                        quoted(name),
                        quoted(kind)
                    )?;
                }
                declaration::enumeration(name) => writeln!(output, "enum_decl\t{}", quoted(name))?,
                declaration::variant(owner, name, payload) => {
                    writeln!(
                        output,
                        "enum_variant\t{}\t{}\t{}",
                        quoted(owner),
                        quoted(name),
                        quoted(payload)
                    )?;
                }
                declaration::annotation(owner, annotation) => {
                    writeln!(
                        output,
                        "type_annotation\t{}\t{}",
                        quoted(owner),
                        quoted(annotation)
                    )?;
                }
                declaration::function_annotation(function, annotation) => {
                    writeln!(
                        output,
                        "function_annotation\t{}\t{}",
                        quoted(function),
                        quoted(annotation)
                    )?;
                }
            }
        }
        writeln!(
            output,
            "function_annotations\t{}",
            result.function_annotations
        )?;
        Ok(())
    }
}

fn run() -> Result<(), String> {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let [option, bound, path] = arguments.as_slice() else {
        return Err("usage: program_binary_v3_inspect --max-bytes MAX_BYTES EDITION".into());
    };
    if option != "--max-bytes" {
        return Err("usage: program_binary_v3_inspect --max-bytes MAX_BYTES EDITION".into());
    }
    let maximum = binary_v3::maximum_inspection_bytes;
    let bound = bound
        .to_str()
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|limit| (1..=maximum).contains(limit))
        .ok_or_else(|| format!("MAX_BYTES must be an integer in 1..={maximum}"))?;
    let path = path.to_str().ok_or("edition path must be UTF-8")?;
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(bound as u64 + 1).read_to_end(&mut bytes))
        .map_err(|error| format!("could not read {} ({error})", quoted(path)))?;

    let mut records = inventory::default();
    let result =
        binary_v3::inspect(&bytes, bound, &mut records).map_err(|error| error.to_string())?;
    let mut output = BufWriter::new(io::stdout().lock());
    records
        .write(path, result, &mut output)
        .and_then(|()| output.flush())
        .map_err(|error| format!("could not write inventory ({error})"))
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
