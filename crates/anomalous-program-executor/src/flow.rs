//! Iterative execution of separately admitted control-flow profiles.
//! Storage is caller-owned, fixed-capacity and scrubbed at both ends of a run.

use super::{
    binary, console_sink, error, execution, maximum_output_bytes, narrow, publish_console,
    publish_decoded_console, statistics,
};
#[cfg(not(target_os = "none"))]
use super::{
    clock_request, entropy_provider, file_provider, file_scope, monotonic_clock, sleep_request,
    time_provider,
};
#[cfg(not(target_os = "none"))]
use anomalous_program_flow::file_time_form;
use anomalous_program_flow::{admitted_program, kind, maximum_global_slots, operation, program};
#[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
use anomalous_program_flow::{preference_kind, preference_response};
#[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
use anomalous_program_manifest::authority;

mod array;
use array::{array_arena, array_handle};
#[cfg(not(target_os = "none"))]
mod entropy;
#[cfg(not(target_os = "none"))]
pub use entropy::{maximum_entropy_bytes, maximum_entropy_requests};
#[cfg(not(target_os = "none"))]
mod file;
#[cfg(not(target_os = "none"))]
pub use file::{maximum_file_requests, maximum_file_total_write_bytes, maximum_file_write_bytes};
mod record;
use record::{record_arena, record_handle};
mod enumeration;
use enumeration::enum_value;
#[cfg(not(target_os = "none"))]
mod fault;
mod float_console;
#[cfg(not(target_os = "none"))]
mod memory;
#[cfg(any(not(target_os = "none"), feature = "native_setup"))]
mod nildata;
mod text;
mod typed_scalar;
use text::{text_arena, text_span};

#[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
pub const maximum_conversation_save_steps: usize =
    anomalous_native_runtime::execution_report::save_fuel as usize;
#[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
pub const maximum_conversation_save_patch_bytes: usize =
    anomalous_native_runtime::renderer_bridge::selected_body_bytes;
#[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
pub const maximum_conversation_save_bytes: usize = maximum_conversation_save_patch_bytes - 21;
pub const maximum_steps: usize = 65536;
pub const maximum_frames: usize = 16;
pub const maximum_values: usize = 256;
pub const maximum_locals: usize = 128;
/// Cumulative decoded computed-text bytes per execution, with no reclamation
/// until the run ends. Literals remain borrowed and do not consume this arena.
pub const maximum_text_bytes: usize = 65536;
/// Array and buffer descriptors and backing cells are charged for the run.
pub const maximum_arrays: usize = 128;
/// The desktop and sidebar queries share this descriptor capacity for
/// short-lived NILData results. The element limit stays fixed.
#[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
pub const maximum_desktop_arrays: usize = 192;
pub const maximum_array_elements: usize = 1024;
/// Mutable records retain descriptors and typed fields for one run.
pub const maximum_records: usize = 128;
pub const maximum_record_fields: usize = 1024;

#[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
pub const maximum_setup_state_bytes: usize = 4096;

/// A single authorized setup service request for this running edition.
#[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
pub struct setup_state_request {
    edition_identity: [u8; 32],
}

#[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
impl setup_state_request {
    pub const fn edition_identity(&self) -> [u8; 32] {
        self.edition_identity
    }

    pub const fn sequence(&self) -> usize {
        1
    }
}

#[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
pub trait setup_state_provider {
    /// Return the full snapshot, including a zero-length snapshot, or None
    /// when the launch's state is absent.
    fn read(
        &mut self,
        request: setup_state_request,
        destination: &mut [u8],
    ) -> Result<Option<usize>, super::service_error>;
}

/// The provider distinguishes rejected work from possible publication.
#[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum setup_commit_error {
    refused,
    outcome_unknown,
}

/// Effects for one scoped setup completion. The caller provisions the object.
#[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
pub trait setup_completion_provider: setup_state_provider {
    /// Return signed milliseconds since the Unix epoch.
    fn read_wall_clock(
        &mut self,
        request: setup_state_request,
    ) -> Result<i64, super::service_error>;

    /// Acknowledge after the full replacement is durable. Report an uncertain
    /// outcome when publication may have happened without durable confirmation.
    fn commit(
        &mut self,
        request: setup_state_request,
        bytes: &[u8],
    ) -> Result<(), setup_commit_error>;
}

/// Preference reads and renderer replies use independent fixed size bounds.
#[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
pub const maximum_preference_state_bytes: usize = if cfg!(feature = "native_renderer_baseline") {
    anomalous_native_runtime::renderer_bridge::maximum_baseline_body_bytes
} else {
    4096
};
#[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
pub const maximum_preference_output_bytes: usize = 512;
/// Per-execution instruction ceiling for the read-only conversation query.
#[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
pub const maximum_conversation_steps: usize = 4096;
/// Maximum complete reply from a version-3 conversation query.
#[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
pub const maximum_conversation_output_bytes: usize =
    anomalous_native_runtime::renderer_bridge::maximum_extended_body_bytes;

#[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
pub struct preference_state_request {
    edition_identity: [u8; 32],
    preference: preference_kind,
}

#[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
impl preference_state_request {
    pub const fn edition_identity(&self) -> [u8; 32] {
        self.edition_identity
    }

    pub const fn preference(&self) -> preference_kind {
        self.preference
    }

    pub const fn sequence(&self) -> usize {
        1
    }
}

#[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
pub trait preference_state_provider {
    /// Return a complete present snapshot (including length zero) or absence.
    fn read(
        &mut self,
        request: preference_state_request,
        destination: &mut [u8],
    ) -> Result<Option<usize>, super::service_error>;
}

/// Program-owned scalar allocation descriptors are charged for a full run.
#[cfg(not(target_os = "none"))]
pub const maximum_memory_allocations: usize = 128;
/// Shared cumulative logical cells for owned i64 and raw u8 buffers.
#[cfg(not(target_os = "none"))]
pub const maximum_memory_cells: usize = 1024;
/// Cumulative positive delay an edition can request through its time provider.
#[cfg(not(target_os = "none"))]
pub const maximum_sleep_milliseconds: i64 = 1_000;

/// A function-table identity and its validated canonical signature. Never an
/// address or a name derived from text; values remain private to one run.
#[derive(Clone, Copy)]
struct function_handle {
    target: usize,
    signature: u8,
}

