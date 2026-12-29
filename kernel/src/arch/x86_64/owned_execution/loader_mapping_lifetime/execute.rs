//! Fresh-invocation executable admission for one retained source-backed mapping.
//!
//! Creation identity stays immutable. The actual scheduler call capability,
//! source controller, allocator bindings, original caller and complete saved
//! frame establish authority; copied handles, digests and epochs do not. No
//! Linux register/flag/descriptor policy is interpreted in this adapter.

use super::*;
use crate::arch::x86_64::linux_loader_reply::{frame_words, returned_frame};
use crate::arch::x86_64::owned_mapping::pdpt_graft::graft_phase;
use crate::arch::x86_64::owned_source::source_memory;
use crate::scheduler::{prepared_scheduler_call_reply, scheduler_context, scheduler_dispatch};
use anomalous_veil_protocol::source_mapping_execute::{
    source_mapping_execute_request, source_mapping_retained_context,
};
use anomalous_veil_protocol::source_mapping_lifetime::source_mapping_handle;
use core::sync::atomic::{AtomicU64, Ordering};

static next_permission_epoch: AtomicU64 = AtomicU64::new(1);
const fnv_offset: u64 = 0xcbf2_9ce4_8422_2325;
const fnv_prime: u64 = 0x0000_0100_0000_01b3;

/// Current invocation, deliberately distinct from the original creation context.
/// The runtime supplies its current native request sequence; the scheduler
/// capability independently authenticates the live suspended caller relation.
pub(in crate::arch::x86_64) struct execute_context<'a> {
    pub tasks: &'a task_table,
    pub scheduler: &'a scheduler_table,
    pub authorization: &'a scheduler_call_authorization,
    pub binding: anomalous_veil_protocol::source_read::source_binding,
    pub sequence: u64,
    pub incarnation: u64,
}

pub(super) struct loader_execute_state {
    pub(super) request: source_mapping_execute_request,
    pub(super) epoch: u64,
    pub(super) correlation: [u64; 4],
    before_frame: [u64; 22],
    pub(super) ready: bool,
}

/// Move-only completion minted under the exact current scheduler capability.
/// The complete original frame stays in retained supervisor storage, rather
/// than being reconstructed from userspace registers or carried on every stack.
#[must_use = "consume with the exact prepared scheduler reply or retain for containment"]
pub(in crate::arch::x86_64) struct loader_execute_resume {
    caller: task_identity,
    veil: task_identity,
    root: u64,
    sequence: u64,
    incarnation: u64,
    correlation: [u64; 4],
    epoch: u64,
    result: u64,
}

#[derive(Clone, Copy, Default)]
pub(in crate::arch::x86_64) struct loader_execute_observation {
    pub creation_sequence: u64,
    pub sequence: u64,
    pub creation_correlation: [u64; 4],
    pub correlation: [u64; 4],
    pub mutation_epoch: u64,
    pub caller_root: u64,
    pub candidate_root: u64,
    pub base: u64,
    pub byte_length: u64,
    pub source_offset: u64,
    pub page_count: u64,
    pub verified_bytes: u64,
    pub source_fnv64: u64,
    pub destination_fnv64: u64,
    pub addresses: [u64; 3],
    pub paths: [[u64; 4]; 3],
}

impl retained_mapping {
    #[cfg(not(feature = "source_mapping_execute_test"))]
    pub(super) fn accepts_retained_reply(&self, sequence: u64, correlation: [u64; 4]) -> bool {
        self.resume_committed()
            && self
                .write
                .as_ref()
                .is_none_or(|write| write.precedes(sequence, correlation))
            && self.execute.as_ref().is_some_and(|execute| {
                execute.ready
                    && sequence > execute.request.sequence()
                    && correlation != execute.correlation
                    && correlation[0] == execute.correlation[0]
                    && correlation[1] == execute.correlation[1]
                    && correlation[2] > execute.correlation[2]
            })
    }

    pub(super) fn revoke_execute_resume(&mut self) {
        self.resume = resume_phase::revoked;
        if let Some(execute) = self.execute.as_mut() {
            execute.ready = false;
        }
    }

