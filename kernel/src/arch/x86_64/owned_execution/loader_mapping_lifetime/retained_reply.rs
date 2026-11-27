//! One fresh scalar reply while an unchanged executable composition is retained.
//!
//! This owner authenticates the real current call and preserves its complete
//! mapping, source and saved frame. The scalar is selected by the userspace
//! service; its foreign-ABI meaning, address, length and flags are not interpreted
//! here. Neither this record nor any observation is a mapping capability.

use super::*;
use crate::arch::x86_64::linux_loader_reply::{frame_words, returned_frame};
use crate::scheduler::{prepared_scheduler_call_reply, scheduler_context, scheduler_dispatch};
use anomalous_veil_protocol::source_read::source_binding;

#[derive(Clone, Copy, Default)]
pub(in crate::arch::x86_64) struct loader_retained_reply_observation {
    pub sequence: u64,
    pub correlation: [u64; 4],
    pub result: u64,
    pub execute: loader_execute_observation,
}

/// Retained supervisor storage prevents a large frame snapshot from travelling
/// through the prepare/commit return values. A pending record is terminal-only
/// on proof failure, and a committed record bars a second use of this contract.
pub(super) struct loader_retained_reply_record {
    sequence: u64,
    correlation: [u64; 4],
    result: u64,
    before_frame: [u64; 22],
    committed: bool,
}

impl loader_retained_reply_record {
    pub(super) fn precedes(&self, sequence: u64, correlation: [u64; 4]) -> bool {
        self.committed
            && sequence > self.sequence
            && correlation[..2] == self.correlation[..2]
            && correlation[2] > self.correlation[2]
    }
}

/// Private, move-only and confined to one excluded owner method. It cannot be
/// returned to the runtime, recreated from evidence or reused by a later call.
#[must_use]
struct retained_reply_ticket {
    caller: task_identity,
    veil: task_identity,
    root: u64,
    sequence: u64,
    incarnation: u64,
    correlation: [u64; 4],
    result: u64,
}

