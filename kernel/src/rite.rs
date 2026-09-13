#![cfg_attr(not(test), allow(dead_code))]

//! Architecture-neutral admission for the first supervised-vessel rites.
//!
//! This module validates only an already-copied ABI prefix. It never receives a
//! user pointer and never copies or interprets payload bytes. An architecture
//! gate must recover the calling task identity from kernel state before entering
//! this layer. Operation-specific code may touch payload bytes only while
//! holding the single pending admission returned here.

use anomalous_abi::{
    id_128, rite_call, rite_exit_payload, rite_operation, rite_payload_kind, rite_reply,
    rite_rights, rite_status,
};
use core::mem::size_of;

use crate::identity::task_identity;
use crate::task::{task_state, task_table};

const first_rite_sequence: u64 = 1;
const task_exit_payload_size: u32 = size_of::<rite_exit_payload>() as u32;

/// Independent kernel cap for every variable-length first-wave rite payload.
pub(crate) const max_rite_payload_size: u32 = 4 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum rite_error {
    invalid_grant,
    invalid_sequence,
    channel_closed,
    admission_pending,
    sequence_exhausted,
    stale_admission,
    invalid_completion,
}

/// Rights recovered from trusted kernel state for one exact task incarnation.
///
/// The caller-supplied rights mask can narrow this grant for one request, but it
/// can never add authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct rite_grant {
    vessel: task_identity,
    rights: u64,
}

impl rite_grant {
    const fn try_new(vessel: task_identity, rights: u64) -> Result<Self, rite_error> {
        if rights & !rite_rights::known != 0 {
            return Err(rite_error::invalid_grant);
        }
        Ok(Self { vessel, rights })
    }

    fn admits(self, caller: task_identity, claimed: u64, required: u64) -> bool {
        caller == self.vessel
            && claimed & required != 0
            && claimed & !self.rights == 0
            && self.rights & required != 0
    }
}

/// Monotonic attribution sequence owned by one vessel-incarnation channel.
///
/// Rejected calls consume a sequence too. An admitted call exclusively borrows
/// its channel until completion, preventing a later attempt from overtaking it.
/// Exhaustion is terminal and never wraps to zero.
#[derive(Debug, Eq, PartialEq)]
struct rite_sequencer {
    next: u64,
    exhausted: bool,
}

impl rite_sequencer {
    const fn new() -> Self {
        Self {
            next: first_rite_sequence,
            exhausted: false,
        }
    }

    #[cfg(test)]
    const fn try_from_next(next: u64) -> Result<Self, rite_error> {
        if next == 0 {
            return Err(rite_error::invalid_sequence);
        }
        Ok(Self {
            next,
            exhausted: false,
        })
    }

    fn issue(&mut self) -> Result<u64, rite_error> {
        if self.exhausted {
            return Err(rite_error::sequence_exhausted);
        }

        let issued = self.next;
        if issued == u64::MAX {
            self.exhausted = true;
        } else {
            self.next = issued + 1;
        }
        Ok(issued)
    }
}

/// Kernel-owned rite state for one exact vessel incarnation.
///
/// A replacement incarnation receives a fresh channel, grant, and sequence. The
/// channel is intentionally neither Copy nor Clone.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct rite_channel {
    grant: rite_grant,
    sequencer: rite_sequencer,
    pending: bool,
    closed: bool,
}

impl rite_channel {
    pub(crate) const fn try_new(vessel: task_identity, rights: u64) -> Result<Self, rite_error> {
        let grant = match rite_grant::try_new(vessel, rights) {
            Ok(grant) => grant,
            Err(error) => return Err(error),
        };
        Ok(Self {
            grant,
            sequencer: rite_sequencer::new(),
            pending: false,
            closed: false,
        })
    }