    pub(in crate::arch::x86_64::owned_execution) fn accepts_execute_return(
        &self,
        address: u64,
    ) -> bool {
        self.resume_committed()
            && self.execute.as_ref().is_some_and(|execute| execute.ready)
            && self
                .graft
                .as_ref()
                .is_some_and(|graft| graft.committed_execute_contains(address))
    }
}

impl owned_execution_group<3> {
    pub(super) fn execute_index(
        &mut self,
        context: &execute_context<'_>,
        circles: &circle_table,
    ) -> Result<(usize, u64), native_status> {
        if !execute_controls_valid() || !self.access.is_current() || !self.current_stack_is_owned()
        {
            return Err(native_status::denied);
        }
        let result = self
            .suspended_caller_index(
                context.tasks,
                circles,
                context.scheduler,
                context.authorization,
            )
            .map_err(|_| native_status::denied)?;
        let slot = self.loader_mapping.as_ref().ok_or(native_status::invalid)?;
        let correlation = context.authorization.correlation_words();
        if context.sequence <= slot.sequence
            || slot.caller != context.authorization.caller()
            || slot.veil != context.authorization.veil()
            || correlation == slot.correlation
            || correlation[0] != slot.correlation[0]
            || correlation[1] != slot.correlation[1]
            || correlation[2] <= slot.correlation[2]
            || slot.incarnation != context.incarnation
            || slot.binding != context.binding
            || !slot.attached_to(slot.caller, result.0, self.root(result.0).unwrap_or(0))
            || !slot.owner.backing().is_ready()
        {
            return Err(native_status::denied);
        }
        Ok(result)
    }

