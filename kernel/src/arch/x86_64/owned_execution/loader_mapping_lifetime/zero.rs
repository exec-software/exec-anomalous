//! Complete one zero-backed replacement under the actual sealed scheduler call.
//!
//! Owned fresh DATA and the exact old writable snapshot survive every uncertain
//! effect. Only the original caller's prepared reply admits use of the result.

use super::execute::{execute_controls_valid, permission_epoch};
use super::*;
use crate::arch::x86_64::linux_loader_reply::{frame_words, returned_frame};
use crate::arch::x86_64::owned_mapping::zero_backing::{zero_backing, zero_backing_leases};
use crate::scheduler::{prepared_scheduler_call_reply, scheduler_context, scheduler_dispatch};
use anomalous_veil_protocol::source_mapping_execute::source_mapping_retained_context;
use anomalous_veil_protocol::source_mapping_lifetime::source_mapping_handle;
use anomalous_veil_protocol::source_mapping_zero::source_mapping_zero_request;
use anomalous_veil_protocol::source_read::source_binding;

pub(super) struct loader_zero_state {
    pub(super) backing: zero_backing_leases,
    pub(super) request: source_mapping_zero_request,
    epoch: u64,
    pub(super) correlation: [u64; 4],
    before_frame: [u64; 22],
    pub(super) committed: bool,
}

#[derive(Clone, Copy, Default)]
pub(in crate::arch::x86_64) struct loader_zero_observation {
    pub sequence: u64,
    pub correlation: [u64; 4],
    pub write_epoch: u64,
    pub mutation_epoch: u64,
    pub caller_root: u64,
    pub candidate_root: u64,
    pub base: u64,
    pub byte_length: u64,
    pub rounded_byte_length: u64,
    pub page_count: u64,
    pub replaced_pages: u64,
    pub newly_populated_pages: u64,
    pub fresh_physical_base: u64,
    pub snapshot_physical_base: u64,
    pub verified_zero_bytes: u64,
    pub verified_snapshot_bytes: u64,
    pub verified_source_bytes: u64,
    pub source_fnv64: u64,
    pub destination_fnv64: u64,
    pub addresses: [u64; 6],
    pub paths: [[u64; 4]; 6],
    #[cfg(not(feature = "source_mapping_execute_test"))]
    pub original_before_fnv64: u64,
    #[cfg(not(feature = "source_mapping_execute_test"))]
    pub displaced_paths: [[u64; 4]; 2],
}

#[cfg(not(feature = "source_mapping_execute_test"))]
pub(in crate::arch::x86_64) struct loader_zero_terminal_observation {
    pub source_fnv64: u64,
    pub destination_fnv64: u64,
    pub paths: [[u64; 4]; 6],
}