    /// Validate one call without reading payload bytes or producing side effects.
    ///
    /// The task table must still contain the exact caller in the running state.
    /// An admitted result holds the only mutable channel borrow and leaves a
    /// persistent pending marker. It must be completed or rejected explicitly.
    pub(crate) fn assess(
        &mut self,
        tasks: &task_table,
        caller: task_identity,
        call: rite_call,
    ) -> Result<rite_decision<'_>, rite_error> {
        if self.closed {
            return Err(rite_error::channel_closed);
        }
        if self.pending {
            self.closed = true;
            return Err(rite_error::admission_pending);
        }

        let sequence = self.sequencer.issue()?;
        let status = validate_call(&call, tasks, caller, self.grant);

        if status == rite_status::ok {
            self.pending = true;
            return Ok(rite_decision::admitted(rite_admission {
                channel: self,
                vessel: caller,
                operation: call.operation,
                payload_kind: call.payload_kind,
                payload_size: call.payload_size,
                sequence,
                trace_id: call.trace_id,
                settled: false,
            }));
        }

        Ok(rite_decision::rejected(rite_reply::new(
            status,
            rite_payload_kind::none,
            0,
            sequence,
            call.trace_id,
        )))
    }
}

/// Sanitized metadata for one single-pending operation-specific preflight.
///
/// This is not a completed operation or a success reply. No claimed-rights
/// mask, payload pointer, or payload bytes cross the admission boundary.
#[must_use = "an admitted rite must be completed or rejected explicitly"]
#[derive(Debug)]
pub(crate) struct rite_admission<'a> {
    channel: &'a mut rite_channel,
    vessel: task_identity,
    operation: rite_operation,
    payload_kind: rite_payload_kind,
    payload_size: u32,
    sequence: u64,
    trace_id: id_128,
    settled: bool,
}

impl rite_admission<'_> {
    pub(crate) const fn vessel(&self) -> task_identity {
        self.vessel
    }

    pub(crate) const fn operation(&self) -> rite_operation {
        self.operation
    }

    pub(crate) const fn payload_kind(&self) -> rite_payload_kind {
        self.payload_kind
    }

    pub(crate) const fn payload_size(&self) -> u32 {
        self.payload_size
    }

    pub(crate) const fn sequence(&self) -> u64 {
        self.sequence
    }

    pub(crate) const fn trace_id(&self) -> id_128 {
        self.trace_id
    }

    /// Commit a successful operation whose reply carries no payload.
    ///
    /// All fallible payload validation and execution preflight must finish
    /// before this call. Input reads cannot use this path because their
    /// payload-free completion is would-block, not a committed effect. This
    /// method validates the completion shape, revalidates that the exact vessel
    /// is running, invokes one infallible bounded commit, and only then
    /// constructs the success reply.
    pub(crate) fn finish_ok<F>(
        mut self,
        tasks: &mut task_table,
        commit: F,
    ) -> Result<rite_reply, rite_error>
    where
        F: FnOnce(&mut task_table, task_identity),
    {
        if self.operation == rite_operation::input_read {
            return self.close_with(rite_error::invalid_completion);
        }
        if !task_is_running(tasks, self.vessel) {
            return self.close_with(rite_error::stale_admission);
        }

        commit(tasks, self.vessel);
        Ok(self.settle_empty(rite_status::ok))
    }

    /// Complete an input read that currently has no data without committing an
    /// operation-specific effect.
    pub(crate) fn finish_would_block(
        mut self,
        tasks: &task_table,
    ) -> Result<rite_reply, rite_error> {
        if self.operation != rite_operation::input_read {
            return self.close_with(rite_error::invalid_completion);
        }
        if !task_is_running(tasks, self.vessel) {
            return self.close_with(rite_error::stale_admission);
        }

        Ok(self.settle_empty(rite_status::would_block))
    }

    /// Return a canonical payload-free error after body copy or preflight fails.
    ///
    /// This path revalidates the exact running incarnation and cannot be used to
    /// report success or would-block.
    pub(crate) fn reject_after_revalidation(
        mut self,
        tasks: &task_table,
        status: rite_status,
    ) -> Result<rite_reply, rite_error> {
        if !task_is_running(tasks, self.vessel) {
            return self.close_with(rite_error::stale_admission);
        }
        if !rejection_status_is_valid(status) {
            return self.close_with(rite_error::invalid_completion);
        }

        Ok(self.settle_empty(status))
    }

    fn settle_empty(&mut self, status: rite_status) -> rite_reply {
        let reply = rite_reply::new(
            status,
            rite_payload_kind::none,
            0,
            self.sequence,
            self.trace_id,
        );
        self.channel.pending = false;
        self.settled = true;
        reply
    }

    fn close_with<T>(&mut self, error: rite_error) -> Result<T, rite_error> {
        self.channel.pending = false;
        self.channel.closed = true;
        self.settled = true;
        Err(error)
    }
}

