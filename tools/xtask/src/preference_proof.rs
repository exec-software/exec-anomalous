//! Shared host oracle for read-only preference queries. Expected responses
//! stay outside the provider, which supplies only the requested snapshot.
use super::*;
use anomalous_program_executor::{
    console_request, console_sink, error as execution_error,
    flow::{
        self, execution_workspace, limits, preference_state_provider, preference_state_request,
    },
    service_error,
};
use anomalous_program_flow::{admitted_program, preference_kind};
use std::cell::Cell;

mod freestanding;
pub(super) use freestanding::probe;

pub(super) fn ensure(condition: bool, message: impl Into<String>) -> Result<(), String> {
    if !condition {
        return Err(message.into());
    }
    Ok(())
}

struct snapshot<'a> {
    preference: preference_kind,
    identity: [u8; 32],
    reads: &'a Cell<usize>,
    contents: Result<Option<&'a [u8]>, service_error>,
}

impl preference_state_provider for snapshot<'_> {
    fn read(
        &mut self,
        request: preference_state_request,
        destination: &mut [u8],
    ) -> Result<Option<usize>, service_error> {
        self.reads.set(self.reads.get() + 1);
        if self.reads.get() != 1
            || request.edition_identity() != self.identity
            || request.preference() != self.preference
            || request.sequence() != 1
            || destination.len() != flow::maximum_preference_state_bytes
        {
            return Err(service_error::refused);
        }
        let Some(bytes) = self.contents? else {
            return Ok(None);
        };
        destination
            .get_mut(..bytes.len())
            .ok_or(service_error::refused)?
            .copy_from_slice(bytes);
        Ok(Some(bytes.len()))
    }
}

struct reply<'a> {
    identity: [u8; 32],
    reads: &'a Cell<usize>,
    writes: usize,
    capacity: usize,
    bytes: Vec<u8>,
}

impl console_sink for reply<'_> {
    fn write(&mut self, request: console_request<'_>) -> Result<(), service_error> {
        self.writes += 1;
        if self.reads.get() != 1
            || self.writes != 1
            || request.sequence() != 1
            || request.edition_identity() != self.identity
            || request.bytes().is_empty()
            || request.bytes().len() > self.capacity
        {
            return Err(service_error::refused);
        }
        self.bytes.extend_from_slice(request.bytes());
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub(super) enum expected<'a> {
    response(&'a [u8]),
    rejected(i64),
    /// The sink acknowledged a staged reply before the final return failed.
    exhausted_after_write(&'a [u8]),
    stopped(execution_error),
}

impl expected<'_> {
    pub(super) fn bytes(&self) -> &[u8] {
        match self {
            Self::response(bytes) => bytes,
            Self::rejected(_) | Self::stopped(_) | Self::exhausted_after_write(_) => &[],
        }
    }

    fn outcome(self) -> Result<i64, execution_error> {
        match self {
            Self::response(_) => Ok(0),
            Self::rejected(code) => Ok(code),
            Self::exhausted_after_write(_) => Err(execution_error::instruction_limit),
            Self::stopped(error) => Err(error),
        }
    }
}

pub(super) struct case<'a> {
    pub(super) name: &'static str,
    pub(super) contents: Result<Option<&'a [u8]>, service_error>,
    pub(super) budget: limits,
    pub(super) expected: expected<'a>,
    pub(super) reads: usize,
}