    /// Reconfigure the actual retained mapping under a fresh sealed invocation.
    /// The aggregate was established under the sole-BSP IF/NMI exclusion
    /// contract. Every owner and independent physical alias remains a field of
    /// that aggregate; no raw allocator pointer or source reader is retained.
    /// No scheduler completion, saved-frame write or caller selection occurs.
    /// Any error after admission leaves resume revoked and the transaction
    /// retained; only terminal containment/withdrawal may follow.
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    pub(in crate::arch::x86_64) fn prepare_loader_mapping_execute(
        &mut self,
        allocator: &frame_allocator<'_>,
        context: execute_context<'_>,
        circles: &circle_table,
        request: source_mapping_execute_request,
        scratch: (&mut [u8; 4096], &mut [u8; 4096]),
    ) -> Result<loader_execute_observation, native_status> {
        let (caller, _) = self.execute_index(&context, circles)?;
        let frame = self.frame(caller).map_err(|_| native_status::denied)?;
        if !self.frame_owned(caller, frame)
            || scratch
                .0
                .iter()
                .chain(scratch.1.iter())
                .any(|byte| *byte != 0)
        {
            return Err(native_status::invalid);
        }
        let slot = self.loader_mapping.as_ref().unwrap();
        if slot.execute.is_some()
            || slot.resume != resume_phase::committed
            || !slot.inspected
            || allocator.accounting() != slot.live
        {
            return Err(native_status::denied);
        }
        let retained = source_mapping_retained_context::new(
            slot.creation,
            slot.binding,
            source_mapping_handle::new(1, slot.incarnation)?,
        )?;
        if request.sequence() != context.sequence
            || source_mapping_execute_request::decode(
                context.sequence,
                slot.binding,
                retained,
                request.words(),
            ) != Ok(request)
        {
            return Err(native_status::invalid);
        }
        slot.owner
            .backing()
            .verify_retained_binding(allocator)
            .map_err(|_| native_status::denied)?;
        let reader = slot
            .owner
            .backing()
            .reader()
            .map_err(|_| native_status::denied)?;
        if reader.grant() != slot.binding.grant()
            || reader.length() != slot.binding.length()
            || slot.owner.backing().observed_fnv64() != slot.binding.fnv64()
            || !matches!(reader.origin(), source_origin::provisioned(grant) if grant.get() == slot.binding.grant())
        {
            return Err(native_status::denied);
        }
        let base = self.launches[caller].as_ref().unwrap().mapping();
        // SAFETY: The live scheduler capability binds this suspended caller;
        // both owners/source/allocator and independent current veil are held.
        unsafe {
            slot.graft
                .as_ref()
                .ok_or(native_status::denied)?
                .verify_hardware_use(base, slot.owner.mapping(), allocator, &mut self.access)
        }
        .map_err(|_| native_status::bad_copy)?;
        // SAFETY: Exact blocked caller frame resides in our retained stack.
        let before = frame_words(unsafe { ptr::read(frame) });
        self.compare_execute_source((&mut *scratch.0, &mut *scratch.1))?;
        if frame_words(unsafe { ptr::read(frame) }) != before {
            return Err(native_status::denied);
        }
        let epoch = permission_epoch()?;
        let slot = self.loader_mapping.as_mut().unwrap();
        slot.resume = resume_phase::revoked;
        slot.execute = Some(loader_execute_state {
            request,
            epoch,
            correlation: context.authorization.correlation_words(),
            before_frame: before,
            ready: false,
        });
        let base = self.launches[caller].as_ref().unwrap().mapping();
        let graft = slot.graft.as_mut().ok_or(native_status::denied)?;
        // SAFETY: Authentication, exact source-byte comparison and full old-tree
        // verification preceded revocation. Owners remain retained before every
        // physical effect; no interrupt/continuation/allocator mutation escapes.
        unsafe {
            graft
                .begin_execute(
                    base,
                    slot.owner.mapping(),
                    allocator,
                    &mut self.access,
                    retained,
                    request,
                    epoch,
                )
                .map_err(|_| native_status::denied)?;
            graft
                .execute_detach(
                    base,
                    slot.owner.mapping(),
                    allocator,
                    &mut self.access,
                    epoch,
                )
                .map_err(|_| native_status::bad_copy)?;
            paging::write_cr3(paging::read_cr3());
            if !self.access.is_current() {
                return Err(native_status::denied);
            }
            graft
                .confirm_execute_detach_invalidation(
                    base,
                    slot.owner.mapping(),
                    allocator,
                    &mut self.access,
                    epoch,
                )
                .map_err(|_| native_status::bad_copy)?;
            for _ in 0..request.page_count() {
                graft
                    .execute_next_leaf(
                        base,
                        slot.owner.mapping(),
                        allocator,
                        &mut self.access,
                        epoch,
                    )
                    .map_err(|_| native_status::bad_copy)?;
            }
            graft
                .publish_execute(
                    base,
                    slot.owner.mapping(),
                    allocator,
                    &mut self.access,
                    epoch,
                )
                .map_err(|_| native_status::bad_copy)?;
            paging::write_cr3(paging::read_cr3());
            if !self.access.is_current() {
                return Err(native_status::denied);
            }
            graft
                .confirm_execute_publish_invalidation(
                    base,
                    slot.owner.mapping(),
                    allocator,
                    &mut self.access,
                    epoch,
                )
                .map_err(|_| native_status::bad_copy)?;
        }
        if allocator.accounting() != slot.live || frame_words(unsafe { ptr::read(frame) }) != before
        {
            return Err(native_status::denied);
        }
        slot.execute.as_mut().unwrap().ready = true;
        slot.resume = resume_phase::blocked;
        // Scratch was wiped after comparison, and is only borrowed again here.
        // This last inspection cannot open the consumer gate.
        self.inspect_loader_execute(allocator, scratch)
    }