impl Drop for rite_admission<'_> {
    fn drop(&mut self) {
        if !self.settled {
            self.channel.pending = false;
            self.channel.closed = true;
        }
    }
}

#[must_use = "a rite decision must be rejected or completed explicitly"]
#[derive(Debug)]
pub(crate) enum rite_decision<'a> {
    admitted(rite_admission<'a>),
    rejected(rite_reply),
}

/// Validation order is fixed: header, operation, structural metadata, caller
/// declaration, trusted grant and live incarnation, payload metadata, bounds.
fn validate_call(
    call: &rite_call,
    tasks: &task_table,
    caller: task_identity,
    grant: rite_grant,
) -> rite_status {
    if call.header_size as usize != size_of::<rite_call>() || call.reserved != 0 {
        return rite_status::bad_payload;
    }

    let Some(required_right) = call.operation.required_right() else {
        return rite_status::bad_operation;
    };

    if !call.payload_kind.is_known() || call.rights_present & !rite_rights::known != 0 {
        return rite_status::bad_payload;
    }

    if call.rights_present & required_right == 0 {
        return rite_status::denied;
    }

    if !grant.admits(caller, call.rights_present, required_right) || !task_is_running(tasks, caller)
    {
        return rite_status::denied;
    }

    if !payload_metadata_shape_is_valid(call.operation, call.payload_kind, call.payload_size) {
        return rite_status::bad_payload;
    }

    let Some(_envelope_size) = u32::from(call.header_size).checked_add(call.payload_size) else {
        return rite_status::limit_exceeded;
    };
    if call.payload_size > call.payload_limit
        || call.payload_size > operation_payload_cap(call.operation)
    {
        return rite_status::limit_exceeded;
    }

    rite_status::ok
}

fn task_is_running(tasks: &task_table, identity: task_identity) -> bool {
    matches!(
        tasks.snapshot(identity),
        Ok(snapshot) if snapshot.state() == task_state::running
    )
}

fn payload_metadata_shape_is_valid(
    operation: rite_operation,
    payload_kind: rite_payload_kind,
    payload_size: u32,
) -> bool {
    match operation.raw() {
        value if value == rite_operation::console_write.raw() => {
            payload_kind == rite_payload_kind::utf8_text && payload_size > 0
        }
        value if value == rite_operation::input_read.raw() => {
            payload_kind == rite_payload_kind::input_request && payload_size == 0
        }
        value if value == rite_operation::task_exit.raw() => {
            payload_kind == rite_payload_kind::exit_status && payload_size == task_exit_payload_size
        }
        value if value == rite_operation::task_yield.raw() => {
            payload_kind == rite_payload_kind::none && payload_size == 0
        }
        value if value == rite_operation::display_update.raw() => {
            payload_kind == rite_payload_kind::display_patch && payload_size > 0
        }
        _ => false,
    }
}

const fn operation_payload_cap(operation: rite_operation) -> u32 {
    match operation.raw() {
        value if value == rite_operation::input_read.raw() => 0,
        value if value == rite_operation::task_exit.raw() => task_exit_payload_size,
        value if value == rite_operation::task_yield.raw() => 0,
        _ => max_rite_payload_size,
    }
}