impl case<'_> {
    pub(super) fn verify<'a>(
        &self,
        preference: preference_kind,
        admitted: &admitted_program<'a, '_>,
        workspace: &mut execution_workspace<'a>,
    ) -> Result<anomalous_program_executor::execution, String> {
        self.verify_entry(preference, admitted, workspace, false)
    }

    pub(super) fn verify_extended<'a>(
        &self,
        preference: preference_kind,
        admitted: &admitted_program<'a, '_>,
        workspace: &mut execution_workspace<'a>,
    ) -> Result<anomalous_program_executor::execution, String> {
        self.verify_entry(preference, admitted, workspace, true)
    }

    fn verify_entry<'a>(
        &self,
        preference: preference_kind,
        admitted: &admitted_program<'a, '_>,
        workspace: &mut execution_workspace<'a>,
        extended: bool,
    ) -> Result<anomalous_program_executor::execution, String> {
        let identity = admitted.identity();
        let reads = Cell::new(0);
        let mut provider = snapshot {
            preference,
            identity,
            reads: &reads,
            contents: self.contents,
        };
        let mut sink = reply {
            identity,
            reads: &reads,
            writes: 0,
            capacity: if extended {
                anomalous_native_runtime::renderer_bridge::maximum_extended_body_bytes
            } else {
                flow::maximum_preference_output_bytes
            },
            bytes: Vec::new(),
        };
        let execute = if extended {
            flow::execute_with_extended_preference_state
        } else {
            flow::execute_with_preference_state
        };
        let result = execute(admitted, self.budget, workspace, &mut sink, &mut provider);
        let (writes, staged): (usize, &[u8]) = match self.expected {
            expected::response(bytes) | expected::exhausted_after_write(bytes) => (1, bytes),
            _ => (0, &[]),
        };
        let steps = result.statistics.instructions;
        let accounted = match self.expected {
            expected::stopped(execution_error::invalid_limits | execution_error::authority) => {
                steps == 0
            }
            expected::stopped(execution_error::instruction_limit)
            | expected::exhausted_after_write(_) => steps == self.budget.instructions,
            _ => steps != 0 && steps <= self.budget.instructions,
        };
        ensure(
            accounted
                && result.outcome == self.expected.outcome()
                && result.edition_identity == identity
                && reads.get() == self.reads
                && sink.writes == writes
                && result.statistics.console_calls == writes
                && result.statistics.output_bytes == staged.len()
                && sink.bytes == staged,
            format!(
                "{preference:?} {} failed with {:?} on line {} after {} steps, {} reads, {} writes and {} bytes",
                self.name,
                result.outcome,
                result.line,
                result.statistics.instructions,
                reads.get(),
                sink.writes,
                sink.bytes.len()
            ),
        )?;
        println!(
            "{preference:?} {} matched, outcome={:?}, instructions={}, reads={}, output_bytes={}",
            self.name,
            result.outcome,
            result.statistics.instructions,
            reads.get(),
            self.expected.bytes().len()
        );
        Ok(result)
    }
}

/// Verify that a console-only caller cannot bypass the preference limits
/// or supply a snapshot through a different service.
pub(super) fn check_console_only<'a>(
    admitted: &admitted_program<'a, '_>,
    workspace: &mut execution_workspace<'a>,
    budget: limits,
) -> Result<(), String> {
    let reads = Cell::new(0);
    let mut sink = reply {
        identity: admitted.identity(),
        reads: &reads,
        writes: 0,
        capacity: flow::maximum_preference_output_bytes,
        bytes: Vec::new(),
    };
    let generic = flow::execute(admitted, limits::default(), workspace, &mut sink);
    ensure(
        generic.outcome == Err(execution_error::invalid_limits)
            && generic.statistics.instructions == 0
            && sink.writes == 0,
        "generic execution accepted an oversized preference budget",
    )?;
    let unscoped = flow::execute(admitted, budget, workspace, &mut sink);
    ensure(
        unscoped.outcome == Err(execution_error::service)
            && unscoped.statistics.output_bytes == 0
            && sink.writes == 0,
        "generic execution did not stop at the missing preference provider",
    )
}

pub(super) fn run_proof(
    name: &'static str,
    fixture_variable: &str,
    prove: impl FnOnce(&Path) -> Result<(), String> + Send + 'static,
) -> Result<(), String> {
    let directory = env::var_os(fixture_variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_dir())
        .ok_or_else(|| {
            format!(
                "set {fixture_variable} to the absolute directory of the pinned {name} fixtures"
            )
        })?;
    thread::Builder::new()
        .name(format!("{name}-preferences-proof"))
        .stack_size(16 * 1024 * 1024)
        .spawn(move || prove(&directory))
        .map_err(|error| format!("start {name} preferences proof: {error}"))?
        .join()
        .map_err(|_| format!("{name} preferences proof panicked"))?
}