    /// Prepare one-use completion under the actual still-pending scheduler call.
    #[inline(never)]
    pub(in crate::arch::x86_64) fn prepare_loader_execute_resume(
        &mut self,
        allocator: &frame_allocator<'_>,
        context: execute_context<'_>,
        circles: &circle_table,
        result: u64,
    ) -> Result<loader_execute_resume, native_status> {
        let (caller, _) = self.execute_index(&context, circles)?;
        let frame = self.frame(caller).map_err(|_| native_status::denied)?;
        let slot = self.loader_mapping.as_mut().unwrap();
        let execute = slot.execute.as_ref().ok_or(native_status::denied)?;
        if slot.resume != resume_phase::blocked
            || !execute.ready
            || execute.request.sequence() != context.sequence
            || execute.correlation != context.authorization.correlation_words()
            || execute.request.base() != result
            || allocator.accounting() != slot.live
            || frame_words(unsafe { ptr::read(frame) }) != execute.before_frame
        {
            return Err(native_status::denied);
        }
        if slot
            .owner
            .backing()
            .verify_retained_binding(allocator)
            .is_err()
        {
            slot.resume = resume_phase::revoked;
            slot.execute.as_mut().unwrap().ready = false;
            return Err(native_status::denied);
        }
        let base = self.launches[caller].as_ref().unwrap().mapping();
        // SAFETY: Sealed call, exact original frame and allocator/source/owners
        // remain held without any intervening dispatch or physical mutation.
        let verified = unsafe {
            slot.graft
                .as_ref()
                .ok_or(native_status::denied)?
                .verify_execute_ready(
                    base,
                    slot.owner.mapping(),
                    allocator,
                    &mut self.access,
                    execute.epoch,
                )
        };
        let root = match verified {
            Ok(root) => root,
            Err(_) => {
                slot.resume = resume_phase::revoked;
                slot.execute.as_mut().unwrap().ready = false;
                return Err(native_status::bad_copy);
            }
        };
        if root != slot.caller_root {
            return Err(native_status::denied);
        }
        slot.resume = resume_phase::admitted;
        Ok(loader_execute_resume {
            caller: slot.caller,
            veil: slot.veil,
            root,
            sequence: context.sequence,
            incarnation: slot.incarnation,
            correlation: execute.correlation,
            epoch: execute.epoch,
            result,
        })
    }

    /// Consume the real prepared scheduler reply with the fresh one-use ticket.
    /// All fallible authority/tree/frame checks occur before scheduler commit.
    /// The reply and RAX-only frame write occur here under one retained exclusion
    /// interval; any impossible postcommit check fail-stops with all owners held,
    /// before the caller can be selected. No copied postcommit task ID substitutes
    /// for the actual sealed invocation consumed by `prepared`.
    #[inline(never)]
    pub(in crate::arch::x86_64) fn commit_loader_execute_resume(
        &mut self,
        ticket: loader_execute_resume,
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
        // SAFETY: Exact owned saved frame authenticated by the sealed capability.
        let before = unsafe { ptr::read(frame) };
        let slot = self.loader_mapping.as_mut().unwrap();
        let execute = slot.execute.as_ref().ok_or(native_status::denied)?;
        if slot.resume != resume_phase::admitted
            || !execute.ready
            || slot.caller != ticket.caller
            || slot.veil != ticket.veil
            || slot.caller_root != ticket.root
            || slot.incarnation != ticket.incarnation
            || execute.request.sequence() != ticket.sequence
            || execute.request.base() != ticket.result
            || execute.epoch != ticket.epoch
            || execute.correlation != ticket.correlation
            || frame_words(before) != execute.before_frame
            || prepared.authorization().correlation_words() != ticket.correlation
            || prepared.authorization().caller() != ticket.caller
            || prepared.authorization().veil() != ticket.veil
            || prepared.transition().task() != ticket.caller
            || prepared.transition().sequence() != ticket.correlation[3]
            || prepared.transition().context() != scheduler_context::saved
        {
            return Err(native_status::denied);
        }
        let base = self.launches[caller].as_ref().unwrap().mapping();
        let graft = slot.graft.as_mut().ok_or(native_status::denied)?;
        // SAFETY: Authentic allocator bindings from ticket preparation have not
        // changed. Both owners/source remain fields of the same aggregate; the
        // sealed preparation forbids scheduler/token mutation before commit.
        let root = unsafe {
            graft.verify_execute_committable(
                base,
                slot.owner.mapping(),
                &mut self.access,
                ticket.epoch,
            )
        }
        .map_err(|_| native_status::bad_copy)?;
        if root != ticket.root {
            return Err(native_status::denied);
        }
        let transition = prepared.commit();
        // SAFETY: No fallible authority operation follows scheduler commit. Only
        // the result word in the exact retained caller frame is modified.
        unsafe {
            (*frame).accumulator = ticket.result;
        }
        if frame_words(unsafe { ptr::read(frame) })
            != frame_words(returned_frame(before, ticket.result))
        {
            fail("source_execute_frame_commit");
        }
        // SAFETY: The actual sealed reply has been consumed and its exact frame
        // effect independently read back, with owner/allocator state unchanged.
        let committed = unsafe {
            graft.commit_execute_use(base, slot.owner.mapping(), &mut self.access, ticket.epoch)
        }
        .unwrap_or_else(|_| fail("source_execute_consumer_commit"));
        if committed != ticket.root {
            fail("source_execute_committed_root");
        }
        slot.resume = resume_phase::committed;
        Ok(transition)
    }