#[derive(Clone, Copy)]
enum value<'a> {
    integer(i64),
    boolean(bool),
    byte(u8),
    /// Finite binary64 bits; no runtime floating-point arithmetic.
    float(u64),
    text(&'a str),
    computed_text(text_span),
    array(array_handle),
    function(function_handle),
    record(record_handle),
    enumeration(enum_value<'a>),
    #[cfg(not(target_os = "none"))]
    memory(memory::handle),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct limits {
    pub instructions: usize,
    /// Includes the main frame. Zero refuses before any instruction executes.
    pub frames: usize,
    pub output_bytes: usize,
}

impl Default for limits {
    fn default() -> Self {
        Self {
            instructions: maximum_steps,
            frames: maximum_frames,
            output_bytes: maximum_output_bytes,
        }
    }
}

pub(crate) struct services<'a, S> {
    pub(crate) sink: &'a mut S,
    #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
    conversation_inputs: Option<[&'a [u8]; 2]>,
    #[cfg(not(target_os = "none"))]
    clock: Option<&'a mut dyn monotonic_clock>,
    #[cfg(not(target_os = "none"))]
    time: Option<&'a mut dyn time_provider>,
    #[cfg(not(target_os = "none"))]
    entropy: Option<&'a mut dyn entropy_provider>,
    #[cfg(not(target_os = "none"))]
    file: Option<file::scoped_provider<'a>>,
    #[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
    setup_state: Option<&'a mut dyn setup_state_provider>,
    #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
    setup_completion: Option<&'a mut dyn setup_completion_provider>,
    #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
    preference_state: Option<&'a mut dyn preference_state_provider>,
    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    extended_preference_arrays: bool,
    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    preference_output_limit: usize,
}

impl<'a, S> services<'a, S> {
    pub(crate) fn console(sink: &'a mut S) -> Self {
        Self {
            sink,
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
            conversation_inputs: None,
            #[cfg(not(target_os = "none"))]
            clock: None,
            #[cfg(not(target_os = "none"))]
            time: None,
            #[cfg(not(target_os = "none"))]
            entropy: None,
            #[cfg(not(target_os = "none"))]
            file: None,
            #[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
            setup_state: None,
            #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
            setup_completion: None,
            #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
            preference_state: None,
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            extended_preference_arrays: false,
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            preference_output_limit: maximum_preference_output_bytes,
        }
    }

    #[cfg(not(target_os = "none"))]
    pub(crate) fn clock(sink: &'a mut S, clock: &'a mut impl monotonic_clock) -> Self {
        Self {
            clock: Some(clock),
            ..Self::console(sink)
        }
    }

    #[cfg(not(target_os = "none"))]
    pub(crate) fn time(sink: &'a mut S, time: &'a mut impl time_provider) -> Self {
        Self {
            time: Some(time),
            ..Self::console(sink)
        }
    }

    #[cfg(not(target_os = "none"))]
    pub(crate) fn entropy(sink: &'a mut S, entropy: &'a mut impl entropy_provider) -> Self {
        Self {
            entropy: Some(entropy),
            ..Self::console(sink)
        }
    }

    #[cfg(not(target_os = "none"))]
    pub(crate) fn file(
        sink: &'a mut S,
        scope: file_scope<'a>,
        file: &'a mut impl file_provider,
    ) -> Self {
        Self {
            file: Some((scope, file)),
            ..Self::console(sink)
        }
    }
}

/// One hidden result allocation and continuation for an ordered scalar map.
#[cfg(not(target_os = "none"))]
#[derive(Clone, Copy)]
struct map_state {
    source: array_handle,
    result: array_handle,
    index: i64,
    length: i64,
    worker: usize,
    caller_frames: usize,
}

#[derive(Clone, Copy)]
struct frame<'a> {
    function: usize,
    floor: usize,
    resume: usize,
    locals: [Option<value<'a>>; maximum_locals],
    #[cfg(not(target_os = "none"))]
    faults: fault::frame_state,
    #[cfg(not(target_os = "none"))]
    memory: memory::frame_state,
}

impl frame<'_> {
    const fn empty() -> Self {
        Self {
            function: 0,
            floor: 0,
            resume: 0,
            locals: [None; maximum_locals],
            #[cfg(not(target_os = "none"))]
            faults: fault::frame_state::new(),
            #[cfg(not(target_os = "none"))]
            memory: memory::frame_state::new(),
        }
    }
}

/// No allocation or Rust recursion is used during execution. This storage is
/// not a qualified native stack layout; a future embedding must place and
/// measure it explicitly. The witness/edition lifetime bounds all borrowed text.
pub struct execution_workspace<'a> {
    frames: [frame<'a>; maximum_frames],
    frame_count: usize,
    #[cfg(not(target_os = "none"))]
    pending_fault: Option<fault::payload>,
    #[cfg(not(target_os = "none"))]
    mapping: Option<map_state>,
    values: [value<'a>; maximum_values],
    depth: usize,
    pc: usize,
    stats: statistics,
    line: usize,
    text: text_arena,
    #[cfg(any(not(target_os = "none"), feature = "native_setup"))]
    nildata: nildata::workspace,
    #[cfg(not(target_os = "none"))]
    memory: memory::arena,
    arrays: array_arena<'a>,
    records: record_arena<'a>,
    globals: [Option<i64>; maximum_global_slots],
}

impl Default for execution_workspace<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> execution_workspace<'a> {
    pub const fn new() -> Self {
        Self {
            frames: [frame::empty(); maximum_frames],
            frame_count: 0,
            #[cfg(not(target_os = "none"))]
            pending_fault: None,
            #[cfg(not(target_os = "none"))]
            mapping: None,
            values: [value::integer(0); maximum_values],
            depth: 0,
            pc: 0,
            stats: statistics {
                instructions: 0,
                console_calls: 0,
                output_bytes: 0,
            },
            line: 0,
            text: text_arena::new(),
            #[cfg(any(not(target_os = "none"), feature = "native_setup"))]
            nildata: nildata::workspace::new(),
            #[cfg(not(target_os = "none"))]
            memory: memory::arena::new(),
            arrays: array_arena::new(),
            records: record_arena::new(),
            globals: [None; maximum_global_slots],
        }
    }

    fn clear(&mut self) {
        self.frames.fill(frame::empty());
        self.values.fill(value::integer(0));
        self.frame_count = 0;
        #[cfg(not(target_os = "none"))]
        {
            self.pending_fault = None;
            self.mapping = None;
        }
        self.depth = 0;
        self.pc = 0;
        self.stats = statistics::default();
        self.line = 0;
        self.text.clear();
        #[cfg(any(not(target_os = "none"), feature = "native_setup"))]
        self.nildata.clear();
        #[cfg(not(target_os = "none"))]
        self.memory.clear();
        self.arrays.clear();
        self.records.clear();
        self.globals.fill(None);
    }

    fn current(&self) -> Result<&frame<'a>, error> {
        self.frames
            .get(
                self.frame_count
                    .checked_sub(1)
                    .ok_or(error::invalid_state)?,
            )
            .ok_or(error::invalid_state)
    }

    fn current_mut(&mut self) -> Result<&mut frame<'a>, error> {
        self.frames
            .get_mut(
                self.frame_count
                    .checked_sub(1)
                    .ok_or(error::invalid_state)?,
            )
            .ok_or(error::invalid_state)
    }

    fn push(&mut self, item: value<'a>) -> Result<(), error> {
        *self.values.get_mut(self.depth).ok_or(error::stack_limit)? = item;
        self.depth += 1;
        Ok(())
    }

    fn operand_floor(&self) -> Result<usize, error> {
        let frame = self.current()?;
        #[cfg(not(target_os = "none"))]
        if let Some(region) = frame.faults.top() {
            return Ok(region.height);
        }
        Ok(frame.floor)
    }

    fn pop(&mut self) -> Result<value<'a>, error> {
        if self.depth <= self.operand_floor()? {
            return Err(error::invalid_state);
        }
        self.depth -= 1;
        let item = self.values[self.depth];
        self.values[self.depth] = value::integer(0);
        Ok(item)
    }

    fn array_literal_start(&self, count: usize) -> Result<usize, error> {
        let start = self.depth.checked_sub(count).ok_or(error::invalid_state)?;
        if start < self.operand_floor()? {
            return Err(error::invalid_state);
        }
        if start >= maximum_values {
            return Err(error::stack_limit);
        }
        Ok(start)
    }

    fn finish_array_literal(&mut self, start: usize, handle: array_handle) -> Result<(), error> {
        self.values[start..self.depth].fill(value::integer(0));
        self.depth = start;
        self.push(value::array(handle))
    }

    fn integer(&mut self) -> Result<i64, error> {
        match self.pop()? {
            value::integer(number) => Ok(number),
            _ => Err(error::invalid_state),
        }
    }

    fn condition(&mut self) -> Result<bool, error> {
        match self.pop()? {
            value::integer(number) => Ok(number != 0),
            value::boolean(flag) => Ok(flag),
            _ => Err(error::invalid_state),
        }
    }

    #[cfg(not(target_os = "none"))]
    fn owned_pointer(&mut self) -> Result<memory::handle, error> {
        let value::memory(pointer) = self.pop()? else {
            return Err(error::invalid_state);
        };
        let state = &self.current()?.memory;
        if state.owner_local.is_none() || state.owned.is_none_or(|base| !pointer.aliases(base)) {
            return Err(error::invalid_state);
        }
        Ok(pointer)
    }

    #[cfg(not(target_os = "none"))]
    fn release_memory(&mut self, index: usize, base: memory::handle) -> Result<(), error> {
        let frame = self.frames[..self.frame_count]
            .get_mut(index)
            .ok_or(error::invalid_state)?;
        let aliases = |item: value<'a>| matches!(item, value::memory(other) if other.aliases(base));
        if self.values[..self.depth].iter().copied().any(aliases) {
            return Err(error::invalid_state);
        }
        self.memory.release(base)?;
        for local in &mut frame.locals {
            if local.is_some_and(aliases) {
                *local = None;
            }
        }
        Ok(())
    }

    #[cfg(not(target_os = "none"))]
    fn retire_owned_scope(&mut self, index: usize) -> Result<(), error> {
        let state = self.frames[..self.frame_count]
            .get(index)
            .ok_or(error::invalid_state)?
            .memory;
        if state.scope.is_none() || state.owned.is_some() != state.owner_local.is_some() {
            return Err(error::invalid_state);
        }
        if let Some(base) = state.owned {
            self.release_memory(index, base)?;
        }
        let state = &mut self.frames[index].memory;
        state.scope = None;
        state.owned = None;
        state.owner_local = None;
        Ok(())
    }

    fn enum_operand(&self) -> Result<enum_value<'a>, error> {
        if self.depth <= self.operand_floor()? {
            return Err(error::invalid_state);
        }
        let value::enumeration(item) = self.values[self.depth - 1] else {
            return Err(error::invalid_state);
        };
        Ok(item)
    }

    fn unwrap_enum(
        &mut self,
        program: &program<'a>,
        layout: u8,
        payload: Option<kind>,
    ) -> Result<(), error> {
        // Check the exact extraction shape before consuming an operand.
        let payload = self.enum_operand()?.unwrap(program, layout, payload)?;
        self.pop()?;
        if let Some(item) = payload {
            self.push(item)?;
        }
        Ok(())
    }

    fn call(
        &mut self,
        program: &program<'a>,
        function: usize,
        resume: usize,
        budget: limits,
        receiver: Option<(usize, record_handle)>,
    ) -> Result<(), error> {
        let callee = program
            .functions()
            .get(function)
            .ok_or(error::invalid_state)?;
        let count = callee.parameter_kinds().len();
        let floor = self.depth.checked_sub(count).ok_or(error::invalid_state)?;
        if self.frame_count > 0 && floor < self.operand_floor()? {
            return Err(error::invalid_state);
        }
        if self.frame_count >= budget.frames {
            return Err(error::frame_limit);
        }
        let receiver = match receiver {
            Some((slot, handle)) if slot == floor && count > 0 => Some(value::record(handle)),
            Some(_) => return Err(error::invalid_state),
            None => None,
        };
        for (index, (item, expected)) in self.values[floor..self.depth]
            .iter()
            .zip(callee.parameter_kinds())
            .enumerate()
        {
            let argument = if index == 0 {
                receiver.unwrap_or(*item)
            } else {
                *item
            };
            if value_kind(argument) != *expected {
                return Err(error::invalid_state);
            }
        }
        // The program's reversed STORE_LOCAL prologue consumes the arguments.
        // A virtual call gives it a receiver viewed as the selected implementation.
        if let Some(receiver) = receiver {
            self.values[floor] = receiver;
        }
        self.frames[self.frame_count] = frame {
            function,
            floor,
            resume,
            ..frame::empty()
        };
        self.frame_count += 1;
        self.pc = callee.start;
        Ok(())
    }

    #[cfg(not(target_os = "none"))]
    fn dispatch_map_element(
        &mut self,
        program: &program<'a>,
        map: map_state,
        resume: usize,
        budget: limits,
    ) -> Result<(), error> {
        self.push(self.arrays.get(map.source, map.index)?)?;
        self.call(program, map.worker, resume, budget, None)?;
        self.mapping = Some(map);
        Ok(())
    }

    #[cfg(not(target_os = "none"))]
    fn propagate_fault(&mut self) -> Result<(), error> {
        let payload = self.pending_fault.ok_or(error::invalid_state)?;
        let Some((index, region)) = self.frames[..self.frame_count]
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, frame)| frame.faults.top().map(|region| (index, region)))
        else {
            // Rethrowing still reports the source of the original raise.
            self.line = payload.line;
            return Err(error::unhandled_fault);
        };
        let target = &self.frames[index];
        if !(target.floor..=self.depth).contains(&region.height)
            || region
                .owned_scope
                .is_some_and(|scope| target.memory.scope != Some(scope))
            || self.frames[..self.frame_count]
                .iter()
                .any(|frame| frame.memory.raw.is_some())
        {
            return Err(error::invalid_state);
        }
        // Drop the transient operand suffix before revoking its allocations.
        // Release still checks every operand in the retained prefix.
        self.values[region.height..self.depth].fill(value::integer(0));
        self.depth = region.height;
        for retired in (index + 1..self.frame_count).rev() {
            if self.frames[retired].memory.scope.is_some() {
                self.retire_owned_scope(retired)?;
            }
        }
        if region.owned_scope.is_none() && self.frames[index].memory.scope.is_some() {
            self.retire_owned_scope(index)?;
        }
        self.frames[index].faults.unwind(region)?;
        self.frames[index + 1..self.frame_count].fill(frame::empty());
        self.frame_count = index + 1;
        self.pc = region.landing;
        Ok(())
    }

    fn run(
        &mut self,
        program: &program<'a>,
        identity: [u8; 32],
        granted: u64,
        budget: limits,
        services: services<'_, impl console_sink>,
    ) -> Result<i64, error> {
        let step_limit = maximum_steps;
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
        let step_limit = if services.conversation_inputs.is_some() {
            self.nildata.enable_conversation_save();
            self.records.enable_conversation_save();
            self.arrays.enable_conversation_save();
            maximum_conversation_save_steps
        } else {
            step_limit
        };
        if budget.instructions > step_limit
            || budget.frames > maximum_frames
            || budget.output_bytes > maximum_output_bytes
        {
            return Err(error::invalid_limits);
        }
        #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
        let sidebar = granted & authority::sidebar_state_read != 0;
        // Enforce profile bounds even when the caller chooses a generic entry.
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
        let conversation = granted & authority::conversation_state_read != 0;
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
        if conversation {
            if granted != (authority::console_write | authority::conversation_state_read) {
                return Err(error::authority);
            }
            if budget.instructions > maximum_conversation_steps
                || budget.output_bytes > services.preference_output_limit
            {
                return Err(error::invalid_limits);
            }
            // No generic entry may emit anything before encountering the
            // first scoped read or supply an unrelated provider in its place.
            if services.preference_state.is_none() {
                return Err(error::service);
            }
        }
        #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
        let bounded_preference_output = granted & authority::desktop_state_read != 0;
        #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
        let bounded_preference_output = bounded_preference_output || sidebar;
        #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
        if bounded_preference_output && budget.output_bytes > services.preference_output_limit {
            return Err(error::invalid_limits);
        }
        #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
        if services.extended_preference_arrays {
            self.arrays.use_preference_capacity();
        }
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
        let mut inputs = services.conversation_inputs.into_iter().flatten();
        #[cfg(feature = "native_renderer_baseline")]
        let renderer_output = services.conversation_inputs.is_some()
            || (conversation
                && services.preference_output_limit
                    == anomalous_native_runtime::renderer_bridge::maximum_baseline_body_bytes);
        #[cfg(feature = "native_renderer_baseline")]
        if renderer_output {
            self.text.enable_renderer_capacity();
        }
        self.call(program, program.main(), 0, budget, None)?;
        let services {
            sink,
            #[cfg(not(target_os = "none"))]
            mut clock,
            #[cfg(not(target_os = "none"))]
            mut time,
            #[cfg(not(target_os = "none"))]
            entropy,
            #[cfg(not(target_os = "none"))]
            file,
            #[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
            mut setup_state,
            #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
            mut setup_completion,
            #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
            mut preference_state,
            ..
        } = services;
        #[cfg(not(target_os = "none"))]
        let (mut clock_reads, mut last_clock_sample) = (0, None);
        #[cfg(not(target_os = "none"))]
        let (mut time_requests, mut slept_milliseconds) = (0, 0);
        #[cfg(not(target_os = "none"))]
        let mut entropy = entropy::draws::new(entropy, identity);
        #[cfg(not(target_os = "none"))]
        let mut file = file::requests::new(file, identity);
        #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
        let (mut setup_read_attempted, mut setup_clock_attempted, mut setup_commit_attempted) =
            (false, false, false);
        #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
        let mut appearance_default_initialized = false;
        #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
        let mut desktop_default_initialized = false;
        #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
        let mut sidebar_default_initialized = false;
        loop {
            let current = self.current()?;
            let function = program
                .functions()
                .get(current.function)
                .ok_or(error::invalid_state)?;
            if self.pc < function.start || self.pc >= function.end {
                return Err(error::invalid_state);
            }
            let instruction = program
                .instructions()
                .get(self.pc)
                .ok_or(error::invalid_state)?;
            self.line = instruction.line;
            if self.stats.instructions == budget.instructions {
                return Err(error::instruction_limit);
            }
            self.stats.instructions += 1;
            #[cfg(not(target_os = "none"))]
            if self.pending_fault.is_some()
                && !matches!(
                    instruction.operation,
                    operation::label | operation::fault_save(_)
                )
            {
                return Err(error::invalid_state);
            }
            let next = self.pc + 1;
            match instruction.operation {
                operation::integer(number) => self.push(value::integer(number))?,
                #[cfg(any(
                    not(target_os = "none"),
                    feature = "native_setup_completion",
                    feature = "native_desktop_preferences"
                ))]
                operation::boolean_literal(flag) => self.push(value::boolean(flag))?,
                operation::float(bits) => self.push(value::float(bits))?,
                operation::scalar_cast(target) => {
                    let item = self.pop()?;
                    self.push(typed_scalar::cast(item, target)?)?;
                }
                operation::text(index) => {
                    let text = program
                        .constants()
                        .get(index)
                        .ok_or(error::invalid_state)?
                        .escaped;
                    self.push(value::text(text))?;
                }
                operation::function(target) => {
                    let callee = program
                        .functions()
                        .get(target)
                        .ok_or(error::invalid_state)?;
                    self.push(value::function(function_handle {
                        target,
                        signature: callee.signature(),
                    }))?;
                }
                operation::concat => {
                    let right = self.pop()?;
                    let left = self.pop()?;
                    let span = self.text.concatenate(left, right)?;
                    self.push(value::computed_text(span))?;
                }
                operation::integer_text => {
                    let number = self.integer()?;
                    let span = self.text.integer(number)?;
                    self.push(value::computed_text(span))?;
                }
                #[cfg(not(target_os = "none"))]
                operation::boolean_text => {
                    let value::boolean(flag) = self.pop()? else {
                        return Err(error::invalid_state);
                    };
                    let span = self.text.integer(i64::from(flag))?;
                    self.push(value::computed_text(span))?;
                }
                operation::text_byte_at => {
                    let index = self.integer()?;
                    let item = self.pop()?;
                    self.push(value::integer(self.text.byte_at(item, index)?))?;
                }
                operation::text_from_byte => {
                    let number = self.integer()?;
                    let span = self.text.byte(number)?;
                    self.push(value::computed_text(span))?;
                }
                #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                operation::desktop_char_code => {
                    let item = self.pop()?;
                    self.push(value::integer(self.text.desktop_char_code(item)?))?;
                }
                #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                operation::desktop_char_from_code => {
                    let number = self.integer()?;
                    let span = self.text.desktop_char_from_code(number)?;
                    self.push(value::computed_text(span))?;
                }
                #[cfg(not(target_os = "none"))]
                operation::convert_i32_to_char => {
                    let number = self.integer()?;
                    let span = self.text.scalar(number)?;
                    self.push(value::computed_text(span))?;
                }
                operation::text_byte_length => {
                    let item = self.pop()?;
                    let length =
                        i64::try_from(self.text.length(item)?).map_err(|_| error::text_limit)?;
                    self.push(value::integer(length))?;
                }
                operation::text_substring => {
                    let length = self.integer()?;
                    let start = self.integer()?;
                    let item = self.pop()?;
                    let span = self.text.substring(item, start, length)?;
                    self.push(value::computed_text(span))?;
                }
                operation::global_load(index) => {
                    let number = self
                        .globals
                        .get(..program.global_names().len())
                        .and_then(|slots| slots.get(index))
                        .ok_or(error::invalid_state)?
                        .ok_or(error::global_uninitialized)?;
                    self.push(value::integer(number))?;
                }
                operation::global_store(index) => {
                    let number = self.integer()?;
                    #[cfg(not(target_os = "none"))]
                    if program.global_is_i32(index) && i32::try_from(number).is_err() {
                        return Err(error::scalar_conversion);
                    }
                    *self
                        .globals
                        .get_mut(..program.global_names().len())
                        .and_then(|slots| slots.get_mut(index))
                        .ok_or(error::invalid_state)? = Some(number);
                }
                operation::enum_new { layout, variant } => {
                    let declaration = program
                        .enum_layouts()
                        .get(usize::from(layout))
                        .and_then(|layout| layout.variants().get(usize::from(variant)))
                        .ok_or(error::invalid_state)?;
                    let payload = if declaration.payload_kind.is_some() {
                        Some(self.pop()?)
                    } else {
                        None
                    };
                    self.push(value::enumeration(enum_value::new(
                        program, layout, variant, payload,
                    )?))?;
                }
                operation::enum_is { layout, variant } => {
                    let matches = self.enum_operand()?.matches(program, layout, variant)?;
                    self.pop()?;
                    self.push(value::integer(i64::from(matches)))?;
                }
                operation::enum_unwrap { layout, payload } => {
                    self.unwrap_enum(program, layout, payload.then_some(kind::integer))?
                }
                operation::enum_unwrap_typed { layout, payload } => {
                    self.unwrap_enum(program, layout, payload)?
                }
                #[cfg(not(target_os = "none"))]
                operation::enum_unwrap_integer_payload { layout, narrow } => {
                    let payload = self
                        .enum_operand()?
                        .unwrap_integer(program, layout, narrow)?;
                    self.pop()?;
                    self.push(payload)?;
                }
                operation::convert_try_to_i64 { layout } => {
                    #[cfg(all(target_os = "none", not(feature = "native_desktop_preferences")))]
                    {
                        let _ = layout;
                        return Err(error::invalid_state);
                    }
                    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                    {
                        let item = self.pop()?;
                        // Admission proves the ordered Result<i64,text> layout.
                        let (variant, payload) = match self.text.try_to_i64(item)? {
                            Ok(number) => (0, value::integer(number)),
                            Err(message) => (1, value::text(message)),
                        };
                        self.push(value::enumeration(enum_value::new(
                            program,
                            layout,
                            variant,
                            Some(payload),
                        )?))?;
                    }
                }
                #[cfg(not(target_os = "none"))]
                operation::entropy { form, layout } => {
                    if granted & authority::entropy_read == 0 {
                        return Err(error::authority);
                    }
                    let argument = self.integer()?;
                    let (variant, payload) = entropy.request(form, argument, &mut self.text)?;
                    self.push(value::enumeration(enum_value::new(
                        program,
                        layout,
                        variant,
                        Some(payload),
                    )?))?;
                }
                #[cfg(not(target_os = "none"))]
                operation::file_time { form, layout } => {
                    if granted & authority::file_time == 0 {
                        return Err(error::authority);
                    }
                    let contents = if form == file_time_form::write_text {
                        Some(self.pop()?)
                    } else {
                        None
                    };
                    let path = self.pop()?;
                    let (variant, payload) = file.request(form, path, contents, &mut self.text)?;
                    self.push(value::enumeration(enum_value::new(
                        program,
                        layout,
                        variant,
                        Some(payload),
                    )?))?;
                }
                #[cfg(not(target_os = "none"))]
                operation::monotonic_clock_read => {
                    if granted & authority::monotonic_clock_read == 0 {
                        return Err(error::authority);
                    }
                    if self.depth == maximum_values {
                        return Err(error::stack_limit);
                    }
                    let provider = clock.as_deref_mut().ok_or(error::service)?;
                    // At most one read is attempted per dispatched instruction.
                    clock_reads += 1;
                    let sample = provider
                        .read(clock_request {
                            edition_identity: identity,
                            sequence: clock_reads,
                        })
                        .map_err(|_| error::service)?;
                    if last_clock_sample.is_some_and(|last| sample < last) {
                        return Err(error::service);
                    }
                    last_clock_sample = Some(sample);
                    self.push(value::integer(sample))?;
                }
                #[cfg(not(target_os = "none"))]
                operation::wall_clock_read => {
                    if granted & authority::wall_clock_read == 0 {
                        return Err(error::authority);
                    }
                    if self.depth == maximum_values {
                        return Err(error::stack_limit);
                    }
                    let provider = time.as_deref_mut().ok_or(error::service)?;
                    time_requests += 1;
                    let sample = provider
                        .read_wall_clock(clock_request {
                            edition_identity: identity,
                            sequence: time_requests,
                        })
                        .map_err(|_| error::service)?;
                    self.push(value::integer(sample))?;
                }
                #[cfg(not(target_os = "none"))]
                operation::sleep => {
                    if granted & authority::sleep == 0 {
                        return Err(error::authority);
                    }
                    let milliseconds = self.integer()?;
                    if milliseconds > 0 {
                        if milliseconds > maximum_sleep_milliseconds - slept_milliseconds {
                            return Err(error::sleep_limit);
                        }
                        let provider = time.as_deref_mut().ok_or(error::service)?;
                        time_requests += 1;
                        provider
                            .sleep(sleep_request {
                                edition_identity: identity,
                                sequence: time_requests,
                                milliseconds,
                            })
                            .map_err(|_| error::service)?;
                        slept_milliseconds += milliseconds;
                    }
                }
                operation::record_new(layout) => {
                    if self.depth == maximum_values {
                        return Err(error::stack_limit);
                    }
                    let handle = self.records.allocate(program, layout)?;
                    self.push(value::record(handle))?;
                }
                operation::class_upcast(view) => {
                    let slot = self.depth.checked_sub(1).ok_or(error::invalid_state)?;
                    if slot < self.operand_floor()? {
                        return Err(error::invalid_state);
                    }
                    let value::record(handle) = self.values[slot] else {
                        return Err(error::invalid_state);
                    };
                    self.values[slot] = value::record(self.records.upcast(program, handle, view)?);
                }
                operation::record_get(field) => {
                    if self.depth <= self.operand_floor()? {
                        return Err(error::invalid_state);
                    }
                    let value::record(handle) = self.values[self.depth - 1] else {
                        return Err(error::invalid_state);
                    };
                    let item = self.records.get(program, handle, field)?;
                    self.pop()?;
                    self.push(item)?;
                }
                operation::record_set(field) => {
                    let item = self.pop()?;
                    if self.depth <= self.operand_floor()? {
                        return Err(error::invalid_state);
                    }
                    let value::record(handle) = self.values[self.depth - 1] else {
                        return Err(error::invalid_state);
                    };
                    self.records.set(program, handle, field, item)?;
                }
                operation::array_literal { count, element } => {
                    let start = self.array_literal_start(count)?;
                    let handle = self
                        .arrays
                        .allocate(&self.values[start..self.depth], element)?;
                    self.finish_array_literal(start, handle)?;
                }
                #[cfg(not(target_os = "none"))]
                operation::array_new_i32(count) => {
                    let start = self.array_literal_start(count)?;
                    let handle = self.arrays.allocate_i32(&self.values[start..self.depth])?;
                    self.finish_array_literal(start, handle)?;
                }
                #[cfg(not(target_os = "none"))]
                operation::parallel_map(worker) => {
                    if self.mapping.is_some() {
                        return Err(error::invalid_state);
                    }
                    let callee = program
                        .functions()
                        .get(worker)
                        .ok_or(error::invalid_state)?;
                    if callee.parameter_kinds() != [kind::integer]
                        || callee.return_kind != Some(kind::integer)
                    {
                        return Err(error::invalid_state);
                    }
                    let value::array(source) = self.pop()? else {
                        return Err(error::invalid_state);
                    };
                    let (result, length) = self.arrays.stage_integer_map(source)?;
                    if length == 0 {
                        self.push(value::array(result))?;
                    } else {
                        let map = map_state {
                            source,
                            result,
                            index: 0,
                            length,
                            worker,
                            caller_frames: self.frame_count,
                        };
                        self.dispatch_map_element(program, map, next, budget)?;
                        continue;
                    }
                }
                operation::nildata_request {
                    boolean,
                    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                    desktop,
                    #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
                    completion,
                } => {
                    #[cfg(all(target_os = "none", not(feature = "native_setup")))]
                    {
                        let _ = boolean;
                        return Err(error::invalid_state);
                    }
                    #[cfg(any(not(target_os = "none"), feature = "native_setup"))]
                    {
                        let index = self.integer()?;
                        let argument = self.pop()?;
                        let source = self.pop()?;
                        let operation = self.pop()?;
                        let arguments = nildata::arguments {
                            operation,
                            source,
                            argument,
                            index,
                            boolean,
                            #[cfg(any(
                                not(target_os = "none"),
                                feature = "native_desktop_preferences"
                            ))]
                            desktop,
                            #[cfg(any(
                                not(target_os = "none"),
                                feature = "native_sidebar_preferences"
                            ))]
                            sidebar,
                            #[cfg(any(
                                not(target_os = "none"),
                                feature = "native_conversation_preferences"
                            ))]
                            conversation,
                        };
                        let handle = self.nildata.request(
                            arguments,
                            &mut self.text,
                            &mut self.arrays,
                            #[cfg(any(
                                not(target_os = "none"),
                                feature = "native_setup_completion"
                            ))]
                            completion,
                        )?;
                        self.push(value::array(handle))?;
                    }
                }
                #[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
                operation::setup_state_read { layout } => {
                    if granted & authority::setup_state_read == 0 {
                        return Err(error::authority);
                    }
                    if self.depth == maximum_values {
                        return Err(error::stack_limit);
                    }
                    // Consume the configured provider before dispatch so a
                    // second call cannot produce another effect in this task.
                    #[cfg(all(target_os = "none", not(feature = "native_setup_completion")))]
                    let snapshot = {
                        let provider = setup_state.take().ok_or(error::service)?;
                        read_setup_state(provider, identity, &mut self.text)?
                    };
                    #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
                    let snapshot = if let Some(provider) = setup_state.take() {
                        read_setup_state(provider, identity, &mut self.text)
                    } else {
                        let provider = setup_completion
                            .as_deref_mut()
                            .filter(|_| !setup_read_attempted)
                            .ok_or(error::service)?;
                        setup_read_attempted = true;
                        read_setup_state(provider, identity, &mut self.text)
                    }?;
                    let payload = snapshot.map(value::computed_text);
                    let name = if payload.is_some() { "Some" } else { "None" };
                    self.push(setup_variant(program, layout, name, payload)?)?;
                }
                #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
                operation::preference_read { layout, preference } => {
                    if granted & preference.required_service() == 0 {
                        return Err(error::authority);
                    }
                    if self.depth == maximum_values {
                        return Err(error::stack_limit);
                    }
                    let provider = preference_state.take().ok_or(error::service)?;
                    let snapshot = read_preference_state(
                        provider,
                        preference_state_request {
                            edition_identity: identity,
                            preference,
                        },
                        &mut self.text,
                    )?;
                    let payload = snapshot.map(value::computed_text);
                    let name = if payload.is_some() { "Some" } else { "None" };
                    self.push(setup_variant(program, layout, name, payload)?)?;
                }
                #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
                operation::initialize_appearance_default => {
                    if !matches!(self.pop()?, value::text(_)) {
                        return Err(error::invalid_state);
                    }
                    appearance_default_initialized = true;
                }
                #[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
                operation::load_appearance_default(index) => {
                    if !appearance_default_initialized {
                        return Err(error::global_uninitialized);
                    }
                    let text = program
                        .constants()
                        .get(index)
                        .ok_or(error::invalid_state)?
                        .escaped;
                    self.push(value::text(text))?;
                }
                #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                operation::initialize_desktop_default => {
                    if !matches!(self.pop()?, value::text(_)) {
                        return Err(error::invalid_state);
                    }
                    desktop_default_initialized = true;
                }
                #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                operation::load_desktop_default(index) => {
                    if !desktop_default_initialized {
                        return Err(error::global_uninitialized);
                    }
                    let text = program
                        .constants()
                        .get(index)
                        .ok_or(error::invalid_state)?
                        .escaped;
                    self.push(value::text(text))?;
                }
                #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
                operation::initialize_sidebar_default => {
                    if !matches!(self.pop()?, value::text(_)) {
                        return Err(error::invalid_state);
                    }
                    sidebar_default_initialized = true;
                }
                #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
                operation::load_sidebar_default(index) => {
                    if !sidebar_default_initialized {
                        return Err(error::global_uninitialized);
                    }
                    let text = program
                        .constants()
                        .get(index)
                        .ok_or(error::invalid_state)?
                        .escaped;
                    self.push(value::text(text))?;
                }
                #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
                operation::setup_clock_read => {
                    if granted & authority::wall_clock_read == 0 {
                        return Err(error::authority);
                    }
                    if self.depth == maximum_values {
                        return Err(error::stack_limit);
                    }
                    let provider = setup_completion
                        .as_deref_mut()
                        .filter(|_| !setup_clock_attempted)
                        .ok_or(error::service)?;
                    setup_clock_attempted = true;
                    let sample = provider
                        .read_wall_clock(setup_state_request {
                            edition_identity: identity,
                        })
                        .map_err(|_| error::service)?;
                    self.push(value::integer(sample))?;
                }
                #[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
                operation::setup_state_write { layout } => {
                    if granted & authority::setup_state_write == 0 {
                        return Err(error::authority);
                    }
                    let provider = setup_completion
                        .as_deref_mut()
                        .filter(|_| !setup_commit_attempted)
                        .ok_or(error::service)?;
                    let contents = self.pop()?;
                    setup_commit_attempted = true;
                    let (name, payload) =
                        match commit_setup_state(provider, identity, contents, &self.text)? {
                            Ok(()) => ("Ok", value::boolean(true)),
                            Err(setup_commit_error::refused) => {
                                ("Error", value::text("setup state write refused"))
                            }
                            Err(setup_commit_error::outcome_unknown) => {
                                return Err(error::setup_commit_unknown);
                            }
                        };
                    self.push(setup_variant(program, layout, name, Some(payload))?)?;
                }
                operation::array_len => {
                    let value::array(handle) = self.pop()? else {
                        return Err(error::invalid_state);
                    };
                    self.push(value::integer(self.arrays.length(handle)?))?;
                }
                operation::array_get => {
                    let index = self.integer()?;
                    let item = match self.pop()? {
                        value::array(handle) => self.arrays.get(handle, index)?,
                        #[cfg(not(target_os = "none"))]
                        value::memory(handle) if self.current()?.memory.raw == Some(handle) => {
                            value::integer(self.memory.read_byte(handle, index)?)
                        }
                        _ => return Err(error::invalid_state),
                    };
                    self.push(item)?;
                }
                operation::array_set => {
                    let item = self.pop()?;
                    let index = self.integer()?;
                    match (self.pop()?, item) {
                        (value::array(handle), value::integer(number)) => {
                            self.arrays.set(handle, index, number)?;
                        }
                        #[cfg(not(target_os = "none"))]
                        (value::memory(handle), value::byte(byte))
                            if self.current()?.memory.raw == Some(handle) =>
                        {
                            self.memory.write_byte(handle, index, byte)?;
                        }
                        _ => return Err(error::invalid_state),
                    }
                }
                #[cfg(not(target_os = "none"))]
                operation::array_set_record => {
                    let item = self.pop()?;
                    let index = self.integer()?;
                    let (value::array(handle), value::record(item)) = (self.pop()?, item) else {
                        return Err(error::invalid_state);
                    };
                    self.records.validate_exact(program, item, item.view())?;
                    self.arrays.set_record(handle, index, item)?;
                }
                op @ (operation::array_push
                | operation::array_push_text
                | operation::array_push_text_or_record) => {
                    let item = self.pop()?;
                    let value::array(handle) = self.pop()? else {
                        return Err(error::invalid_state);
                    };
                    let element = match (op, handle.kind()) {
                        (operation::array_push, kind::array_integer) => kind::integer,
                        (
                            operation::array_push_text | operation::array_push_text_or_record,
                            kind::array_text,
                        ) => kind::text,
                        (operation::array_push_text_or_record, kind::array_record(layout)) => {
                            kind::record(layout)
                        }
                        _ => return Err(error::invalid_state),
                    };
                    self.arrays.append(handle, item, element)?;
                }
                operation::buffer_alloc => {
                    let count = self.integer()?;
                    let handle = self.arrays.allocate_buffer(count)?;
                    self.push(value::array(handle))?;
                }
                operation::buffer_free => match self.pop()? {
                    value::array(handle) => self.arrays.release(handle)?,
                    #[cfg(not(target_os = "none"))]
                    value::memory(handle) if self.current()?.memory.raw == Some(handle) => {
                        self.release_memory(self.frame_count - 1, handle)?;
                        self.current_mut()?.memory.raw = None;
                    }
                    _ => return Err(error::invalid_state),
                },
                #[cfg(not(target_os = "none"))]
                operation::byte_buffer_alloc => {
                    if self.current()?.memory.raw.is_some() {
                        return Err(error::invalid_state);
                    }
                    let count = self.integer()?;
                    let handle = self
                        .memory
                        .allocate(count, memory::storage_kind::byte_buffer)?;
                    self.current_mut()?.memory.raw = Some(handle);
                    self.push(value::memory(handle))?;
                }
                #[cfg(not(target_os = "none"))]
                operation::own_enter(scope) => {
                    if usize::from(scope) != self.pc || self.current()?.memory.scope.is_some() {
                        return Err(error::invalid_state);
                    }
                    self.current_mut()?.memory.scope = Some(scope);
                }
                #[cfg(not(target_os = "none"))]
                operation::own_leave => {
                    let frame = self.current()?;
                    let scope = frame.memory.scope.ok_or(error::invalid_state)?;
                    if frame.faults.retains_scope(scope) {
                        return Err(error::invalid_state);
                    }
                    self.retire_owned_scope(self.frame_count - 1)?;
                }
                #[cfg(not(target_os = "none"))]
                operation::own_alloc | operation::own_alloc_byte => {
                    let state = self.current()?.memory;
                    if state.scope.is_none() || state.owned.is_some() {
                        return Err(error::invalid_state);
                    }
                    let count = self.integer()?;
                    let storage = if matches!(instruction.operation, operation::own_alloc_byte) {
                        memory::storage_kind::owned_byte
                    } else {
                        memory::storage_kind::owned_integer
                    };
                    let handle = self.memory.allocate(count, storage)?;
                    self.current_mut()?.memory.owned = Some(handle);
                    self.push(value::memory(handle))?;
                }
                #[cfg(not(target_os = "none"))]
                operation::own_bind(local) => {
                    let frame = self.current_mut()?;
                    let Some(value::memory(base)) = frame.locals.get(local).and_then(|item| *item)
                    else {
                        return Err(error::invalid_state);
                    };
                    if frame.memory.owned != Some(base) || frame.memory.owner_local.is_some() {
                        return Err(error::invalid_state);
                    }
                    frame.memory.owner_local = Some(local);
                }
                #[cfg(not(target_os = "none"))]
                operation::own_move(local) => {
                    if self.depth == maximum_values {
                        return Err(error::stack_limit);
                    }
                    let frame = self.current_mut()?;
                    let base = frame.memory.owned.ok_or(error::invalid_state)?;
                    let source = frame.locals.get_mut(local).ok_or(error::invalid_state)?;
                    if frame.memory.owner_local != Some(local)
                        || !matches!(*source, Some(value::memory(handle)) if handle == base)
                    {
                        return Err(error::invalid_state);
                    }
                    *source = None;
                    frame.memory.owner_local = None;
                    self.push(value::memory(base))?;
                }
                #[cfg(not(target_os = "none"))]
                operation::pointer_add => {
                    let delta = self.integer()?;
                    let pointer = self.owned_pointer()?;
                    self.push(value::memory(self.memory.pointer_add(pointer, delta)?))?;
                }
                #[cfg(not(target_os = "none"))]
                operation::pointer_read => {
                    let pointer = self.owned_pointer()?;
                    self.push(value::integer(self.memory.read_pointer(pointer)?))?;
                }
                #[cfg(not(target_os = "none"))]
                operation::pointer_write => {
                    let item = self.pop()?;
                    let pointer = self.owned_pointer()?;
                    self.memory.write_pointer(pointer, item)?;
                }
                #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                operation::desktop_truth_load(index) => {
                    // A nested short-circuit expression can join a comparison
                    // result and a Boolean literal before the next logical store.
                    let flag = match self.current()?.locals.get(index).copied().flatten() {
                        Some(value::boolean(flag)) => flag,
                        Some(value::integer(number)) => number != 0,
                        _ => return Err(error::invalid_state),
                    };
                    self.push(value::boolean(flag))?;
                }
                operation::load(index) => {
                    let item = self
                        .current()?
                        .locals
                        .get(index)
                        .and_then(|item| *item)
                        .ok_or(error::invalid_state)?;
                    self.push(item)?;
                }
                #[cfg(not(target_os = "none"))]
                operation::reference_local(index) => {
                    let Some(value::record(handle)) =
                        self.current()?.locals.get(index).and_then(|item| *item)
                    else {
                        return Err(error::invalid_state);
                    };
                    self.records
                        .validate_exact(program, handle, handle.view())?;
                    self.push(value::record(handle))?;
                }
                operation::store(index) => {
                    let item = self.pop()?;
                    let frame = self.current_mut()?;
                    #[cfg(not(target_os = "none"))]
                    if frame.memory.owner_local == Some(index) {
                        return Err(error::invalid_state);
                    }
                    *frame.locals.get_mut(index).ok_or(error::invalid_state)? = Some(item);
                }
                operation::cast(width) => {
                    let value = narrow(self.integer()?, width)?;
                    self.push(value::integer(value))?;
                }
                operation::negate(width) => {
                    let value = narrow(self.integer()?, width)?;
                    self.push(value::integer(narrow(value.wrapping_neg(), width)?))?;
                }
                operation::binary { opcode, width } => {
                    let right = self.integer()?;
                    let left = self.integer()?;
                    self.push(value::integer(binary(opcode, width, left, right)?))?;
                }
                #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
                operation::conversation_input => {
                    let bytes = inputs.next().ok_or(error::service)?;
                    let span = self.text.copy_bytes(bytes)?;
                    self.push(value::computed_text(span))?;
                }
                #[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
                operation::less_than_boolean => {
                    let right = self.integer()?;
                    let left = self.integer()?;
                    self.push(value::boolean(left < right))?;
                }
                operation::compare(opcode) => {
                    let right = self.integer()?;
                    let left = self.integer()?;
                    let result = match opcode {
                        "CMP_EQ" => left == right,
                        "CMP_NE" => left != right,
                        "CMP_LT" => left < right,
                        "CMP_LE" => left <= right,
                        "CMP_GT" => left > right,
                        "CMP_GE" => left >= right,
                        _ => return Err(error::invalid_state),
                    };
                    self.push(value::integer(i64::from(result)))?;
                }
                #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
                operation::desktop_text_order(opcode) => {
                    let right = self.pop()?;
                    let left = self.pop()?;
                    let order = self.text.desktop_order(left, right)?;
                    let result = match opcode {
                        "CMP_LT" => order.is_lt(),
                        "CMP_LE" => order.is_le(),
                        "CMP_GT" => order.is_gt(),
                        "CMP_GE" => order.is_ge(),
                        _ => return Err(error::invalid_state),
                    };
                    self.push(value::integer(i64::from(result)))?;
                }
                operation::text_equal | operation::text_not_equal => {
                    let right = self.pop()?;
                    let left = self.pop()?;
                    let equal = self.text.equal(left, right)?;
                    let result = equal == matches!(instruction.operation, operation::text_equal);
                    self.push(value::integer(i64::from(result)))?;
                }
                operation::not => {
                    let condition = self.condition()?;
                    self.push(value::integer(i64::from(!condition)))?;
                }
                operation::pop => {
                    self.pop()?;
                }
                operation::nop | operation::label => {}
                #[cfg(not(target_os = "none"))]
                operation::fault_enter { region, landing } => {
                    if landing <= function.start
                        || landing >= function.end
                        || !matches!(program.instructions()[landing].operation, operation::label)
                    {
                        return Err(error::invalid_state);
                    }
                    let height = self.depth;
                    let frame = self.current_mut()?;
                    if frame.memory.raw.is_some() {
                        return Err(error::invalid_state);
                    }
                    frame
                        .faults
                        .enter(region, landing, height, frame.memory.scope)?;
                }
                #[cfg(not(target_os = "none"))]
                operation::fault_leave(region) => self.current_mut()?.faults.leave(region)?,
                #[cfg(not(target_os = "none"))]
                operation::fault_raise(layout) => {
                    let value::record(record) = self.pop()? else {
                        return Err(error::invalid_state);
                    };
                    self.records.validate_exact(program, record, layout)?;
                    self.pending_fault = Some(fault::payload {
                        record,
                        line: self.line,
                    });
                    self.propagate_fault()?;
                    continue;
                }
                #[cfg(not(target_os = "none"))]
                operation::fault_save(slot) => {
                    let payload = self.pending_fault.ok_or(error::invalid_state)?;
                    self.current_mut()?.faults.save(slot, payload)?;
                    self.pending_fault = None;
                }
                #[cfg(not(target_os = "none"))]
                operation::fault_match { slot, layout } => {
                    let payload = self.current()?.faults.saved(slot)?;
                    self.push(value::integer(i64::from(payload.record.view() == layout)))?;
                }
                #[cfg(not(target_os = "none"))]
                operation::fault_bind { slot, layout } => {
                    let payload = self.current()?.faults.saved(slot)?;
                    if payload.record.view() != layout {
                        return Err(error::invalid_state);
                    }
                    self.push(value::record(payload.record))?;
                }
                #[cfg(not(target_os = "none"))]
                operation::fault_drop(slot) => {
                    self.current_mut()?.faults.take(slot)?;
                }
                #[cfg(not(target_os = "none"))]
                operation::fault_resume(slot) | operation::fault_rethrow(slot) => {
                    let faults = &mut self.current_mut()?.faults;
                    let payload = if matches!(instruction.operation, operation::fault_resume(_)) {
                        faults.take(slot)?
                    } else {
                        faults.saved(slot)?
                    };
                    self.pending_fault = Some(payload);
                    self.propagate_fault()?;
                    continue;
                }
                operation::jump(target) => {
                    self.pc = target;
                    continue;
                }
                operation::branch { target, nonzero } => {
                    if self.condition()? == nonzero {
                        self.pc = target;
                        continue;
                    }
                }
                operation::call_local { local, arguments } => {
                    let Some(value::function(handle)) =
                        self.current()?.locals.get(local).and_then(|item| *item)
                    else {
                        return Err(error::invalid_state);
                    };
                    let callee = program
                        .functions()
                        .get(handle.target)
                        .ok_or(error::invalid_state)?;
                    if callee.signature() != handle.signature
                        || callee.parameter_kinds().len() != arguments
                    {
                        return Err(error::invalid_state);
                    }
                    // Read the caller-local target before changing frames. The
                    // common call path checks operand kinds, floor and limits.
                    self.call(program, handle.target, next, budget, None)?;
                    continue;
                }
                operation::method_call {
                    static_layout,
                    slot,
                    arguments,
                } => {
                    let receiver_slot = self
                        .depth
                        .checked_sub(arguments)
                        .ok_or(error::invalid_state)?;
                    if receiver_slot < self.operand_floor()? || receiver_slot >= self.depth {
                        return Err(error::invalid_state);
                    }
                    let value::record(handle) = self.values[receiver_slot] else {
                        return Err(error::invalid_state);
                    };
                    let (target, receiver) =
                        self.records
                            .resolve_method(program, handle, static_layout, slot)?;
                    self.call(
                        program,
                        target,
                        next,
                        budget,
                        Some((receiver_slot, receiver)),
                    )?;
                    continue;
                }
                operation::call(target) => {
                    self.call(program, target, next, budget, None)?;
                    continue;
                }
                operation::generated_fallthrough => {
                    #[cfg(not(target_os = "none"))]
                    if !self.current()?.faults.idle() || !self.current()?.memory.idle() {
                        return Err(error::invalid_state);
                    }
                    return Err(error::generated_fallthrough);
                }
                operation::program_panic => {
                    if value_kind(self.pop()?) != kind::text {
                        return Err(error::invalid_state);
                    }
                    // Report the fault without publishing the program's message.
                    return Err(error::program_panic);
                }
                operation::console { newline } | operation::builtin_console { newline } => {
                    let item = self.pop()?;
                    let builtin =
                        matches!(instruction.operation, operation::builtin_console { .. });
                    match item {
                        value::float(bits) if builtin => {
                            let decimal = float_console::format(bits)?;
                            publish_decoded_console(
                                decimal.bytes(),
                                newline,
                                identity,
                                granted,
                                budget.output_bytes,
                                &mut self.stats,
                                sink,
                            )?;
                        }
                        value::boolean(flag) if builtin => publish_decoded_console(
                            if flag { b"1" } else { b"0" },
                            newline,
                            identity,
                            granted,
                            budget.output_bytes,
                            &mut self.stats,
                            sink,
                        )?,
                        value::boolean(_)
                        | value::byte(_)
                        | value::float(_)
                        | value::array(_)
                        | value::function(_)
                        | value::record(_)
                        | value::enumeration(_) => {
                            return Err(error::invalid_state);
                        }
                        #[cfg(not(target_os = "none"))]
                        value::memory(_) => return Err(error::invalid_state),
                        #[cfg(feature = "native_renderer_baseline")]
                        value::computed_text(span) if renderer_output && !newline => {
                            super::publish_renderer_output(
                                self.text.bytes(span)?,
                                identity,
                                granted,
                                budget.output_bytes,
                                &mut self.stats,
                                sink,
                            )?;
                        }
                        value::computed_text(span) => publish_decoded_console(
                            self.text.bytes(span)?,
                            newline,
                            identity,
                            granted,
                            budget.output_bytes,
                            &mut self.stats,
                            sink,
                        )?,
                        value::integer(number) => publish_console(
                            super::value::integer(number),
                            newline,
                            identity,
                            granted,
                            budget.output_bytes,
                            &mut self.stats,
                            sink,
                        )?,
                        value::text(escaped) => publish_console(
                            super::value::text(escaped),
                            newline,
                            identity,
                            granted,
                            budget.output_bytes,
                            &mut self.stats,
                            sink,
                        )?,
                    }
                }
                operation::ret => {
                    let frame = self.current()?;
                    #[cfg(not(target_os = "none"))]
                    if !frame.faults.idle() || !frame.memory.idle() {
                        return Err(error::invalid_state);
                    }
                    let function = program
                        .functions()
                        .get(frame.function)
                        .ok_or(error::invalid_state)?;
                    let count = usize::from(function.return_kind.is_some());
                    if self.depth.checked_sub(frame.floor) != Some(count) {
                        return Err(error::invalid_state);
                    }
                    if let Some(expected) = function.return_kind
                        && value_kind(self.values[frame.floor]) != expected
                    {
                        return Err(error::invalid_state);
                    }
                    if self.frame_count == 1 {
                        return match (count, self.values[frame.floor]) {
                            (1, value::integer(result)) => Ok(result),
                            _ => Err(error::invalid_state),
                        };
                    }
                    let resume = frame.resume;
                    #[cfg(not(target_os = "none"))]
                    let mapped = if self
                        .mapping
                        .is_some_and(|map| self.frame_count == map.caller_frames + 1)
                    {
                        Some(self.integer()?)
                    } else {
                        None
                    };
                    self.frame_count -= 1;
                    self.frames[self.frame_count] = frame::empty();
                    #[cfg(not(target_os = "none"))]
                    if let Some(number) = mapped {
                        let mut map = self.mapping.take().ok_or(error::invalid_state)?;
                        self.arrays.set(map.result, map.index, number)?;
                        map.index += 1;
                        if map.index == map.length {
                            self.push(value::array(map.result))?;
                        } else {
                            self.dispatch_map_element(program, map, resume, budget)?;
                            continue;
                        }
                    }
                    self.pc = resume;
                    continue;
                }
            }
            self.pc = next;
        }
    }
}