impl owned_execution_group<3> {
    /// Revalidate an unchanged retained composition and consume its exact reply.
    ///
    /// The prepared scheduler reply exclusively borrows the actual live tasks,
    /// scheduler and pending capability throughout validation and commit. The
    /// existing sole-BSP IF/NMI exclusion also holds the allocator, both roots,
    /// immutable source and privileged frame stable. This method performs no
    /// page-table store, invalidation, permission change or new execute admission.
    /// Any uncertain proof revokes admission and retains every owner; the caller
    /// must contain that failure rather than select the suspended task.
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    pub(in crate::arch::x86_64) fn complete_loader_retained_reply(
        &mut self,
        allocator: &frame_allocator<'_>,
        prepared: prepared_scheduler_call_reply<'_>,
        circles: &circle_table,
        binding: source_binding,
        sequence: u64,
        incarnation: u64,
        scalar_result: u64,
        scratch: (&mut [u8; 4096], &mut [u8; 4096]),
        observation: &mut loader_retained_reply_observation,
    ) -> Result<scheduler_dispatch, native_status> {
        *observation = loader_retained_reply_observation::default();
        let result = (|| {
            let context = execute_context {
                tasks: prepared.tasks(),
                scheduler: prepared.scheduler(),
                authorization: prepared.authorization(),
                binding,
                sequence,
                incarnation,
            };
            let ticket = self.prepare_retained_reply(
                allocator,
                context,
                circles,
                scalar_result,
                (&mut *scratch.0, &mut *scratch.1),
                observation,
            )?;
            self.commit_retained_reply(ticket, prepared, circles)
        })();
        // Even rejected dirty scratch is cleared. No source reader or physical
        // alias escapes the method, and ordinary outcomes retain no copied bytes.
        for byte in scratch.0.iter_mut().chain(scratch.1.iter_mut()) {
            // SAFETY: Exclusively borrowed initialized scratch remains disjoint
            // from every retained source, mapping and privileged saved frame.
            unsafe {
                ptr::write_volatile(byte, 0);
            }
        }
        if result.is_err() {
            *observation = loader_retained_reply_observation::default();
            if let Some(slot) = self.loader_mapping.as_mut()
                && slot
                    .retained_reply
                    .as_ref()
                    .is_some_and(|record| !record.committed)
            {
                slot.revoke_execute_resume();
            }
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn prepare_retained_reply(
        &mut self,
        allocator: &frame_allocator<'_>,
        context: execute_context<'_>,
        circles: &circle_table,
        scalar_result: u64,
        scratch: (&mut [u8; 4096], &mut [u8; 4096]),
        observation: &mut loader_retained_reply_observation,
    ) -> Result<retained_reply_ticket, native_status> {
        let (caller, _) = self.execute_index(&context, circles)?;
        let frame = self.frame(caller).map_err(|_| native_status::denied)?;
        if !self.frame_owned(caller, frame)
            || scratch
                .0
                .iter()
                .chain(scratch.1.iter())
                .any(|byte| *byte != 0)
        {
            return Err(native_status::denied);
        }
        let correlation = context.authorization.correlation_words();
        let slot = self.loader_mapping.as_mut().ok_or(native_status::denied)?;
        if slot.retained_reply.is_some()
            || !slot.accepts_retained_reply(context.sequence, correlation)
        {
            return Err(native_status::denied);
        }
        slot.retained_reply = Some(loader_retained_reply_record {
            sequence: context.sequence,
            correlation,
            result: scalar_result,
            // SAFETY: The sealed call authenticated the inactive caller and
            // exact retained supervisor frame, inaccessible to its service.
            before_frame: frame_words(unsafe { ptr::read(frame) }),
            committed: false,
        });
        let ticket = retained_reply_ticket {
            caller: slot.caller,
            veil: slot.veil,
            root: slot.caller_root,
            sequence: context.sequence,
            incarnation: slot.incarnation,
            correlation,
            result: scalar_result,
        };
        // This inspection validates genuine allocator/source bindings, every
        // composed table/leaf and all source/destination bytes plus zero slack.
        // The existing execute epoch and committed RX interval are unchanged.
        observation.execute = self.inspect_loader_execute(allocator, scratch)?;
        observation.sequence = ticket.sequence;
        observation.correlation = ticket.correlation;
        observation.result = ticket.result;
        Ok(ticket)
    }

    #[inline(never)]
    fn commit_retained_reply(
        &mut self,
        ticket: retained_reply_ticket,
        prepared: prepared_scheduler_call_reply<'_>,
        circles: &circle_table,
    ) -> Result<scheduler_dispatch, native_status> {
        let binding = self
            .loader_mapping
            .as_ref()
            .ok_or(native_status::denied)?
            .binding;
        let context = execute_context {
            tasks: prepared.tasks(),
            scheduler: prepared.scheduler(),
            authorization: prepared.authorization(),
            binding,
            sequence: ticket.sequence,
            incarnation: ticket.incarnation,
        };
        let (caller, _) = self.execute_index(&context, circles)?;
        let frame = self.frame(caller).map_err(|_| native_status::denied)?;
        if !self.frame_owned(caller, frame) {
            return Err(native_status::denied);
        }
        // SAFETY: Still the exact inactive caller frame from the sealed call.
        let before = unsafe { ptr::read(frame) };
        let slot = self.loader_mapping.as_mut().ok_or(native_status::denied)?;
        let record = slot.retained_reply.as_ref().ok_or(native_status::denied)?;
        if !slot.accepts_retained_reply(ticket.sequence, ticket.correlation)
            || record.committed
            || record.sequence != ticket.sequence
            || record.correlation != ticket.correlation
            || record.result != ticket.result
            || frame_words(before) != record.before_frame
            || slot.caller != ticket.caller
            || slot.veil != ticket.veil
            || slot.caller_root != ticket.root
            || slot.incarnation != ticket.incarnation
            || prepared.authorization().correlation_words() != ticket.correlation
            || prepared.authorization().caller() != ticket.caller
            || prepared.authorization().veil() != ticket.veil
            || prepared.transition().task() != ticket.caller
            || prepared.transition().sequence() != ticket.correlation[3]
            || prepared.transition().context() != scheduler_context::saved
        {
            return Err(native_status::denied);
        }
        let base = self.launches[caller]
            .as_ref()
            .ok_or(native_status::denied)?
            .mapping();
        let graft = slot.graft.as_ref().ok_or(native_status::denied)?;
        // SAFETY: Full allocator and source inspection just succeeded in this
        // same excluded method. No owner/allocator mutation or dispatch can
        // intervene; recheck the whole composition immediately before commit.
        let root = unsafe { graft.verify_selection(base, slot.owner.mapping(), &mut self.access) }
            .map_err(|_| native_status::bad_copy)?;
        if root != ticket.root {
            return Err(native_status::denied);
        }
        let transition = prepared.commit();
        // SAFETY: The exact prepared sealed reply has been consumed. Only RAX
        // changes in this retained frame; any impossible readback failure holds
        // every owner and fail-stops before the caller can be selected.
        unsafe {
            (*frame).accumulator = ticket.result;
        }
        if frame_words(unsafe { ptr::read(frame) })
            != frame_words(returned_frame(before, ticket.result))
        {
            fail("source_retained_reply_frame_commit");
        }
        slot.retained_reply.as_mut().unwrap().committed = true;
        Ok(transition)
    }
}