    /// Read-only pre/post proof inspection. This never authenticates a new
    /// request, completes a caller, changes permissions or frees an owner.
    /// All three sampled pages must be present; this bounded proof view is not
    /// a generic virtual-memory query or a source of access authority.
    #[inline(never)]
    pub(in crate::arch::x86_64) fn inspect_loader_execute(
        &mut self,
        allocator: &frame_allocator<'_>,
        scratch: (&mut [u8; 4096], &mut [u8; 4096]),
    ) -> Result<loader_execute_observation, native_status> {
        let result = self.inspect_loader_execute_inner(allocator, scratch);
        if result.is_err()
            && let Some(slot) = self.loader_mapping.as_mut()
        {
            slot.resume = resume_phase::revoked;
            if let Some(execute) = slot.execute.as_mut() {
                execute.ready = false;
            }
        }
        result
    }

    fn inspect_loader_execute_inner(
        &mut self,
        allocator: &frame_allocator<'_>,
        scratch: (&mut [u8; 4096], &mut [u8; 4096]),
    ) -> Result<loader_execute_observation, native_status> {
        if !execute_controls_valid()
            || !self.access.is_current()
            || !self.current_stack_is_owned()
            || scratch
                .0
                .iter()
                .chain(scratch.1.iter())
                .any(|byte| *byte != 0)
        {
            return Err(native_status::denied);
        }
        let slot = self.loader_mapping.as_ref().ok_or(native_status::denied)?;
        let execute = slot.execute.as_ref().ok_or(native_status::denied)?;
        if !execute.ready || allocator.accounting() != slot.live {
            return Err(native_status::denied);
        }
        slot.owner
            .backing()
            .verify_retained_binding(allocator)
            .map_err(|_| native_status::denied)?;
        let base = self.launches[slot.caller_index]
            .as_ref()
            .ok_or(native_status::denied)?
            .mapping();
        let graft = slot.graft.as_ref().ok_or(native_status::denied)?;
        // SAFETY: Complete retained owners and genuine source/allocator, with an
        // independent current root and no running caller/other CPU consumer.
        unsafe {
            if graft.phase() == graft_phase::execute_ready {
                graft.verify_execute_ready(
                    base,
                    slot.owner.mapping(),
                    allocator,
                    &mut self.access,
                    execute.epoch,
                )
            } else {
                graft.verify_hardware_use(base, slot.owner.mapping(), allocator, &mut self.access)
            }
        }
        .map_err(|_| native_status::bad_copy)?;
        let addresses = [
            execute
                .request
                .base()
                .checked_sub(page_size)
                .ok_or(native_status::invalid)?,
            execute.request.base(),
            execute.request.base() + execute.request.byte_length(),
        ];
        let mut result = loader_execute_observation {
            creation_sequence: slot.sequence,
            sequence: execute.request.sequence(),
            creation_correlation: slot.correlation,
            correlation: execute.correlation,
            mutation_epoch: execute.epoch,
            caller_root: slot.caller_root,
            candidate_root: slot
                .owner
                .mapping()
                .root_address()
                .ok_or(native_status::denied)?,
            base: execute.request.base(),
            byte_length: execute.request.byte_length(),
            source_offset: execute.request.source_offset(),
            page_count: execute.request.page_count(),
            addresses,
            ..loader_execute_observation::default()
        };
        for (index, address) in addresses.into_iter().enumerate() {
            // SAFETY: Exact owner-derived paths; the observer cannot gain access
            // through these inert numeric evidence words.
            result.paths[index] = unsafe {
                graft.observe_execute_path(base, slot.owner.mapping(), &mut self.access, address)
            }
            .map_err(|_| native_status::bad_copy)?;
        }
        let (bytes, source_hash, destination_hash) = if self
            .loader_mapping
            .as_ref()
            .is_some_and(|slot| slot.write.is_some())
        {
            let verified = self.compare_retained_source(allocator, scratch)?;
            (
                verified.source_bytes,
                verified.source_fnv64,
                verified.destination_fnv64,
            )
        } else {
            self.compare_execute_source(scratch)?
        };
        result.verified_bytes = bytes;
        result.source_fnv64 = source_hash;
        result.destination_fnv64 = destination_hash;
        Ok(result)
    }