fn value_kind(value: value<'_>) -> kind {
    match value {
        value::integer(_) => kind::integer,
        value::boolean(_) => kind::boolean,
        value::byte(_) => kind::byte,
        value::float(_) => kind::float,
        value::text(_) | value::computed_text(_) => kind::text,
        value::array(handle) => handle.kind(),
        value::function(handle) => kind::function(handle.signature),
        value::record(handle) => kind::record(handle.view()),
        value::enumeration(item) => kind::enumeration(item.layout()),
        #[cfg(not(target_os = "none"))]
        value::memory(handle) => handle.kind(),
    }
}

/// Execute only a validated control-flow witness.
/// A reached clock read returns a service refusal through this entry.
/// A valid entropy draw reports the NIL source-unavailable error.
/// A file request reports the NIL provider-unavailable error.
/// Every outcome clears the internal frame/value storage. Earlier acknowledged
/// sink effects remain committed, and failed requests stop dispatch.
pub fn execute<'a>(
    admitted: &admitted_program<'a, '_>,
    budget: limits,
    workspace: &mut execution_workspace<'a>,
    sink: &mut impl console_sink,
) -> execution {
    execute_checked(
        admitted.program(),
        admitted.identity(),
        admitted.granted_services(),
        budget,
        workspace,
        services::console(sink),
    )
}

