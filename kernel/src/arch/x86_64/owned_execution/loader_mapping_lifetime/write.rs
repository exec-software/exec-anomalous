//! Atomic sealed completion for one private writable interval beside retained RX.
//!
//! The real prepared reply remains exclusively borrowed through authentication,
//! byte verification, physical replacement and RAX-only completion. In particular,
//! the saved return PC is checked while RX is still admitted; no normal return
//! validator is relaxed to accommodate the temporary replacement fence.

use super::execute::{execute_controls_valid, permission_epoch};
use super::*;
use crate::arch::x86_64::linux_loader_reply::{frame_words, returned_frame};
use crate::arch::x86_64::owned_mapping::pdpt_graft::graft_phase;
use crate::arch::x86_64::runtime_source_mapping::retained::{
    inspect_retained_bytes, retained_byte_observation,
};
use crate::scheduler::{prepared_scheduler_call_reply, scheduler_context, scheduler_dispatch};
use anomalous_veil_protocol::source_mapping_execute::source_mapping_retained_context;
use anomalous_veil_protocol::source_mapping_lifetime::source_mapping_handle;
use anomalous_veil_protocol::source_mapping_write::source_mapping_write_request;
use anomalous_veil_protocol::source_read::source_binding;

/// Supervisor-owned history. The complete frame is captured before fencing and
/// cannot be populated from the service's copied request or diagnostic evidence.
pub(super) struct loader_write_state {
    request: source_mapping_write_request,
    epoch: u64,
    correlation: [u64; 4],
    before_frame: [u64; 22],
    committed: bool,
}

impl loader_write_state {
    pub(super) fn precedes(&self, sequence: u64, correlation: [u64; 4]) -> bool {
        self.committed
            && sequence > self.request.sequence()
            && correlation[..2] == self.correlation[..2]
            && correlation[2] > self.correlation[2]
    }

    #[cfg(any(
        feature = "source_mapping_zero_test",
        all(
            feature = "linux_loader_entry_test",
            not(feature = "source_mapping_execute_test")
        )
    ))]
    pub(super) fn zero_predecessor(&self) -> (source_mapping_write_request, u64) {
        (self.request, self.epoch)
    }
}

#[derive(Clone, Copy, Default)]
pub(in crate::arch::x86_64) struct loader_write_observation {
    pub creation_sequence: u64,
    pub execute_sequence: u64,
    pub sequence: u64,
    pub creation_correlation: [u64; 4],
    pub execute_correlation: [u64; 4],
    pub correlation: [u64; 4],
    pub execute_epoch: u64,
    pub mutation_epoch: u64,
    pub caller_root: u64,
    pub candidate_root: u64,
    pub base: u64,
    pub byte_length: u64,
    pub source_offset: u64,
    pub destination_offset: u64,
    pub initialized_bytes: u64,
    pub initialized_source_fnv64: u64,
    pub initialized_destination_fnv64: u64,
    pub page_count: u64,
    pub verified_bytes: u64,
    pub immutable_bytes: u64,
    pub mutable_bytes: u64,
    pub source_fnv64: u64,
    pub destination_fnv64: u64,
    pub addresses: [u64; 5],
    pub paths: [[u64; 4]; 5],
}