    // Call only after complete ownership/tree verification, under the same
    // exclusion interval. Compare every initialized byte and final zero slack;
    // both scratch buffers are wiped on all ordinary outcomes.
    fn compare_execute_source(
        &mut self,
        scratch: (&mut [u8; 4096], &mut [u8; 4096]),
    ) -> Result<(u64, u64, u64), native_status> {
        let result = (|| {
            let slot = self.loader_mapping.as_ref().ok_or(native_status::denied)?;
            let reader = slot
                .owner
                .backing()
                .reader()
                .map_err(|_| native_status::denied)?;
            let length = slot.owner.geometry().populated_byte_length();
            let data = slot
                .owner
                .mapping()
                .data_range(0)
                .ok_or(native_status::denied)?;
            if length != reader.length()
                || length != slot.binding.length()
                || length > data.length
                || data.length - length >= page_size
            {
                return Err(native_status::denied);
            }
            let mut source_hash = fnv_offset;
            let mut destination_hash = fnv_offset;
            let mut offset = 0;
            while offset < length {
                let count = (length - offset).min(4096) as usize;
                // SAFETY: Both genuine owners and independent alias remain live;
                // BSS scratch is disjoint and no reader/pointer escapes the call.
                unsafe {
                    reader
                        .read(offset, &mut scratch.0[..count], &mut self.access)
                        .map_err(|_| native_status::bad_copy)?;
                    if !source_memory::read(
                        &mut self.access,
                        physical_range::new(data.base + offset, count as u64),
                        &mut scratch.1[..count],
                    ) {
                        return Err(native_status::bad_copy);
                    }
                }
                if scratch.0[..count] != scratch.1[..count] {
                    return Err(native_status::bad_copy);
                }
                for byte in &scratch.0[..count] {
                    source_hash = (source_hash ^ u64::from(*byte)).wrapping_mul(fnv_prime);
                }
                for byte in &scratch.1[..count] {
                    destination_hash =
                        (destination_hash ^ u64::from(*byte)).wrapping_mul(fnv_prime);
                }
                offset += count as u64;
            }
            let slack = (data.length - length) as usize;
            if slack != 0 {
                // SAFETY: Exact final-page slack belongs to the retained data lease.
                if !unsafe {
                    source_memory::read(
                        &mut self.access,
                        physical_range::new(data.base + length, slack as u64),
                        &mut scratch.1[..slack],
                    )
                } || scratch.1[..slack].iter().any(|byte| *byte != 0)
                {
                    return Err(native_status::bad_copy);
                }
            }
            if source_hash != slot.binding.fnv64() || destination_hash != source_hash {
                return Err(native_status::bad_copy);
            }
            Ok((length, source_hash, destination_hash))
        })();
        for byte in scratch.0.iter_mut().chain(scratch.1.iter_mut()) {
            // SAFETY: Exclusively borrowed initialized scratch byte; volatile
            // wipe survives optimization and no pointer is retained.
            unsafe {
                ptr::write_volatile(byte, 0);
            }
        }
        result
    }
}

pub(in crate::arch::x86_64::owned_execution) fn execute_controls_valid() -> bool {
    if interrupts::interrupts_enabled() {
        return false;
    }
    let cr4: u64;
    // SAFETY: Read-only CPL0 inspection. This adapter admits only the existing
    // sole-BSP no-PCID/no-global invalidation contract, not future SMP/PCID use.
    unsafe {
        asm!("mov {}, cr4", out(reg) cr4, options(nomem, nostack, preserves_flags));
    }
    cr4 & ((1 << 7) | (1 << 17)) == 0
}

// One nonwrapping epoch namespace covers RX and subsequent RW replacements.
pub(super) fn permission_epoch() -> Result<u64, native_status> {
    next_permission_epoch
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |value| {
            value.checked_add(1)
        })
        .map_err(|_| native_status::exhausted)
}