/// Execute an admitted host witness with a supplied monotonic clock. The
/// provider is consulted only on a reached, authorized clock instruction.
#[cfg(not(target_os = "none"))]
pub fn execute_with_clock<'a>(
    admitted: &admitted_program<'a, '_>,
    budget: limits,
    workspace: &mut execution_workspace<'a>,
    sink: &mut impl console_sink,
    clock: &mut impl monotonic_clock,
) -> execution {
    execute_checked(
        admitted.program(),
        admitted.identity(),
        admitted.granted_services(),
        budget,
        workspace,
        services::clock(sink, clock),
    )
}

/// Execute an admitted host witness with supplied wall-clock and sleep effects.
#[cfg(not(target_os = "none"))]
pub fn execute_with_time<'a>(
    admitted: &admitted_program<'a, '_>,
    budget: limits,
    workspace: &mut execution_workspace<'a>,
    sink: &mut impl console_sink,
    time: &mut impl time_provider,
) -> execution {
    execute_checked(
        admitted.program(),
        admitted.identity(),
        admitted.granted_services(),
        budget,
        workspace,
        services::time(sink, time),
    )
}

/// Execute an admitted host witness with an explicit source of entropy.
#[cfg(not(target_os = "none"))]
pub fn execute_with_entropy<'a>(
    admitted: &admitted_program<'a, '_>,
    budget: limits,
    workspace: &mut execution_workspace<'a>,
    sink: &mut impl console_sink,
    entropy: &mut impl entropy_provider,
) -> execution {
    execute_checked(
        admitted.program(),
        admitted.identity(),
        admitted.granted_services(),
        budget,
        workspace,
        services::entropy(sink, entropy),
    )
}

