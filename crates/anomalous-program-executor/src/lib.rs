#![no_std]
#![forbid(unsafe_code)]
#![allow(non_camel_case_types, non_upper_case_globals)]

//! Experimental host qualification executors for admitted NIL (ADRs 0104–0116).
//! This is not a native-integrated or full-corpus-qualified NIL interpreter.
//! Production entries require whole-edition admission. The opt-in host conformance
//! entry accepts a distinct raw validation witness, never a production package.
//! Storage, dispatch and output are bounded. Effects use a witness-bound
//! console sink or an explicitly supplied host monotonic clock provider.

use anomalous_native_runtime::{maximum_write_bytes, validate_console_text};
use anomalous_program_manifest::{
    admitted_edition, authority,
    execution_view::{
        maximum_constants, maximum_instructions, maximum_locals, maximum_stack_values, record,
    },
};
use core::fmt::Write;

pub mod flow;

#[cfg(feature = "host_conformance")]
pub mod conformance;

pub const maximum_output_bytes: usize = 65536;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum error {
    invalid_limits,
    instruction_limit,
    output_limit,
    output_policy,
    division_by_zero,
    division_overflow,
    shift_count,
    service,
    #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
    setup_commit_unknown,
    authority,
    invalid_state,
    frame_limit,
    stack_limit,
    generated_fallthrough,
    text_limit,
    array_limit,
    array_bounds,
    record_limit,
    global_uninitialized,
    enum_shape,
    scalar_conversion,
    record_uninitialized,
    buffer_released,
    program_panic,
    nildata_limit,
    nildata_operation,
    /// A typed NIL fault propagated past the outermost frame.
    #[cfg(not(target_os = "none"))]
    unhandled_fault,
    #[cfg(not(target_os = "none"))]
    sleep_limit,
    #[cfg(not(target_os = "none"))]
    entropy_limit,
    #[cfg(not(target_os = "none"))]
    file_limit,
}