impl owned_execution_group<3> {
    /// Authenticate, replace and complete without releasing the real sealed call.
    /// The aggregate's sole-BSP IF-clear/NMI-masked, independent-root contract
    /// remains in force. The allocator is only borrowed; no new lease is needed.
    /// Any failure after storing pending history revokes ordinary use and retains
    /// every owner for containment. Only an impossible failure after scheduler
    /// commit fail-stops; no fallible result permits the caller to escape then.
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    pub(in crate::arch::x86_64) fn complete_loader_mapping_write(
        &mut self,
        allocator: &frame_allocator<'_>,
        prepared: prepared_scheduler_call_reply<'_>,
        circles: &circle_table,
        binding: source_binding,
        sequence: u64,
        incarnation: u64,
        request: source_mapping_write_request,
        scratch: (&mut [u8; 4096], &mut [u8; 4096]),
        observation: &mut loader_write_observation,
    ) -> Result<scheduler_dispatch, native_status> {
        *observation = loader_write_observation::default();
        let result = self.complete_write_inner(
            allocator,
            prepared,
            circles,
            binding,
            sequence,
            incarnation,
            request,
            (&mut *scratch.0, &mut *scratch.1),
            observation,
        );
        for byte in scratch.0.iter_mut().chain(scratch.1.iter_mut()) {
            // SAFETY: Exclusive initialized scratch, never retained by an owner.
            unsafe { ptr::write_volatile(byte, 0) };
        }
        if result.is_err() {
            *observation = loader_write_observation::default();
            if let Some(slot) = self.loader_mapping.as_mut()
                && slot.write.as_ref().is_some_and(|write| !write.committed)
            {
                slot.revoke_execute_resume();
            }
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn complete_write_inner(
        &mut self,
        allocator: &frame_allocator<'_>,
        prepared: prepared_scheduler_call_reply<'_>,
        circles: &circle_table,
        binding: source_binding,
        sequence: u64,
        incarnation: u64,
        request: source_mapping_write_request,
        scratch: (&mut [u8; 4096], &mut [u8; 4096]),
        observation: &mut loader_write_observation,
    ) -> Result<scheduler_dispatch, native_status> {
        let context = execute_context {
            tasks: prepared.tasks(),
            scheduler: prepared.scheduler(),
            authorization: prepared.authorization(),
            binding,
            sequence,
            incarnation,
        };
        // Includes the complete normal return-frame validator while prior RX is
        // admitted. Later checks use this exact retained frame, not relaxed RIP rules.
        let (caller, current_root) = self.execute_index(&context, circles)?;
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
        let correlation = prepared.authorization().correlation_words();
        let slot = self.loader_mapping.as_ref().ok_or(native_status::denied)?;
        let execute = slot.execute.as_ref().ok_or(native_status::denied)?;
        if !slot.resume_committed()
            || !execute.ready
            || slot.write.is_some()
            || !slot.inspected
            || allocator.accounting() != slot.live
            || sequence <= execute.request.sequence()
            || correlation[..2] != execute.correlation[..2]
            || correlation[2] <= execute.correlation[2]
            || prepared.transition().task() != slot.caller
            || prepared.transition().sequence() != correlation[3]
            || prepared.transition().context() != scheduler_context::saved
        {
            return Err(native_status::denied);
        }
        #[cfg(not(feature = "source_mapping_execute_test"))]
        if slot
            .retained_reply
            .as_ref()
            .is_some_and(|reply| !reply.precedes(sequence, correlation))
        {
            return Err(native_status::denied);
        }
        let retained = source_mapping_retained_context::new(
            slot.creation,
            slot.binding,
            source_mapping_handle::new(1, slot.incarnation)?,
        )?;
        if request.previous_execute() != execute.request
            || source_mapping_write_request::decode(
                sequence,
                binding,
                retained,
                execute.request,
                request.words(),
            ) != Ok(request)
        {
            return Err(native_status::invalid);
        }
        // SAFETY: The prepared capability authenticated this exact private frame.
        let before = frame_words(unsafe { ptr::read(frame) });
        // This also verifies source storage is independent of all caller and
        // candidate leases, complete immutable source bytes, destination and slack.
        if let Err(error) =
            self.compare_retained_source(allocator, (&mut *scratch.0, &mut *scratch.1))
        {
            if let Some(slot) = self.loader_mapping.as_mut() {
                slot.revoke_execute_resume();
            }
            return Err(error);
        }
        if frame_words(unsafe { ptr::read(frame) }) != before {
            return Err(native_status::denied);
        }
        let epoch = permission_epoch()?;
        let slot = self.loader_mapping.as_mut().unwrap();
        slot.write = Some(loader_write_state {
            request,
            epoch,
            correlation,
            before_frame: before,
            committed: false,
        });
        slot.resume = resume_phase::blocked;
        let base = self.launches[caller].as_ref().unwrap().mapping();
        let graft = slot.graft.as_mut().ok_or(native_status::denied)?;
        // SAFETY: Actual sealed call and exact full frame remain held continuously;
        // source independence and strict initial bytes were verified before the
        // first permission effect. Current independent root, IF/NMI exclusion,
        // no PCID/global translations and all leases are unchanged throughout.
        unsafe {
            graft
                .begin_write(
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
                .write_detach(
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
                .confirm_write_detach_invalidation(
                    base,
                    slot.owner.mapping(),
                    allocator,
                    &mut self.access,
                    epoch,
                )
                .map_err(|_| native_status::bad_copy)?;
            if request.source_offset() != request.destination_offset() {
                let reader = slot
                    .owner
                    .backing()
                    .reader()
                    .map_err(|_| native_status::denied)?;
                graft
                    .populate_write_source(
                        base,
                        slot.owner.mapping(),
                        allocator,
                        &mut self.access,
                        &reader,
                        (&mut *scratch.0, &mut *scratch.1),
                        epoch,
                    )
                    .map_err(|_| native_status::bad_copy)?;
            }
            for _ in 0..request.page_count() {
                graft
                    .write_next_leaf(
                        base,
                        slot.owner.mapping(),
                        allocator,
                        &mut self.access,
                        epoch,
                    )
                    .map_err(|_| native_status::bad_copy)?;
            }
            graft
                .publish_write(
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
                .confirm_write_publish_invalidation(
                    base,
                    slot.owner.mapping(),
                    allocator,
                    &mut self.access,
                    epoch,
                )
                .map_err(|_| native_status::bad_copy)?;
        }
        // Still strict: writable leaf flags alone do not admit mutable bytes or D.
        *observation = self.inspect_loader_write_inner(allocator, scratch)?;
        prepared
            .scheduler()
            .validate_call_authorization(prepared.tasks(), prepared.authorization())
            .map_err(|_| native_status::denied)?;
        if !execute_controls_valid()
            || !self.access.is_current()
            || !self.current_stack_is_owned()
            || paging::read_cr3() != current_root
            || !self.frame_owned(caller, frame)
        {
            return Err(native_status::denied);
        }
        let slot = self.loader_mapping.as_mut().ok_or(native_status::denied)?;
        let write = slot.write.as_ref().ok_or(native_status::denied)?;
        if slot.resume != resume_phase::blocked
            || write.committed
            || write.request != request
            || write.epoch != epoch
            || write.correlation != correlation
            || frame_words(unsafe { ptr::read(frame) }) != write.before_frame
            || allocator.accounting() != slot.live
            || slot.binding != binding
            || slot.incarnation != incarnation
            || slot.caller_index != caller
            || slot.caller != prepared.authorization().caller()
            || slot.veil != prepared.authorization().veil()
            || prepared.authorization().correlation_words() != correlation
        {
            return Err(native_status::denied);
        }
        let base = self.launches[caller].as_ref().unwrap().mapping();
        let graft = slot.graft.as_mut().ok_or(native_status::denied)?;
        // SAFETY: Full ownership/bytes and exact saved frame were reverified in
        // this same excluded method; the actual prepared reply is still held.
        let root = unsafe {
            graft.verify_write_ready(
                base,
                slot.owner.mapping(),
                allocator,
                &mut self.access,
                epoch,
            )
        }
        .map_err(|_| native_status::bad_copy)?;
        if root != slot.caller_root {
            return Err(native_status::denied);
        }
        let expected = returned_frame(unsafe { ptr::read(frame) }, request.base());
        let transition = prepared.commit();
        // SAFETY: Only the result word in the exact authenticated caller frame changes.
        unsafe {
            (*frame).accumulator = request.base();
        }
        if frame_words(unsafe { ptr::read(frame) }) != frame_words(expected) {
            fail("source_write_frame_commit");
        }
        // SAFETY: The actual sealed reply was consumed and its full frame effect
        // independently read back. This is the only production admission point.
        let committed =
            unsafe { graft.commit_write_use(base, slot.owner.mapping(), &mut self.access, epoch) }
                .unwrap_or_else(|_| fail("source_write_consumer_commit"));
        if committed != root {
            fail("source_write_committed_root");
        }
        slot.write.as_mut().unwrap().committed = true;
        slot.resume = resume_phase::committed;
        Ok(transition)
    }

    /// Full retained inspection, with mutable bytes derived only from admitted
    /// graft history. An error quarantines use; it does not release any owner.
    #[inline(never)]
    pub(in crate::arch::x86_64) fn inspect_loader_write(
        &mut self,
        allocator: &frame_allocator<'_>,
        scratch: (&mut [u8; 4096], &mut [u8; 4096]),
    ) -> Result<loader_write_observation, native_status> {
        let result = self.inspect_loader_write_inner(allocator, (&mut *scratch.0, &mut *scratch.1));
        for byte in scratch.0.iter_mut().chain(scratch.1.iter_mut()) {
            // SAFETY: Exclusive initialized scratch, including rejected dirty input.
            unsafe { ptr::write_volatile(byte, 0) };
        }
        if result.is_err()
            && let Some(slot) = self.loader_mapping.as_mut()
        {
            slot.revoke_execute_resume();
        }
        result
    }

    fn inspect_loader_write_inner(
        &mut self,
        allocator: &frame_allocator<'_>,
        scratch: (&mut [u8; 4096], &mut [u8; 4096]),
    ) -> Result<loader_write_observation, native_status> {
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
        let write = slot.write.as_ref().ok_or(native_status::denied)?;
        if !execute.ready || allocator.accounting() != slot.live {
            return Err(native_status::denied);
        }
        let base = self.launches[slot.caller_index]
            .as_ref()
            .ok_or(native_status::denied)?
            .mapping();
        let graft = slot.graft.as_ref().ok_or(native_status::denied)?;
        // SAFETY: Complete genuine owners and independent root remain retained.
        unsafe {
            if graft.phase() == graft_phase::write_ready {
                graft.verify_write_ready(
                    base,
                    slot.owner.mapping(),
                    allocator,
                    &mut self.access,
                    write.epoch,
                )
            } else {
                if !write.committed || !slot.resume_committed() {
                    return Err(native_status::denied);
                }
                graft.verify_hardware_use(base, slot.owner.mapping(), allocator, &mut self.access)
            }
        }
        .map_err(|_| native_status::bad_copy)?;
        let request = write.request;
        let end = request.base() + request.byte_length();
        let populated_end = slot.creation.base() + slot.creation.populated_byte_length();
        // A generic request can end at the final initialized page. Reuse an owned
        // sample in that case; evidence never adds a neighbour requirement to ABI.
        let addresses = [
            slot.creation.base(),
            execute.request.base(),
            request.base(),
            end - page_size,
            if end < populated_end {
                end
            } else {
                request.base()
            },
        ];
        let mut result = loader_write_observation {
            creation_sequence: slot.sequence,
            execute_sequence: execute.request.sequence(),
            sequence: request.sequence(),
            creation_correlation: slot.correlation,
            execute_correlation: execute.correlation,
            correlation: write.correlation,
            execute_epoch: execute.epoch,
            mutation_epoch: write.epoch,
            caller_root: slot.caller_root,
            candidate_root: slot
                .owner
                .mapping()
                .root_address()
                .ok_or(native_status::denied)?,
            base: request.base(),
            byte_length: request.byte_length(),
            source_offset: request.source_offset(),
            destination_offset: request.destination_offset(),
            page_count: request.page_count(),
            addresses,
            ..loader_write_observation::default()
        };
        for (index, address) in addresses.into_iter().enumerate() {
            // SAFETY: Read-only proof samples derive from the fully verified owners.
            result.paths[index] = unsafe {
                graft.observe_execute_path(base, slot.owner.mapping(), &mut self.access, address)
            }
            .map_err(|_| native_status::bad_copy)?;
        }
        let bytes = self.compare_retained_source(allocator, scratch)?;
        result.verified_bytes = bytes.source_bytes;
        result.immutable_bytes = bytes.immutable_bytes;
        result.mutable_bytes = bytes.mutable_bytes;
        result.source_fnv64 = bytes.source_fnv64;
        result.destination_fnv64 = bytes.destination_fnv64;
        result.initialized_bytes = bytes.initialized_bytes;
        result.initialized_source_fnv64 = bytes.initialized_source_fnv64;
        result.initialized_destination_fnv64 = bytes.initialized_destination_fnv64;
        Ok(result)
    }

    pub(super) fn compare_retained_source(
        &mut self,
        allocator: &frame_allocator<'_>,
        scratch: (&mut [u8; 4096], &mut [u8; 4096]),
    ) -> Result<retained_byte_observation, native_status> {
        let result = (|| {
            let slot = self.loader_mapping.as_ref().ok_or(native_status::denied)?;
            slot.owner
                .backing()
                .verify_retained_binding(allocator)
                .map_err(|_| native_status::denied)?;
            let reader = slot
                .owner
                .backing()
                .reader()
                .map_err(|_| native_status::denied)?;
            if slot.owner.backing().observed_fnv64() != slot.binding.fnv64()
                || !matches!(reader.origin(), source_origin::provisioned(grant) if grant.get() == slot.binding.grant())
            {
                return Err(native_status::denied);
            }
            let base = self.launches[slot.caller_index]
                .as_ref()
                .ok_or(native_status::denied)?
                .mapping();
            let graft = slot.graft.as_ref().ok_or(native_status::denied)?;
            // SAFETY: Same allocator and exact actual source/caller/candidate owners,
            // under the retained sole-BSP independent-root exclusion contract.
            let view = unsafe {
                graft.verify_retained_content(
                    base,
                    slot.owner.mapping(),
                    allocator,
                    &mut self.access,
                )
            }
            .map_err(|_| native_status::bad_copy)?;
            let mut observation = retained_byte_observation::default();
            unsafe {
                inspect_retained_bytes(
                    view,
                    &reader,
                    &mut self.access,
                    (&mut *scratch.0, &mut *scratch.1),
                    &mut observation,
                )
            }
            .map_err(|_| native_status::bad_copy)?;
            Ok(observation)
        })();
        for byte in scratch.0.iter_mut().chain(scratch.1.iter_mut()) {
            // SAFETY: Also clear early failures before a view/reader was available.
            unsafe { ptr::write_volatile(byte, 0) };
        }
        result
    }
}