/// Execute an admitted host witness with its caller-scoped file provider.
#[cfg(not(target_os = "none"))]
pub fn execute_with_file<'a>(
    admitted: &admitted_program<'a, '_>,
    budget: limits,
    workspace: &mut execution_workspace<'a>,
    sink: &mut impl console_sink,
    scope: file_scope<'_>,
    file: &mut impl file_provider,
) -> execution {
    execute_checked(
        admitted.program(),
        admitted.identity(),
        admitted.granted_services(),
        budget,
        workspace,
        services::file(sink, scope, file),
    )
}

/// Execute a validated witness with an explicit setup snapshot provider.
#[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
pub fn execute_with_setup_state<'a>(
    admitted: &admitted_program<'a, '_>,
    budget: limits,
    workspace: &mut execution_workspace<'a>,
    sink: &mut impl console_sink,
    provider: &mut impl setup_state_provider,
) -> execution {
    execute_checked(
        admitted.program(),
        admitted.identity(),
        admitted.granted_services(),
        budget,
        workspace,
        services {
            setup_state: Some(provider),
            ..services::console(sink)
        },
    )
}

/// Execute a validated completion edition with its scoped providers.
#[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
pub fn execute_with_setup_completion<'a>(
    admitted: &admitted_program<'a, '_>,
    budget: limits,
    workspace: &mut execution_workspace<'a>,
    sink: &mut impl console_sink,
    provider: &mut impl setup_completion_provider,
) -> execution {
    execute_checked(
        admitted.program(),
        admitted.identity(),
        admitted.granted_services(),
        budget,
        workspace,
        services {
            setup_completion: Some(provider),
            ..services::console(sink)
        },
    )
}