impl error {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::invalid_limits => "invalid_limits",
            Self::instruction_limit => "instruction_limit",
            Self::output_limit => "output_limit",
            Self::output_policy => "output_policy",
            Self::division_by_zero => "division_by_zero",
            Self::division_overflow => "division_overflow",
            Self::shift_count => "shift_count",
            Self::service => "service",
            #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
            Self::setup_commit_unknown => "setup_commit_unknown",
            Self::authority => "authority",
            Self::invalid_state => "invalid_state",
            Self::frame_limit => "frame_limit",
            Self::stack_limit => "stack_limit",
            Self::generated_fallthrough => "generated_fallthrough",
            Self::text_limit => "text_limit",
            Self::array_limit => "array_limit",
            Self::array_bounds => "array_bounds",
            Self::record_limit => "record_limit",
            Self::global_uninitialized => "global_uninitialized",
            Self::enum_shape => "enum_shape",
            Self::scalar_conversion => "scalar_conversion",
            Self::record_uninitialized => "record_uninitialized",
            Self::buffer_released => "buffer_released",
            Self::program_panic => "program_panic",
            Self::nildata_limit => "nildata_limit",
            Self::nildata_operation => "nildata_operation",
            #[cfg(not(target_os = "none"))]
            Self::unhandled_fault => "unhandled_fault",
            #[cfg(not(target_os = "none"))]
            Self::sleep_limit => "sleep_limit",
            #[cfg(not(target_os = "none"))]
            Self::entropy_limit => "entropy_limit",
            #[cfg(not(target_os = "none"))]
            Self::file_limit => "file_limit",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct limits {
    pub instructions: usize,
    pub output_bytes: usize,
}

impl Default for limits {
    fn default() -> Self {
        Self {
            instructions: maximum_instructions,
            output_bytes: maximum_output_bytes,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct statistics {
    /// Dispatched instructions, including a failing instruction. Exhaustion
    /// happens before dispatch and does not increment this counter.
    pub instructions: usize,
    /// Nonempty, validated requests attempted (including a refused request).
    pub console_calls: usize,
    /// Bytes acknowledged by successful whole requests, never presumed writes.
    pub output_bytes: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct execution {
    pub outcome: Result<i64, error>,
    pub statistics: statistics,
    pub edition_identity: [u8; 32],
    /// The physical line for text and the encoded source line for binary.
    /// Zero means no diagnostic line is available.
    pub line: usize,
}

/// Created only after checking the admitted workload authority and the whole
/// payload. This is a userspace proof object, not a kernel grant. The receiver
/// must still enforce its own task-bound grant before native integration.
pub struct console_request<'a> {
    edition_identity: [u8; 32],
    sequence: usize,
    bytes: &'a [u8],
}

impl console_request<'_> {
    pub const fn edition_identity(&self) -> [u8; 32] {
        self.edition_identity
    }
    pub const fn sequence(&self) -> usize {
        self.sequence
    }
    pub const fn bytes(&self) -> &[u8] {
        self.bytes
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum service_error {
    refused,
}

pub trait console_sink {
    /// Acknowledge the complete request or return refusal. The executor never
    /// retries. Refusal does not promise rollback of effects inside the sink.
    fn write(&mut self, request: console_request<'_>) -> Result<(), service_error>;
}

/// A clock read authorized for this immutable edition in a single execution.
#[cfg(not(target_os = "none"))]
pub struct clock_request {
    edition_identity: [u8; 32],
    sequence: usize,
}

#[cfg(not(target_os = "none"))]
impl clock_request {
    pub const fn edition_identity(&self) -> [u8; 32] {
        self.edition_identity
    }

    /// One-based count of requests attempted in the provider's execution.
    pub const fn sequence(&self) -> usize {
        self.sequence
    }
}

/// Explicit host provider for the admitted monotonic clock service.
#[cfg(not(target_os = "none"))]
pub trait monotonic_clock {
    /// Return a signed millisecond sample or refuse. Samples must be
    /// nondecreasing within the execution. A failed read is never retried.
    fn read(&mut self, request: clock_request) -> Result<i64, service_error>;
}

/// A positive, budgeted sleep request scoped to one immutable edition.
#[cfg(not(target_os = "none"))]
pub struct sleep_request {
    edition_identity: [u8; 32],
    sequence: usize,
    milliseconds: i64,
}

#[cfg(not(target_os = "none"))]
impl sleep_request {
    pub const fn edition_identity(&self) -> [u8; 32] {
        self.edition_identity
    }

    /// One-based attempt count shared with reads from the same provider.
    pub const fn sequence(&self) -> usize {
        self.sequence
    }

    pub const fn milliseconds(&self) -> i64 {
        self.milliseconds
    }
}

/// Explicit host provider for signed wall-clock milliseconds and bounded sleep.
#[cfg(not(target_os = "none"))]
pub trait time_provider {
    /// Return milliseconds since the Unix epoch. Consecutive reads may go backward.
    fn read_wall_clock(&mut self, request: clock_request) -> Result<i64, service_error>;

    /// Acknowledge a requested delay or refuse it. The executor never retries.
    fn sleep(&mut self, request: sleep_request) -> Result<(), service_error>;
}

/// An authorized entropy fill for the immutable edition being executed.
#[cfg(not(target_os = "none"))]
pub struct entropy_request {
    edition_identity: [u8; 32],
    sequence: usize,
    byte_count: usize,
}

#[cfg(not(target_os = "none"))]
impl entropy_request {
    pub const fn edition_identity(&self) -> [u8; 32] {
        self.edition_identity
    }

    /// One-based attempt count, including fills for rejected samples.
    pub const fn sequence(&self) -> usize {
        self.sequence
    }

    pub const fn byte_count(&self) -> usize {
        self.byte_count
    }
}

/// Explicit host source for the admitted entropy service.
#[cfg(not(target_os = "none"))]
pub trait entropy_provider {
    /// Fill the supplied buffer and return the number of bytes written.
    /// A refused or short fill produces a NIL Result error without retry.
    fn fill(&mut self, request: entropy_request, output: &mut [u8])
    -> Result<usize, service_error>;
}

/// One caller-authorized relative leaf name for the scoped host file service.
#[cfg(not(target_os = "none"))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct file_scope<'a> {
    leaf: &'a str,
}

#[cfg(not(target_os = "none"))]
impl<'a> file_scope<'a> {
    pub fn new(leaf: &'a str) -> Option<Self> {
        if leaf.is_empty()
            || leaf.len() > 255
            || matches!(leaf, "." | "..")
            || leaf.contains(['/', '\\', ':', '\0'])
        {
            return None;
        }
        Some(Self { leaf })
    }

    pub const fn leaf(&self) -> &'a str {
        self.leaf
    }
}

/// A request for one authorized file in the immutable edition being executed.
#[cfg(not(target_os = "none"))]
pub struct file_request<'a> {
    edition_identity: [u8; 32],
    sequence: usize,
    leaf: &'a str,
}

#[cfg(not(target_os = "none"))]
impl<'a> file_request<'a> {
    pub const fn edition_identity(&self) -> [u8; 32] {
        self.edition_identity
    }

    /// One-based attempt count shared by the four file operations.
    pub const fn sequence(&self) -> usize {
        self.sequence
    }

    pub const fn leaf(&self) -> &'a str {
        self.leaf
    }
}

/// Bounded file provider failures mapped to an operation's NIL Result error.
#[cfg(not(target_os = "none"))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum file_error {
    not_found,
    refused,
    write_failed,
}

/// Explicit host provider for the file selected by the caller.
#[cfg(not(target_os = "none"))]
pub trait file_provider {
    /// Return the file's signed Unix modification time in milliseconds.
    fn modified_at(&mut self, request: file_request<'_>) -> Result<i64, file_error>;

    /// Return the file's size in bytes.
    fn size(&mut self, request: file_request<'_>) -> Result<u64, file_error>;

    /// Replace the file with exactly these bytes on success, including empty input.
    fn write_text(&mut self, request: file_request<'_>, contents: &[u8]) -> Result<(), file_error>;

    /// Delete the file and report whether it existed.
    fn delete(&mut self, request: file_request<'_>) -> Result<bool, file_error>;
}

#[derive(Clone, Copy)]
enum value<'a> {
    integer(i64),
    text(&'a str),
}

struct machine<'a> {
    stack: [value<'a>; maximum_stack_values],
    depth: usize,
    locals: [Option<(&'a str, value<'a>)>; maximum_locals],
    local_count: usize,
    constants: [Option<(&'a str, &'a str)>; maximum_constants],
    constant_count: usize,
    stats: statistics,
    line: usize,
}

impl<'a> machine<'a> {
    fn new() -> Self {
        Self {
            stack: [value::integer(0); maximum_stack_values],
            depth: 0,
            locals: [None; maximum_locals],
            local_count: 0,
            constants: [None; maximum_constants],
            constant_count: 0,
            stats: statistics::default(),
            line: 0,
        }
    }

    fn push(&mut self, value: value<'a>) -> Result<(), error> {
        let slot = self.stack.get_mut(self.depth).ok_or(error::invalid_state)?;
        *slot = value;
        self.depth += 1;
        Ok(())
    }

    fn pop(&mut self) -> Result<value<'a>, error> {
        self.depth = self.depth.checked_sub(1).ok_or(error::invalid_state)?;
        Ok(self.stack[self.depth])
    }

    fn integer(&mut self) -> Result<i64, error> {
        match self.pop()? {
            value::integer(number) => Ok(number),
            value::text(_) => Err(error::invalid_state),
        }
    }

    fn console(
        &mut self,
        newline: bool,
        admitted: &admitted_edition<'_>,
        budget: limits,
        sink: &mut impl console_sink,
    ) -> Result<(), error> {
        if admitted.granted_services() & authority::console_write == 0 {
            return Err(error::authority);
        }
        let item = self.pop()?;
        publish_console(
            item,
            newline,
            admitted.identity(),
            admitted.granted_services(),
            budget.output_bytes,
            &mut self.stats,
            sink,
        )
    }

    fn run(
        &mut self,
        admitted: &admitted_edition<'a>,
        budget: limits,
        sink: &mut impl console_sink,
    ) -> Result<i64, error> {
        if budget.instructions > maximum_instructions || budget.output_bytes > maximum_output_bytes
        {
            return Err(error::invalid_limits);
        }
        let mut in_main = false;
        for record in admitted.execution_records() {
            match record.map_err(|_| error::invalid_state)? {
                record::constant { name, escaped } => {
                    *self
                        .constants
                        .get_mut(self.constant_count)
                        .ok_or(error::invalid_state)? = Some((name, escaped));
                    self.constant_count += 1;
                }
                record::function { name } => in_main = name == "main",
                record::end_function => in_main = false,
                record::instruction(instruction) if in_main => {
                    self.line = instruction.line;
                    if self.stats.instructions == budget.instructions {
                        return Err(error::instruction_limit);
                    }
                    self.stats.instructions += 1;
                    match instruction.fields() {
                        ["PUSH_CONST", text] => self.push(value::integer(
                            text.parse().map_err(|_| error::invalid_state)?,
                        ))?,
                        ["PUSH_CONST_STR", name] => {
                            let (_, escaped) = self.constants[..self.constant_count]
                                .iter()
                                .flatten()
                                .find(|(key, _)| key == name)
                                .ok_or(error::invalid_state)?;
                            self.push(value::text(escaped))?;
                        }
                        ["STORE_LOCAL", name] => {
                            let item = self.pop()?;
                            if let Some(slot) = self.locals[..self.local_count]
                                .iter_mut()
                                .flatten()
                                .find(|(key, _)| key == name)
                            {
                                slot.1 = item;
                            } else {
                                *self
                                    .locals
                                    .get_mut(self.local_count)
                                    .ok_or(error::invalid_state)? = Some((name, item));
                                self.local_count += 1;
                            }
                        }
                        ["LOAD_LOCAL", name] => {
                            let (_, item) = self.locals[..self.local_count]
                                .iter()
                                .flatten()
                                .find(|(key, _)| key == name)
                                .ok_or(error::invalid_state)?;
                            self.push(*item)?;
                        }
                        ["CAST", width] => {
                            let number = narrow(self.integer()?, width)?;
                            self.push(value::integer(number))?;
                        }
                        ["NEG", width] => {
                            let number = narrow(self.integer()?, width)?;
                            self.push(value::integer(narrow(number.wrapping_neg(), width)?))?;
                        }
                        [
                            operation @ ("ADD" | "SUB" | "MUL" | "DIV" | "MOD" | "BIT_AND"
                            | "BIT_OR" | "BIT_XOR" | "SHL" | "SHR"),
                            width,
                        ] => {
                            let right = self.integer()?;
                            let left = self.integer()?;
                            self.push(value::integer(binary(operation, width, left, right)?))?;
                        }
                        [
                            operation @ ("CMP_EQ" | "CMP_NE" | "CMP_LT" | "CMP_LE" | "CMP_GT"
                            | "CMP_GE"),
                        ] => {
                            let right = self.integer()?;
                            let left = self.integer()?;
                            let truth = match *operation {
                                "CMP_EQ" => left == right,
                                "CMP_NE" => left != right,
                                "CMP_LT" => left < right,
                                "CMP_LE" => left <= right,
                                "CMP_GT" => left > right,
                                "CMP_GE" => left >= right,
                                _ => return Err(error::invalid_state),
                            };
                            self.push(value::integer(i64::from(truth)))?;
                        }
                        ["NOT"] => {
                            let number = self.integer()?;
                            self.push(value::integer(i64::from(number == 0)))?;
                        }
                        ["POP"] => {
                            self.pop()?;
                        }
                        ["NOP"] => {}
                        ["RET"] => {
                            let result = self.integer()?;
                            return if self.depth == 0 {
                                Ok(result)
                            } else {
                                Err(error::invalid_state)
                            };
                        }
                        ["CALL", name, "1"] => {
                            let newline = match *name {
                                "println" | "core__print" | "console__writeln" => true,
                                "console__write" | "console__sys_write" => false,
                                _ => return Err(error::invalid_state),
                            };
                            self.console(newline, admitted, budget, sink)?;
                        }
                        [operation @ ("CONSOLE_WRITE" | "CONSOLE_WRITELN")] => {
                            self.console(*operation == "CONSOLE_WRITELN", admitted, budget, sink)?
                        }
                        [
                            "INTEROP_CALL",
                            "intrinsic",
                            name @ ("console.write" | "console.writeln"),
                            "1",
                            "void",
                        ] => self.console(*name == "console.writeln", admitted, budget, sink)?,
                        _ => return Err(error::invalid_state),
                    }
                }
                record::instruction(_) => {}
            }
        }
        Err(error::invalid_state)
    }
}

/// Run only `main`. Other bodies still contribute authority during admission.
/// Earlier acknowledged output remains observable if a later instruction fails.
/// No source path, ambient host service, allocator, clock, FFI or native grant is read.
pub fn execute(
    admitted: &admitted_edition<'_>,
    budget: limits,
    sink: &mut impl console_sink,
) -> execution {
    let mut machine = machine::new();
    let outcome = machine.run(admitted, budget, sink);
    execution {
        outcome,
        statistics: machine.stats,
        edition_identity: admitted.identity(),
        line: machine.line,
    }
}

// Shared effect path for admitted and raw checked workloads. A request requires
// complete payload, authority and budget checks here.
fn publish_console(
    item: value<'_>,
    newline: bool,
    identity: [u8; 32],
    granted: u64,
    output_limit: usize,
    stats: &mut statistics,
    sink: &mut impl console_sink,
) -> Result<(), error> {
    if granted & authority::console_write == 0 {
        return Err(error::authority);
    }
    let mut output = output_buffer::new();
    match item {
        value::integer(number) => {
            write!(&mut output, "{number}").map_err(|_| error::output_limit)?
        }
        value::text(escaped) => output.decode(escaped)?,
    }
    publish_output(&mut output, newline, identity, output_limit, stats, sink)
}

fn publish_decoded_console(
    bytes: &[u8],
    newline: bool,
    identity: [u8; 32],
    granted: u64,
    output_limit: usize,
    stats: &mut statistics,
    sink: &mut impl console_sink,
) -> Result<(), error> {
    if granted & authority::console_write == 0 {
        return Err(error::authority);
    }
    let mut output = output_buffer::new();
    output.append(bytes)?;
    publish_output(&mut output, newline, identity, output_limit, stats, sink)
}

// Both callers check the witness-bound authority before decoding/copying text.
// This shared publication path applies the same payload and accounting rules.
fn publish_output(
    output: &mut output_buffer,
    newline: bool,
    identity: [u8; 32],
    output_limit: usize,
    stats: &mut statistics,
    sink: &mut impl console_sink,
) -> Result<(), error> {
    if newline {
        output.append(b"\n")?;
    }
    let bytes = output.bytes();
    // The service rejects empty writes; an empty non-newline instruction
    // has no observable output and therefore makes no service request.
    if bytes.is_empty() {
        return Ok(());
    }
    validate_console_text(bytes).map_err(|_| error::output_policy)?;
    send_output(bytes, identity, output_limit, stats, sink)
}

// Only the negotiated profile-60 read or profile-61 save entry may publish a
// complete renderer body. Raw console writes keep the ordinary transport cap.
#[cfg(feature = "native_renderer_baseline")]
fn publish_renderer_output(
    bytes: &[u8],
    identity: [u8; 32],
    granted: u64,
    output_limit: usize,
    stats: &mut statistics,
    sink: &mut impl console_sink,
) -> Result<(), error> {
    if granted & authority::console_write == 0 {
        return Err(error::authority);
    }
    if bytes.is_empty() {
        return Ok(());
    }
    if bytes.len() > output_limit {
        return Err(error::output_limit);
    }
    anomalous_native_runtime::validate_renderer_text(bytes).map_err(|_| error::output_policy)?;
    send_output(bytes, identity, output_limit, stats, sink)
}

fn send_output(
    bytes: &[u8],
    identity: [u8; 32],
    output_limit: usize,
    stats: &mut statistics,
    sink: &mut impl console_sink,
) -> Result<(), error> {
    let total = stats
        .output_bytes
        .checked_add(bytes.len())
        .ok_or(error::output_limit)?;
    if total > output_limit {
        return Err(error::output_limit);
    }
    stats.console_calls += 1;
    sink.write(console_request {
        edition_identity: identity,
        sequence: stats.console_calls,
        bytes,
    })
    .map_err(|_| error::service)?;
    stats.output_bytes = total;
    Ok(())
}

fn narrow(number: i64, width: &str) -> Result<i64, error> {
    match width {
        "i32" => Ok(number as i32 as i64),
        "i64" => Ok(number),
        _ => Err(error::invalid_state),
    }
}

fn binary(operation: &str, width: &str, left: i64, original_right: i64) -> Result<i64, error> {
    let left = narrow(left, width)?;
    let right = narrow(original_right, width)?;
    let result = match operation {
        "ADD" => left.wrapping_add(right),
        "SUB" => left.wrapping_sub(right),
        "MUL" => left.wrapping_mul(right),
        "BIT_AND" => left & right,
        "BIT_OR" => left | right,
        "BIT_XOR" => left ^ right,
        "DIV" | "MOD" => {
            if right == 0 {
                return Err(error::division_by_zero);
            }
            let minimum = if width == "i32" {
                i32::MIN as i64
            } else {
                i64::MIN
            };
            if left == minimum && right == -1 {
                return Err(error::division_overflow);
            }
            if operation == "DIV" {
                left / right
            } else {
                left % right
            }
        }
        "SHL" | "SHR" => {
            let bits = if width == "i32" { 32 } else { 64 };
            if !(0..bits).contains(&original_right) {
                return Err(error::shift_count);
            }
            if operation == "SHL" {
                left.wrapping_shl(original_right as u32)
            } else {
                left >> original_right as u32
            }
        }
        _ => return Err(error::invalid_state),
    };
    narrow(result, width)
}

struct output_buffer {
    bytes: [u8; maximum_write_bytes],
    length: usize,
}

impl output_buffer {
    fn new() -> Self {
        Self {
            bytes: [0; maximum_write_bytes],
            length: 0,
        }
    }
    fn bytes(&self) -> &[u8] {
        &self.bytes[..self.length]
    }
    fn append(&mut self, bytes: &[u8]) -> Result<(), error> {
        let end = self
            .length
            .checked_add(bytes.len())
            .ok_or(error::output_limit)?;
        self.bytes
            .get_mut(self.length..end)
            .ok_or(error::output_limit)?
            .copy_from_slice(bytes);
        self.length = end;
        Ok(())
    }
    fn decode(&mut self, escaped: &str) -> Result<(), error> {
        decode_text(escaped, |bytes| self.append(bytes))
    }
}

struct escaped_text<'a> {
    chars: core::str::Chars<'a>,
    preserved_b: bool,
}

impl<'a> escaped_text<'a> {
    fn new(escaped: &'a str) -> Self {
        Self {
            chars: escaped.chars(),
            preserved_b: false,
        }
    }
}

impl Iterator for escaped_text<'_> {
    type Item = Result<char, error>;

    fn next(&mut self) -> Option<Self::Item> {
        if core::mem::take(&mut self.preserved_b) {
            return Some(Ok('b'));
        }
        let ch = self.chars.next()?;
        if ch != '\\' {
            return Some(Ok(ch));
        }
        Some(match self.chars.next() {
            Some('n') => Ok('\n'),
            Some('r') => Ok('\r'),
            Some('t') => Ok('\t'),
            Some('v') => Ok('\u{b}'),
            Some('f') => Ok('\u{c}'),
            Some('\\') => Ok('\\'),
            Some('"') => Ok('"'),
            // The pinned C++ loader preserves this unknown escape.
            Some('b') => {
                self.preserved_b = true;
                Ok('\\')
            }
            _ => Err(error::invalid_state),
        })
    }
}

// Only borrowed literals need escape decoding. Computed spans carry raw bytes.
fn decode_text(
    escaped: &str,
    mut append: impl FnMut(&[u8]) -> Result<(), error>,
) -> Result<(), error> {
    for ch in escaped_text::new(escaped) {
        append(ch?.encode_utf8(&mut [0; 4]).as_bytes())?;
    }
    Ok(())
}

impl Write for output_buffer {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        self.append(text.as_bytes()).map_err(|_| core::fmt::Error)
    }
}

#[cfg(test)]
mod tests;