impl owned_execution_group<3> {
    /// Authenticate and complete the zero replacement without releasing the
    /// prepared call. Every failure after taking backing custody revokes use
    /// and retains the exact owner for terminal withdrawal.
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    pub(in crate::arch::x86_64) fn complete_loader_mapping_zero(
        &mut self,
        allocator: &mut frame_allocator<'_>,
        prepared: prepared_scheduler_call_reply<'_>,
        circles: &circle_table,
        binding: source_binding,
        sequence: u64,
        incarnation: u64,
        request: source_mapping_zero_request,
        scratch: (&mut [u8; 4096], &mut [u8; 4096]),
        observation: &mut loader_zero_observation,
    ) -> Result<scheduler_dispatch, native_status> {
        *observation = loader_zero_observation::default();
        let result = self.complete_zero_inner(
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
            // SAFETY: Exclusive, initialized and never retained by an owner.
            unsafe { ptr::write_volatile(byte, 0) };
        }
        if result.is_err() {
            *observation = loader_zero_observation::default();
            if let Some(slot) = self.loader_mapping.as_mut()
                && slot.zero.as_ref().is_some_and(|zero| !zero.committed)
            {
                slot.revoke_execute_resume();
            }
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    fn complete_zero_inner(
        &mut self,
        allocator: &mut frame_allocator<'_>,
        prepared: prepared_scheduler_call_reply<'_>,
        circles: &circle_table,
        binding: source_binding,
        sequence: u64,
        incarnation: u64,
        request: source_mapping_zero_request,
        scratch: (&mut [u8; 4096], &mut [u8; 4096]),
        observation: &mut loader_zero_observation,
    ) -> Result<scheduler_dispatch, native_status> {
        let context = execute_context {
            tasks: prepared.tasks(),
            scheduler: prepared.scheduler(),
            authorization: prepared.authorization(),
            binding,
            sequence,
            incarnation,
        };
        let (caller, current_root) = self.execute_index(&context, circles)?;
        let frame = self.frame(caller).map_err(|_| native_status::denied)?;
        if !self.frame_owned(caller, frame)
            || scratch
                .0
                .iter()
                .chain(scratch.1.iter())
                .any(|&byte| byte != 0)
        {
            return Err(native_status::denied);
        }
        let correlation = prepared.authorization().correlation_words();
        let slot = self.loader_mapping.as_ref().ok_or(native_status::denied)?;
        let execute = slot.execute.as_ref().ok_or(native_status::denied)?;
        let write = slot.write.as_ref().ok_or(native_status::denied)?;
        if !slot.resume_committed()
            || !execute.ready
            || !write.precedes(sequence, correlation)
            || slot.zero.is_some()
            || !slot.inspected
            || allocator.accounting() != slot.live
            || prepared.transition().task() != slot.caller
            || prepared.transition().sequence() != correlation[3]
            || prepared.transition().context() != scheduler_context::saved
        {
            return Err(native_status::denied);
        }
        let retained = source_mapping_retained_context::new(
            slot.creation,
            slot.binding,
            source_mapping_handle::new(1, slot.incarnation)?,
        )?;
        let (write_request, write_epoch) = write.zero_predecessor();
        if source_mapping_zero_request::decode(
            sequence,
            binding,
            retained,
            execute.request,
            write_request,
            request.words(),
        ) != Ok(request)
        {
            return Err(native_status::invalid);
        }
        let before_accounting = slot.live;
        // SAFETY: The sealed call authenticated this complete owned saved frame.
        let before_frame = frame_words(unsafe { ptr::read(frame) });
        #[cfg(not(feature = "source_mapping_execute_test"))]
        let displaced_paths = {
            let mut paths = [[0; 4]; 2];
            if request.replaced_page_count() != 0 {
                let graft = slot.graft.as_ref().ok_or(native_status::denied)?;
                let base = self.launches[caller].as_ref().unwrap().mapping();
                let first = request.base();
                let last = first + (request.replaced_page_count() - 1) * page_size;
                for (path, address) in paths.iter_mut().zip([first, last]) {
                    // SAFETY: Both original owners and the inactive caller
                    // composition remain held before the first mutation.
                    *path = unsafe {
                        graft.observe_execute_path(
                            base,
                            slot.owner.mapping(),
                            &mut self.access,
                            address,
                        )
                    }
                    .map_err(|_| native_status::bad_copy)?;
                }
            }
            paths
        };
        let original_bytes =
            match self.compare_retained_source(allocator, (&mut *scratch.0, &mut *scratch.1)) {
                Ok(bytes) => bytes,
                Err(error) => {
                    self.loader_mapping
                        .as_mut()
                        .unwrap()
                        .revoke_execute_resume();
                    return Err(error);
                }
            };
        let epoch = permission_epoch()?;
        let slot = self.loader_mapping.as_mut().unwrap();
        let candidate = slot.owner.mapping();
        let base = self.launches[caller].as_ref().unwrap().mapping();
        let fresh_pages =
            usize::try_from(request.page_count()).map_err(|_| native_status::invalid)?;
        let snapshot_pages =
            usize::try_from(write_request.page_count()).map_err(|_| native_status::invalid)?;
        let mut backing = zero_backing::new(
            candidate,
            fresh_pages,
            0,
            write_request.destination_offset(),
            snapshot_pages,
        )
        .map_err(|_| native_status::invalid)?;
        // No caller or software copy can resume while new DATA is acquired.
        slot.resume = resume_phase::blocked;
        // SAFETY: Genuine allocator, independent alias and exclusive scratch;
        // the real prepared reply and caller exclusion are still held.
        let preparation = unsafe {
            backing.prepare(
                allocator,
                &mut self.access,
                (&mut *scratch.0, &mut *scratch.1),
            )
        };
        // Transfer even on a partial failure, before inspecting its result.
        slot.zero = Some(loader_zero_state {
            backing: backing.into_leases(),
            request,
            epoch,
            correlation,
            before_frame,
            committed: false,
        });
        preparation.map_err(|_| native_status::bad_copy)?;
        let expected_used = fresh_pages + snapshot_pages;
        let live = allocator.accounting();
        if live.unavailable != before_accounting.unavailable
            || live.table_owned != before_accounting.table_owned
            || live.data_owned != before_accounting.data_owned + expected_used
            || live.free.checked_add(expected_used) != Some(before_accounting.free)
            || live.active_leases != before_accounting.active_leases + 2
            || live.bound_leases != before_accounting.bound_leases + 2
        {
            return Err(native_status::denied);
        }
        slot.live = live;
        let zero = slot.zero.as_ref().unwrap();
        let reader = slot
            .owner
            .backing()
            .reader()
            .map_err(|_| native_status::denied)?;
        let sealed_range = reader
            .verified_retained_range(allocator)
            .map_err(|_| native_status::denied)?;
        // SAFETY: Genuine owner ranges, independent access and the exact held
        // frame remain unchanged. Snapshot + fresh zeroing precede effects.
        unsafe {
            zero.backing.verify_initial(
                candidate,
                base,
                sealed_range,
                allocator,
                &mut self.access,
                (&mut *scratch.0, &mut *scratch.1),
            )
        }
        .map_err(|_| native_status::bad_copy)?;
        let graft = slot.graft.as_mut().ok_or(native_status::denied)?;
        // SAFETY: Candidate and both DATA leases are owned throughout. The
        // current independent root has PCID/PGE off, IF clear and NMI masked.
        unsafe {
            graft
                .begin_zero(
                    base,
                    candidate,
                    allocator,
                    &mut self.access,
                    request,
                    epoch,
                    &zero.backing,
                )
                .map_err(|_| native_status::denied)?;
            graft
                .zero_detach(base, candidate, allocator, &mut self.access, epoch)
                .map_err(|_| native_status::bad_copy)?;
            paging::write_cr3(paging::read_cr3());
            if !self.access.is_current() || paging::read_cr3() != current_root {
                return Err(native_status::denied);
            }
            graft
                .confirm_zero_detach_invalidation(
                    base,
                    candidate,
                    allocator,
                    &mut self.access,
                    epoch,
                )
                .map_err(|_| native_status::bad_copy)?;
            for _ in 0..fresh_pages {
                graft
                    .zero_next_leaf(base, candidate, allocator, &mut self.access, epoch)
                    .map_err(|_| native_status::bad_copy)?;
            }
            graft
                .publish_zero(base, candidate, allocator, &mut self.access, epoch)
                .map_err(|_| native_status::bad_copy)?;
            paging::write_cr3(paging::read_cr3());
            if !self.access.is_current() || paging::read_cr3() != current_root {
                return Err(native_status::denied);
            }
            graft
                .confirm_zero_publish_invalidation(
                    base,
                    candidate,
                    allocator,
                    &mut self.access,
                    epoch,
                )
                .map_err(|_| native_status::bad_copy)?;
        }

        // Inspect the complete original immutables and its source again through
        // the composed zero-ready graft. The protected old RW capture is exact.
        let current_bytes =
            self.compare_retained_source(allocator, (&mut *scratch.0, &mut *scratch.1))?;
        if current_bytes != original_bytes {
            return Err(native_status::bad_copy);
        }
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
        let zero = slot.zero.as_ref().ok_or(native_status::denied)?;
        if slot.resume != resume_phase::blocked
            || zero.committed
            || zero.request != request
            || zero.epoch != epoch
            || zero.correlation != correlation
            || frame_words(unsafe { ptr::read(frame) }) != zero.before_frame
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
        let candidate = slot.owner.mapping();
        let base = self.launches[caller].as_ref().unwrap().mapping();
        let reader = slot
            .owner
            .backing()
            .reader()
            .map_err(|_| native_status::denied)?;
        let sealed_range = reader
            .verified_retained_range(allocator)
            .map_err(|_| native_status::denied)?;
        let graft = slot.graft.as_mut().ok_or(native_status::denied)?;
        // SAFETY: Still excluded under the authentic prepared reply and roots.
        // Verify all backing, including the exact previous writable snapshot.
        let (fresh, snapshot) = unsafe {
            zero.backing.verify_initial(
                candidate,
                base,
                sealed_range,
                allocator,
                &mut self.access,
                (&mut *scratch.0, &mut *scratch.1),
            )
        }
        .map_err(|_| native_status::bad_copy)?;
        let root = unsafe {
            graft.verify_zero_ready(
                base,
                candidate,
                allocator,
                &mut self.access,
                epoch,
                &zero.backing,
            )
        }
        .map_err(|_| native_status::bad_copy)?;
        if root != slot.caller_root {
            return Err(native_status::denied);
        }
        let zero_base = request.base();
        let replaced = request.replaced_page_count();
        let added = request.newly_populated_page_count();
        let addresses = [
            request.previous_execute().base(),
            write_request.base(),
            zero_base,
            zero_base + replaced.saturating_sub(1) * page_size,
            if added == 0 {
                zero_base
            } else {
                zero_base + replaced * page_size
            },
            zero_base + request.rounded_byte_length() - page_size,
        ];
        let mut evidence = loader_zero_observation {
            sequence,
            correlation,
            write_epoch,
            mutation_epoch: epoch,
            caller_root: root,
            candidate_root: candidate.root_address().ok_or(native_status::denied)?,
            base: zero_base,
            byte_length: request.byte_length(),
            rounded_byte_length: request.rounded_byte_length(),
            page_count: request.page_count(),
            replaced_pages: replaced,
            newly_populated_pages: added,
            fresh_physical_base: fresh.base,
            snapshot_physical_base: snapshot.base,
            verified_zero_bytes: fresh.length,
            verified_snapshot_bytes: snapshot.length,
            verified_source_bytes: current_bytes.source_bytes,
            source_fnv64: current_bytes.source_fnv64,
            destination_fnv64: current_bytes.destination_fnv64,
            addresses,
            paths: [[0; 4]; 6],
            #[cfg(not(feature = "source_mapping_execute_test"))]
            original_before_fnv64: original_bytes.destination_fnv64,
            #[cfg(not(feature = "source_mapping_execute_test"))]
            displaced_paths,
        };
        for (index, address) in addresses.into_iter().enumerate() {
            // SAFETY: Read-only witnesses from the completely verified tree.
            evidence.paths[index] =
                unsafe { graft.observe_execute_path(base, candidate, &mut self.access, address) }
                    .map_err(|_| native_status::bad_copy)?;
        }
        let ready =
            unsafe { graft.verify_zero_committable(base, candidate, &mut self.access, epoch) }
                .map_err(|_| native_status::bad_copy)?;
        if ready != root || frame_words(unsafe { ptr::read(frame) }) != zero.before_frame {
            return Err(native_status::denied);
        }
        let expected = returned_frame(unsafe { ptr::read(frame) }, zero_base);
        let transition = prepared.commit();
        // SAFETY: Only the accumulator of the authenticated caller frame changes.
        unsafe { (*frame).accumulator = zero_base };
        if frame_words(unsafe { ptr::read(frame) }) != frame_words(expected) {
            fail("source_zero_frame_commit");
        }
        // SAFETY: The actual prepared call is consumed, its full frame was
        // verified and the same backing and root remain exclusively retained.
        let committed = unsafe { graft.commit_zero_use(base, candidate, &mut self.access, epoch) }
            .unwrap_or_else(|_| fail("source_zero_consumer_commit"));
        if committed != root {
            fail("source_zero_committed_root");
        }
        slot.zero.as_mut().unwrap().committed = true;
        slot.resume = resume_phase::committed;
        *observation = evidence;
        Ok(transition)
    }

    /// Inspect the actual composed tree after the caller reaches its next
    /// boundary. The original immutable bytes and sealed source still hold.
    /// The committed writable intervals can contain ordinary caller stores.
    #[cfg(not(feature = "source_mapping_execute_test"))]
    #[inline(never)]
    pub(in crate::arch::x86_64) fn inspect_loader_zero_terminal(
        &mut self,
        allocator: &frame_allocator<'_>,
        scratch: (&mut [u8; 4096], &mut [u8; 4096]),
        ready: &loader_zero_observation,
    ) -> Result<loader_zero_terminal_observation, native_status> {
        if !execute_controls_valid() || !self.access.is_current() || !self.current_stack_is_owned()
        {
            return Err(native_status::denied);
        }
        let bytes = self.compare_retained_source(allocator, scratch)?;
        let slot = self.loader_mapping.as_ref().ok_or(native_status::denied)?;
        let zero = slot.zero.as_ref().ok_or(native_status::denied)?;
        let candidate = slot.owner.mapping();
        if !slot.resume_committed()
            || !zero.committed
            || allocator.accounting() != slot.live
            || zero.correlation != ready.correlation
            || zero.epoch != ready.mutation_epoch
            || zero.request.sequence() != ready.sequence
            || zero.request.base() != ready.base
            || zero.request.rounded_byte_length() != ready.rounded_byte_length
            || candidate.root_address() != Some(ready.candidate_root)
            || slot.caller_root != ready.caller_root
        {
            return Err(native_status::denied);
        }
        let graft = slot.graft.as_ref().ok_or(native_status::denied)?;
        let base = self.launches[slot.caller_index].as_ref().unwrap().mapping();
        // SAFETY: The same actual owned backing and inactive roots remain
        // available during the excluded bootstrap terminal inspection.
        unsafe { graft.verify_hardware_use(base, candidate, allocator, &mut self.access) }
            .map_err(|_| native_status::bad_copy)?;
        let mut paths = [[0; 4]; 6];
        for (path, address) in paths.iter_mut().zip(ready.addresses) {
            // SAFETY: The exact same inactive owner and access window remain.
            *path =
                unsafe { graft.observe_execute_path(base, candidate, &mut self.access, address) }
                    .map_err(|_| native_status::bad_copy)?;
        }
        Ok(loader_zero_terminal_observation {
            source_fnv64: bytes.source_fnv64,
            destination_fnv64: bytes.destination_fnv64,
            paths,
        })
    }
}