/// Execute an extended desktop, sidebar or conversation query.
/// Conversation reads retain the ordinary array capacity.
#[cfg(any(
    not(target_os = "none"),
    feature = "native_sidebar_preferences",
    feature = "native_conversation_preferences"
))]
pub fn execute_with_extended_preference_state<'a>(
    admitted: &admitted_program<'a, '_>,
    budget: limits,
    workspace: &mut execution_workspace<'a>,
    sink: &mut impl console_sink,
    provider: &mut impl preference_state_provider,
) -> execution {
    let extended_preference_arrays = match admitted.profile() {
        #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
        preference_response::desktop::derivation_profile
        | preference_response::sidebar::derivation_profile => true,
        #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
        preference_response::conversation::derivation_profile => false,
        _ => {
            return execution {
                outcome: Err(error::authority),
                statistics: statistics::default(),
                edition_identity: admitted.identity(),
                line: 0,
            };
        }
    };
    execute_checked(
        admitted.program(),
        admitted.identity(),
        admitted.granted_services(),
        budget,
        workspace,
        services {
            preference_state: Some(provider),
            extended_preference_arrays,
            preference_output_limit:
                anomalous_native_runtime::renderer_bridge::maximum_extended_body_bytes,
            ..services::console(sink)
        },
    )
}