fn rejection_status_is_valid(status: rite_status) -> bool {
    status.is_known() && status != rite_status::ok && status != rite_status::would_block
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::circle::circle_table;
    use crate::identity::{fixture_principal_id, task_id};
    use crate::task::{synthetic_origin_metadata, task_binding, task_bounds};

    fn running_fixture() -> (circle_table, task_table, task_identity) {
        let mut circles = circle_table::new();
        let circle = circles.create().expect("circle");
        let bounds =
            task_bounds::new(0x1000, 0x2000, 0x1000, 0x3000, 0x4000, 0x4000).expect("bounds");
        let binding = task_binding::new(
            circle,
            fixture_principal_id::new(1).expect("principal"),
            synthetic_origin_metadata::human_role_fixture,
            bounds,
        );
        let mut tasks = task_table::new();
        let vessel = tasks.create(&mut circles, binding).expect("task");
        tasks.start(vessel).expect("running task");
        (circles, tasks, vessel)
    }

    fn stale_identity(vessel: task_identity) -> task_identity {
        task_identity::new(
            task_id::try_from_parts(vessel.task().slot(), vessel.task().generation_value() + 1)
                .expect("stale task"),
            vessel.circle(),
        )
    }

    fn trace(value: u8) -> id_128 {
        id_128::from_bytes([value; 16])
    }

    fn call_with_limit(
        operation: rite_operation,
        payload_kind: rite_payload_kind,
        rights_present: u64,
        payload_size: u32,
        payload_limit: u32,
    ) -> rite_call {
        rite_call::new(
            operation,
            payload_kind,
            rights_present,
            payload_size,
            payload_limit,
            trace(0x5a),
        )
    }

    fn call(
        operation: rite_operation,
        payload_kind: rite_payload_kind,
        rights_present: u64,
        payload_size: u32,
    ) -> rite_call {
        call_with_limit(
            operation,
            payload_kind,
            rights_present,
            payload_size,
            max_rite_payload_size,
        )
    }

    fn admitted<'a>(decision: rite_decision<'a>) -> rite_admission<'a> {
        let rite_decision::admitted(admission) = decision else {
            panic!("expected admitted rite");
        };
        admission
    }

    fn rejected(decision: rite_decision<'_>) -> rite_reply {
        let rite_decision::rejected(reply) = decision else {
            panic!("expected rejected rite");
        };
        reply
    }

    #[test]
    fn shell_console_reply_is_created_after_commit_for_the_live_incarnation() {
        let (_circles, mut tasks, vessel) = running_fixture();
        let mut channel =
            rite_channel::try_new(vessel, rite_rights::shell_minimum).expect("valid grant");
        let request = call(
            rite_operation::console_write,
            rite_payload_kind::utf8_text,
            rite_rights::console_write,
            12,
        );

        let admission = admitted(
            channel
                .assess(&tasks, vessel, request)
                .expect("sequence available"),
        );
        assert_eq!(admission.vessel(), vessel);
        assert_eq!(admission.operation(), rite_operation::console_write);
        assert_eq!(admission.payload_kind(), rite_payload_kind::utf8_text);
        assert_eq!(admission.payload_size(), 12);
        assert_eq!(admission.sequence(), first_rite_sequence);
        assert_eq!(admission.trace_id(), trace(0x5a));

        let mut committed = false;
        let reply = admission
            .finish_ok(&mut tasks, |_, exact_vessel| {
                assert_eq!(exact_vessel, vessel);
                committed = true;
            })
            .expect("live completion");
        assert!(committed);
        assert_eq!(reply.status, rite_status::ok);
        assert_eq!(reply.sequence, first_rite_sequence);
        assert_eq!(reply.trace_id, trace(0x5a));
    }

    #[test]
    fn caller_claims_and_stale_incarnations_never_expand_authority() {
        let (_circles, tasks, vessel) = running_fixture();
        let stale_vessel = stale_identity(vessel);
        let mut channel =
            rite_channel::try_new(vessel, rite_rights::shell_minimum).expect("valid grant");

        let display_request = call(
            rite_operation::display_update,
            rite_payload_kind::display_patch,
            rite_rights::display_update,
            16,
        );
        assert_eq!(
            rejected(
                channel
                    .assess(&tasks, vessel, display_request)
                    .expect("sequence available")
            )
            .status,
            rite_status::denied
        );

        let overclaimed_console = call(
            rite_operation::console_write,
            rite_payload_kind::utf8_text,
            rite_rights::console_write | rite_rights::display_update,
            4,
        );
        assert_eq!(
            rejected(
                channel
                    .assess(&tasks, vessel, overclaimed_console)
                    .expect("sequence available")
            )
            .status,
            rite_status::denied
        );

        let valid_console = call(
            rite_operation::console_write,
            rite_payload_kind::utf8_text,
            rite_rights::console_write,
            4,
        );
        assert_eq!(
            rejected(
                channel
                    .assess(&tasks, stale_vessel, valid_console)
                    .expect("sequence available")
            )
            .status,
            rite_status::denied
        );
    }

    #[test]
    fn every_known_grant_subset_obeys_the_required_console_right() {
        let (_circles, mut tasks, vessel) = running_fixture();
        for granted in 0..=rite_rights::known {
            let mut channel = rite_channel::try_new(vessel, granted).expect("known subset");
            let request = call(
                rite_operation::console_write,
                rite_payload_kind::utf8_text,
                rite_rights::console_write,
                1,
            );
            let decision = channel.assess(&tasks, vessel, request).expect("sequence");
            if granted & rite_rights::console_write != 0 {
                let reply = admitted(decision)
                    .finish_ok(&mut tasks, |_, _| {})
                    .expect("authorized completion");
                assert_eq!(reply.status, rite_status::ok);
            } else {
                assert_eq!(rejected(decision).status, rite_status::denied);
            }
        }
    }

    #[test]
    fn validation_order_is_stable_and_fail_closed() {
        let (_circles, tasks, vessel) = running_fixture();
        let mut channel =
            rite_channel::try_new(vessel, rite_rights::shell_minimum).expect("valid grant");
        let base = call(
            rite_operation::console_write,
            rite_payload_kind::utf8_text,
            rite_rights::console_write,
            4,
        );

        let mut mutation = base;
        mutation.header_size = 0;
        mutation.operation = rite_operation::from_raw(u16::MAX);
        mutation.payload_kind = rite_payload_kind::from_raw(u16::MAX);
        mutation.rights_present = 0;
        mutation.payload_size = u32::MAX;
        assert_eq!(
            rejected(channel.assess(&tasks, vessel, mutation).expect("sequence")).status,
            rite_status::bad_payload
        );

        mutation = base;
        mutation.operation = rite_operation::from_raw(u16::MAX);
        mutation.payload_kind = rite_payload_kind::from_raw(u16::MAX);
        mutation.rights_present = 0;
        mutation.payload_size = u32::MAX;
        assert_eq!(
            rejected(channel.assess(&tasks, vessel, mutation).expect("sequence")).status,
            rite_status::bad_operation
        );

        mutation = base;
        mutation.payload_kind = rite_payload_kind::from_raw(u16::MAX);
        mutation.rights_present = 0;
        mutation.payload_size = u32::MAX;
        assert_eq!(
            rejected(channel.assess(&tasks, vessel, mutation).expect("sequence")).status,
            rite_status::bad_payload
        );

        mutation = base;
        mutation.rights_present = 0;
        mutation.payload_size = u32::MAX;
        assert_eq!(
            rejected(channel.assess(&tasks, vessel, mutation).expect("sequence")).status,
            rite_status::denied
        );

        mutation = base;
        mutation.payload_kind = rite_payload_kind::exit_status;
        mutation.payload_size = u32::MAX;
        assert_eq!(
            rejected(channel.assess(&tasks, vessel, mutation).expect("sequence")).status,
            rite_status::bad_payload
        );

        mutation = base;
        mutation.payload_size = u32::MAX;
        assert_eq!(
            rejected(channel.assess(&tasks, vessel, mutation).expect("sequence")).status,
            rite_status::limit_exceeded
        );
    }

    #[test]
    fn initial_operations_have_explicit_payload_metadata_shapes() {
        let (_circles, mut tasks, vessel) = running_fixture();
        let mut channel = rite_channel::try_new(vessel, rite_rights::known).expect("valid grant");

        let console = call(
            rite_operation::console_write,
            rite_payload_kind::utf8_text,
            rite_rights::console_write,
            1,
        );
        admitted(channel.assess(&tasks, vessel, console).expect("console"))
            .finish_ok(&mut tasks, |_, _| {})
            .expect("console completion");

        let input = call_with_limit(
            rite_operation::input_read,
            rite_payload_kind::input_request,
            rite_rights::input_read,
            0,
            0,
        );
        admitted(channel.assess(&tasks, vessel, input).expect("input"))
            .finish_would_block(&tasks)
            .expect("input completion");

        let task_yield = call_with_limit(
            rite_operation::task_yield,
            rite_payload_kind::none,
            rite_rights::task_yield,
            0,
            0,
        );
        admitted(channel.assess(&tasks, vessel, task_yield).expect("yield"))
            .finish_ok(&mut tasks, |_, _| {})
            .expect("yield completion");

        let display = call(
            rite_operation::display_update,
            rite_payload_kind::display_patch,
            rite_rights::display_update,
            1,
        );
        admitted(channel.assess(&tasks, vessel, display).expect("display"))
            .reject_after_revalidation(&tasks, rite_status::bad_payload)
            .expect("body rejection");

        let structured_console = call(
            rite_operation::console_write,
            rite_payload_kind::structured_event,
            rite_rights::console_write,
            1,
        );
        assert_eq!(
            rejected(
                channel
                    .assess(&tasks, vessel, structured_console)
                    .expect("sequence")
            )
            .status,
            rite_status::bad_payload
        );

        let (_exit_circles, mut exit_tasks, exit_vessel) = running_fixture();
        let mut exit_channel =
            rite_channel::try_new(exit_vessel, rite_rights::task_exit).expect("exit grant");
        let exit = call_with_limit(
            rite_operation::task_exit,
            rite_payload_kind::exit_status,
            rite_rights::task_exit,
            task_exit_payload_size,
            task_exit_payload_size,
        );
        let exit_reply = admitted(
            exit_channel
                .assess(&exit_tasks, exit_vessel, exit)
                .expect("exit"),
        )
        .finish_ok(&mut exit_tasks, |tasks, exact_vessel| {
            tasks.exit(exact_vessel).expect("task exit commit");
        })
        .expect("exit completion");
        assert_eq!(exit_reply.status, rite_status::ok);
        assert_eq!(
            exit_tasks
                .snapshot(exit_vessel)
                .expect("exited task")
                .state(),
            task_state::exited
        );
    }

    #[test]
    fn copied_exit_body_failure_uses_the_admission_sequence() {
        let (_circles, tasks, vessel) = running_fixture();
        let mut channel =
            rite_channel::try_new(vessel, rite_rights::task_exit).expect("exit grant");
        let exit = call_with_limit(
            rite_operation::task_exit,
            rite_payload_kind::exit_status,
            rite_rights::task_exit,
            task_exit_payload_size,
            task_exit_payload_size,
        );
        let invalid_body = rite_exit_payload {
            code: 0,
            reserved: 1,
        };
        assert!(!invalid_body.has_supported_body());

        let reply = admitted(
            channel
                .assess(&tasks, vessel, exit)
                .expect("exit admission"),
        )
        .reject_after_revalidation(&tasks, rite_status::bad_payload)
        .expect("body rejection");
        assert_eq!(reply.status, rite_status::bad_payload);
        assert_eq!(reply.sequence, first_rite_sequence);
        assert_eq!(reply.payload_kind, rite_payload_kind::none);
        assert_eq!(reply.payload_size, 0);
    }

    #[test]
    fn rejected_admitted_and_rejected_attempts_stay_in_sequence() {
        let (_circles, mut tasks, vessel) = running_fixture();
        let mut channel =
            rite_channel::try_new(vessel, rite_rights::shell_minimum).expect("valid grant");

        let denied = call(
            rite_operation::console_write,
            rite_payload_kind::utf8_text,
            0,
            1,
        );
        assert_eq!(
            rejected(channel.assess(&tasks, vessel, denied).expect("sequence")).sequence,
            1
        );

        let accepted = call(
            rite_operation::console_write,
            rite_payload_kind::utf8_text,
            rite_rights::console_write,
            1,
        );
        let completion = admitted(channel.assess(&tasks, vessel, accepted).expect("sequence"))
            .finish_ok(&mut tasks, |_, _| {})
            .expect("completion");
        assert_eq!(completion.sequence, 2);

        let malformed = call(
            rite_operation::console_write,
            rite_payload_kind::exit_status,
            rite_rights::console_write,
            1,
        );
        assert_eq!(
            rejected(channel.assess(&tasks, vessel, malformed).expect("sequence")).sequence,
            3
        );
    }

    #[test]
    fn caller_limit_never_replaces_the_kernel_payload_cap() {
        let (_circles, mut tasks, vessel) = running_fixture();
        let mut channel =
            rite_channel::try_new(vessel, rite_rights::shell_minimum).expect("valid grant");

        let boundary = call(
            rite_operation::console_write,
            rite_payload_kind::utf8_text,
            rite_rights::console_write,
            max_rite_payload_size,
        );
        let boundary_reply = admitted(channel.assess(&tasks, vessel, boundary).expect("sequence"))
            .finish_ok(&mut tasks, |_, _| {})
            .expect("boundary completion");
        assert_eq!(boundary_reply.status, rite_status::ok);

        let oversized = call_with_limit(
            rite_operation::console_write,
            rite_payload_kind::utf8_text,
            rite_rights::console_write,
            max_rite_payload_size + 1,
            u32::MAX,
        );
        let oversized_reply = rejected(
            channel
                .assess(&tasks, vessel, oversized)
                .expect("sequence available"),
        );
        assert_eq!(oversized_reply.status, rite_status::limit_exceeded);
        assert_eq!(oversized_reply.payload_kind, rite_payload_kind::none);
        assert_eq!(oversized_reply.payload_size, 0);
        assert_eq!(oversized_reply.sequence, 2);
        assert_eq!(oversized_reply.trace_id, trace(0x5a));
        assert!(oversized_reply.has_supported_header());

        let caller_overflow = call_with_limit(
            rite_operation::console_write,
            rite_payload_kind::utf8_text,
            rite_rights::console_write,
            4,
            3,
        );
        assert_eq!(
            rejected(
                channel
                    .assess(&tasks, vessel, caller_overflow)
                    .expect("sequence available")
            )
            .status,
            rite_status::limit_exceeded
        );
    }

    #[test]
    fn admitted_max_sequence_completes_once_then_never_wraps() {
        let (_circles, mut tasks, vessel) = running_fixture();
        let grant = rite_grant::try_new(vessel, rite_rights::shell_minimum).expect("valid grant");
        let mut channel = rite_channel {
            grant,
            sequencer: rite_sequencer::try_from_next(u64::MAX).expect("nonzero sequence"),
            pending: false,
            closed: false,
        };
        let request = call(
            rite_operation::console_write,
            rite_payload_kind::utf8_text,
            rite_rights::console_write,
            1,
        );

        let reply = admitted(
            channel
                .assess(&tasks, vessel, request)
                .expect("last sequence remains available"),
        )
        .finish_ok(&mut tasks, |_, _| {})
        .expect("last completion");
        assert_eq!(reply.sequence, u64::MAX);
        assert!(matches!(
            channel.assess(&tasks, vessel, request),
            Err(rite_error::sequence_exhausted)
        ));
    }

    #[test]
    fn dropped_forgotten_or_stale_admission_is_terminal() {
        let (_circles, mut tasks, vessel) = running_fixture();
        let request = call(
            rite_operation::console_write,
            rite_payload_kind::utf8_text,
            rite_rights::console_write,
            1,
        );

        let mut dropped_channel =
            rite_channel::try_new(vessel, rite_rights::shell_minimum).expect("valid grant");
        let admission = admitted(
            dropped_channel
                .assess(&tasks, vessel, request)
                .expect("sequence available"),
        );
        drop(admission);
        assert!(matches!(
            dropped_channel.assess(&tasks, vessel, request),
            Err(rite_error::channel_closed)
        ));

        let mut forgotten_channel =
            rite_channel::try_new(vessel, rite_rights::shell_minimum).expect("valid grant");
        let admission = admitted(
            forgotten_channel
                .assess(&tasks, vessel, request)
                .expect("sequence available"),
        );
        core::mem::forget(admission);
        assert!(matches!(
            forgotten_channel.assess(&tasks, vessel, request),
            Err(rite_error::admission_pending)
        ));
        assert!(matches!(
            forgotten_channel.assess(&tasks, vessel, request),
            Err(rite_error::channel_closed)
        ));

        let mut stale_channel =
            rite_channel::try_new(vessel, rite_rights::shell_minimum).expect("valid grant");
        let admission = admitted(
            stale_channel
                .assess(&tasks, vessel, request)
                .expect("sequence available"),
        );
        tasks.exit(vessel).expect("task exits before commit");
        assert_eq!(
            admission.finish_ok(&mut tasks, |_, _| {}),
            Err(rite_error::stale_admission)
        );
        assert!(matches!(
            stale_channel.assess(&tasks, vessel, request),
            Err(rite_error::channel_closed)
        ));
    }

    #[test]
    fn ready_task_invalid_completion_and_zero_sequence_fail_closed() {
        assert_eq!(
            rite_sequencer::try_from_next(0),
            Err(rite_error::invalid_sequence)
        );

        let (mut circles, mut tasks, _) = running_fixture();
        let circle = circles.create().expect("ready circle");
        let bounds =
            task_bounds::new(0x5000, 0x6000, 0x5000, 0x7000, 0x8000, 0x8000).expect("bounds");
        let binding = task_binding::new(
            circle,
            fixture_principal_id::new(2).expect("principal"),
            synthetic_origin_metadata::machine_role_fixture,
            bounds,
        );
        let ready_vessel = tasks.create(&mut circles, binding).expect("ready task");
        let input_request = call_with_limit(
            rite_operation::input_read,
            rite_payload_kind::input_request,
            rite_rights::input_read,
            0,
            0,
        );
        let mut ready_channel =
            rite_channel::try_new(ready_vessel, rite_rights::input_read).expect("grant");
        assert_eq!(
            rejected(
                ready_channel
                    .assess(&tasks, ready_vessel, input_request)
                    .expect("sequence")
            )
            .status,
            rite_status::denied
        );

        let (_other_circles, mut other_tasks, other_vessel) = running_fixture();
        let mut channel =
            rite_channel::try_new(other_vessel, rite_rights::input_read).expect("grant");
        let admission = admitted(
            channel
                .assess(&other_tasks, other_vessel, input_request)
                .expect("sequence"),
        );
        let mut committed = false;
        assert_eq!(
            admission.finish_ok(&mut other_tasks, |_, _| committed = true),
            Err(rite_error::invalid_completion)
        );
        assert!(!committed);
        assert!(matches!(
            channel.assess(&other_tasks, other_vessel, input_request),
            Err(rite_error::channel_closed)
        ));
    }

    #[test]
    fn unknown_kernel_grants_are_rejected_at_construction() {
        let (_circles, _tasks, vessel) = running_fixture();
        assert_eq!(
            rite_channel::try_new(vessel, rite_rights::known | (1 << 63)),
            Err(rite_error::invalid_grant)
        );
        assert!(rite_channel::try_new(vessel, 0).is_ok());
    }
}