/// Reconcile two caller-owned UTF-8 documents with the pinned Matrix edition.
/// No ambient input or publication service is available. Exit 0 yields a
/// candidate document, exit 42 a diagnostic. Only the caller may commit.
#[cfg(any(not(target_os = "none"), feature = "native_conversation_save"))]
pub fn execute_conversation_save<'a>(
    admitted: &admitted_program<'a, '_>,
    budget: limits,
    workspace: &mut execution_workspace<'a>,
    sink: &mut impl console_sink,
    current: Option<&[u8]>,
    patch: &[u8],
) -> execution {
    let failure = |reason| execution {
        outcome: Err(reason),
        statistics: statistics::default(),
        edition_identity: admitted.identity(),
        line: 0,
    };
    if admitted.profile() != preference_response::conversation_save::derivation_profile
        || admitted.granted_services() != authority::console_write
    {
        return failure(error::authority);
    }
    if current.is_some_and(|data| data.is_empty() || data.len() > maximum_conversation_save_bytes)
        || patch.len() > maximum_conversation_save_patch_bytes
        || budget.output_bytes > maximum_conversation_save_bytes
    {
        return failure(error::invalid_limits);
    }
    let inputs = [current.unwrap_or_default(), patch];
    if inputs
        .iter()
        .any(|bytes| bytes.contains(&0) || core::str::from_utf8(bytes).is_err())
    {
        return failure(error::service);
    }
    execute_checked(
        admitted.program(),
        admitted.identity(),
        admitted.granted_services(),
        budget,
        workspace,
        services {
            conversation_inputs: Some(inputs),
            ..services::console(sink)
        },
    )
}

/// Execute the profile-60 reader with the negotiated reply capacity. The
/// provider may return a reconciled proposal. NIL has no storage write grant.
#[cfg(feature = "native_renderer_persistence")]
pub fn execute_with_persistence_state<'a>(
    admitted: &admitted_program<'a, '_>,
    budget: limits,
    workspace: &mut execution_workspace<'a>,
    sink: &mut impl console_sink,
    provider: &mut impl preference_state_provider,
) -> execution {
    if admitted.profile() != preference_response::conversation::derivation_profile {
        return execution {
            outcome: Err(error::authority),
            statistics: statistics::default(),
            edition_identity: admitted.identity(),
            line: 0,
        };
    }
    execute_checked(
        admitted.program(),
        admitted.identity(),
        admitted.granted_services(),
        budget,
        workspace,
        services {
            preference_state: Some(provider),
            preference_output_limit: anomalous_native_runtime::renderer_bridge::selected_body_bytes,
            ..services::console(sink)
        },
    )
}

/// Execute an admitted read-only renderer preference query with its object
/// provider and its own output bound.
#[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
pub fn execute_with_preference_state<'a>(
    admitted: &admitted_program<'a, '_>,
    budget: limits,
    workspace: &mut execution_workspace<'a>,
    sink: &mut impl console_sink,
    provider: &mut impl preference_state_provider,
) -> execution {
    let accepted = admitted.profile() == preference_response::appearance::derivation_profile;
    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    let extended_preference_arrays =
        admitted.profile() == preference_response::desktop::derivation_profile;
    #[cfg(any(not(target_os = "none"), feature = "native_sidebar_preferences"))]
    let extended_preference_arrays = extended_preference_arrays
        || admitted.profile() == preference_response::sidebar::derivation_profile;
    #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
    let accepted = accepted || extended_preference_arrays;
    if !accepted {
        return execution {
            outcome: Err(error::authority),
            statistics: statistics::default(),
            edition_identity: admitted.identity(),
            line: 0,
        };
    }
    if budget.output_bytes > maximum_preference_output_bytes {
        return execution {
            outcome: Err(error::invalid_limits),
            statistics: statistics::default(),
            edition_identity: admitted.identity(),
            line: 0,
        };
    }
    execute_checked(
        admitted.program(),
        admitted.identity(),
        admitted.granted_services(),
        budget,
        workspace,
        services {
            preference_state: Some(provider),
            #[cfg(any(not(target_os = "none"), feature = "native_desktop_preferences"))]
            extended_preference_arrays,
            ..services::console(sink)
        },
    )
}

#[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
fn setup_variant<'a>(
    program: &program<'a>,
    layout: u8,
    name: &str,
    payload: Option<value<'a>>,
) -> Result<value<'a>, error> {
    let variant = program
        .enum_layouts()
        .get(usize::from(layout))
        .and_then(|item| item.variants().iter().position(|item| item.name == name))
        .ok_or(error::invalid_state)? as u8;
    enum_value::new(program, layout, variant, payload).map(value::enumeration)
}

#[cfg(any(not(target_os = "none"), feature = "native_setup_completion"))]
fn commit_setup_state(
    provider: &mut dyn setup_completion_provider,
    edition_identity: [u8; 32],
    contents: value<'_>,
    text: &text_arena,
) -> Result<Result<(), setup_commit_error>, error> {
    let length = text.length(contents)?;
    if length > maximum_setup_state_bytes {
        return Ok(Err(setup_commit_error::refused));
    }
    let mut scratch = [0; maximum_setup_state_bytes];
    let bytes = match contents {
        value::computed_text(span) => text.bytes(span)?,
        value::text(literal) => {
            let mut cursor = 0;
            super::decode_text(literal, |part| {
                let end = cursor + part.len();
                scratch
                    .get_mut(cursor..end)
                    .ok_or(error::invalid_state)?
                    .copy_from_slice(part);
                cursor = end;
                Ok(())
            })?;
            if cursor != length {
                return Err(error::invalid_state);
            }
            &scratch[..length]
        }
        _ => return Err(error::invalid_state),
    };
    Ok(provider.commit(setup_state_request { edition_identity }, bytes))
}

#[cfg(any(not(target_os = "none"), feature = "native_setup_state"))]
fn read_setup_state(
    provider: &mut dyn setup_state_provider,
    edition_identity: [u8; 32],
    text: &mut text_arena,
) -> Result<Option<text_span>, error> {
    let mut bytes = [0; maximum_setup_state_bytes];
    let length = provider
        .read(setup_state_request { edition_identity }, &mut bytes)
        .map_err(|_| error::service)?;
    length
        .map(|length| {
            let raw = bytes.get(..length).ok_or(error::service)?;
            // NIL's file adapter preserves bytes. The consuming JSON parser
            // owns encoding validation and its typed malformed-state result.
            text.copy_bytes(raw)
        })
        .transpose()
}

#[cfg(any(not(target_os = "none"), feature = "native_renderer_preferences"))]
fn read_preference_state(
    provider: &mut dyn preference_state_provider,
    request: preference_state_request,
    text: &mut text_arena,
) -> Result<Option<text_span>, error> {
    #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
    let conversation = request.preference() == preference_kind::conversation;
    let mut bytes = [0; maximum_preference_state_bytes];
    let length = provider
        .read(request, &mut bytes)
        .map_err(|_| error::service)?;
    length
        .map(|length| {
            let raw = bytes.get(..length).ok_or(error::service)?;
            #[cfg(any(not(target_os = "none"), feature = "native_conversation_preferences"))]
            if conversation && core::str::from_utf8(raw).is_err() {
                return Err(error::service);
            }
            text.copy_bytes(raw)
        })
        .transpose()
}

// Public entry points require their own unforgeable witness. Keep this
// plan-taking implementation private to the crate: a plan is not admission.
pub(crate) fn execute_checked<'a>(
    program: &program<'a>,
    identity: [u8; 32],
    granted: u64,
    budget: limits,
    workspace: &mut execution_workspace<'a>,
    services: services<'_, impl console_sink>,
) -> execution {
    workspace.clear();
    let outcome = workspace.run(program, identity, granted, budget, services);
    let result = execution {
        outcome,
        statistics: workspace.stats,
        edition_identity: identity,
        line: workspace.line,
    };
    workspace.clear();
    result
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod scalar_tests;

#[cfg(all(test, feature = "host_conformance"))]
mod conformance_tests;

#[cfg(test)]
mod text_tests;

#[cfg(test)]
mod array_tests;

#[cfg(test)]
mod callable_tests;

#[cfg(test)]
mod record_tests;

#[cfg(test)]
mod global_tests;

#[cfg(test)]
mod enum_tests;

#[cfg(test)]
mod source_debug_tests;

#[cfg(test)]
mod typed_scalar_tests;

#[cfg(test)]
mod nested_record_tests;

#[cfg(test)]
mod boolean_control_tests;
