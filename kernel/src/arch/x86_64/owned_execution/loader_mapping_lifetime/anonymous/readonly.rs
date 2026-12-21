//! Remove write access from a prefix of the private image under the held
//! caller's reply. No data frame, mapping edge or backing owner is replaced.

use super::*;
use anomalous_veil_protocol::readonly_stage::readonly_pages;

pub(in crate::arch::x86_64) const private_byte_count: usize = 6 * page_size as usize;
type image = [u8; private_byte_count];

pub(in crate::arch::x86_64) enum readonly_sample<'a> {
    capture(&'a mut image),
    compare(&'a image, &'a mut [u8; 4096]),
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::arch::x86_64) struct loader_readonly_observation {
    pub base: u64,
    pub caller_root: u64,
    pub candidate_root: u64,
    pub paths: [[u64; 4]; 6],
    pub digest: u64,
    pub correlation: [u64; 4],
}

impl owned_execution_group<3> {
    #[inline(never)]
    pub(in crate::arch::x86_64) fn inspect_loader_readonly(
        &mut self,
        allocator: &frame_allocator<'_>,
        context: lifetime_context<'_>,
        circles: &circle_table,
        address: u64,
        sample: readonly_sample<'_>,
    ) -> Result<loader_readonly_observation, native_status> {
        if !matches!(context.sequence, protection_sequence | retirement_sequence) {
            return Err(native_status::invalid);
        }
        self.authenticated_overlay(allocator, &context, circles)?;
        let slot = self.loader_mapping.as_ref().unwrap();
        let write = slot.write.as_ref().ok_or(native_status::denied)?;
        let (request, _) = write.zero_predecessor();
        let correlation = context.authorization.correlation_words();
        if !write.precedes(context.sequence, correlation)
            || request.base() != address
            || request.byte_length() != private_byte_count as u64
        {
            return Err(native_status::invalid);
        }
        self.sample_private_image(
            allocator,
            address,
            correlation,
            context.sequence == retirement_sequence,
            sample,
        )
    }

    // The caller, both grafts and the retained source are already authenticated
    // under the pending call. Recheck the tree and physical span on every read.
    #[inline(never)]
    fn sample_private_image(
        &mut self,
        allocator: &frame_allocator<'_>,
        address: u64,
        correlation: [u64; 4],
        protected: bool,
        sample: readonly_sample<'_>,
    ) -> Result<loader_readonly_observation, native_status> {
        let slot = self.loader_mapping.as_ref().ok_or(native_status::denied)?;
        let secondary = slot.anonymous.as_ref().ok_or(native_status::denied)?;
        let overlay = secondary.graft.as_ref().ok_or(native_status::denied)?;
        let caller = self.launches[slot.caller_index].as_ref().unwrap().mapping();
        let view = composition(caller, slot, secondary.owner.mapping())
            .map_err(|_| native_status::denied)?;
        // SAFETY: The actual caller and both candidates are inactive. All
        // leases stay bound through inspection and use of the physical alias.
        let paths =
            unsafe { overlay.observe_private_write(view, allocator, &mut self.access, address) }
                .map_err(|_| native_status::bad_copy)?;
        let candidate = slot.owner.mapping();
        let data = candidate.data_range(0).ok_or(native_status::denied)?;
        let offset = address
            .checked_sub(slot.creation.base())
            .ok_or(native_status::invalid)?;
        if offset
            .checked_add(private_byte_count as u64)
            .is_none_or(|end| end > data.length)
        {
            return Err(native_status::denied);
        }
        let start = data.base.checked_add(offset).ok_or(native_status::denied)?;
        for (index, path) in paths.iter().enumerate() {
            let permissions = paging::effective_permissions_from_path(path);
            if !permissions.present
                || !permissions.user
                || permissions.executable
                || permissions.writable != (!protected || index as u64 >= readonly_pages)
                || paging::entry_address(path[3]) != start + index as u64 * page_size
            {
                return Err(native_status::denied);
            }
        }
        // SAFETY: All six contiguous pages lie in the verified private DATA
        // lease. Only independent BSS buffers are used as destinations.
        let digest = unsafe { sample.read(&mut self.access, start) }?;
        Ok(loader_readonly_observation {
            base: address,
            caller_root: slot.caller_root,
            candidate_root: candidate.root_address().ok_or(native_status::denied)?,
            paths,
            digest,
            correlation,
        })
    }

    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    pub(in crate::arch::x86_64) fn complete_loader_readonly(
        &mut self,
        allocator: &frame_allocator<'_>,
        prepared: prepared_scheduler_call_reply<'_>,
        circles: &circle_table,
        binding: source_binding,
        incarnation: u64,
        prior: &loader_readonly_observation,
        bytes: &image,
        scratch: &mut [u8; 4096],
    ) -> Result<loader_readonly_observation, native_status> {
        let before = self.inspect_loader_readonly(
            allocator,
            lifetime_context {
                tasks: prepared.tasks(),
                scheduler: prepared.scheduler(),
                authorization: prepared.authorization(),
                binding,
                sequence: protection_sequence,
                incarnation,
            },
            circles,
            prior.base,
            readonly_sample::compare(bytes, scratch),
        )?;
        let slot = self.loader_mapping.as_ref().unwrap();
        let index = slot.caller_index;
        let frame = self.frame(index).map_err(|_| native_status::denied)?;
        if before != *prior
            || !self.frame_owned(index, frame)
            || prepared.transition().task() != slot.caller
            || prepared.transition().sequence() != before.correlation[3]
            || prepared.transition().context() != scheduler_context::saved
        {
            return Err(native_status::denied);
        }
        // SAFETY: Exact suspended frame, retained throughout this prepared call.
        let saved = unsafe { ptr::read(frame) };
        // No selection is possible until the complete transaction succeeds.
        // Any uncertain effect leaves the owner fenced and the leases intact.
        self.loader_mapping.as_mut().unwrap().resume = resume_phase::blocked;
        let result = self.reduce_private_permissions(allocator, prior, bytes, scratch);
        let after = match result {
            Ok(after) => after,
            Err(error) => {
                self.loader_mapping
                    .as_mut()
                    .unwrap()
                    .revoke_execute_resume();
                return Err(error);
            }
        };
        // SAFETY: No consumer has run since the original saved frame read.
        if frame_words(unsafe { ptr::read(frame) }) != frame_words(saved) {
            self.loader_mapping
                .as_mut()
                .unwrap()
                .revoke_execute_resume();
            return Err(native_status::denied);
        }
        prepared.commit();
        // SAFETY: Commit consumed the exact held authorization. The controller
        // verifies the complete returned frame before selecting the caller.
        unsafe { (*frame).accumulator = 0 };
        self.loader_mapping.as_mut().unwrap().resume = resume_phase::committed;
        Ok(after)
    }

    #[inline(never)]
    fn reduce_private_permissions(
        &mut self,
        allocator: &frame_allocator<'_>,
        prior: &loader_readonly_observation,
        bytes: &image,
        scratch: &mut [u8; 4096],
    ) -> Result<loader_readonly_observation, native_status> {
        let slot = self.loader_mapping.as_mut().unwrap();
        let caller = self.launches[slot.caller_index].as_ref().unwrap().mapping();
        let secondary = slot.anonymous.as_ref().unwrap();
        let primary = slot.graft.as_mut().unwrap();
        // SAFETY: The prepared reply holds the suspended caller. The independent
        // veil root, sole BSP, IF-clear and no-PCID/no-global controls hold from
        // authentication through the last readback. No alias or lease escapes.
        let installed = unsafe {
            primary.protect_readonly(
                caller,
                slot.owner.mapping(),
                secondary.graft.as_ref().unwrap(),
                secondary.owner.mapping(),
                allocator,
                &mut self.access,
                prior.base,
            )
        }
        .map_err(|_| native_status::bad_copy)?;
        // SAFETY: Flush all non-global translations before admission. No
        // asynchronous switch or user execution can intervene.
        unsafe { paging::write_cr3(paging::read_cr3()) };
        if !self.access.is_current() || !execute_controls_valid() {
            return Err(native_status::denied);
        }
        let after = self.sample_private_image(
            allocator,
            prior.base,
            prior.correlation,
            true,
            readonly_sample::compare(bytes, scratch),
        )?;
        if installed != after.paths
            || prior.caller_root != after.caller_root
            || prior.candidate_root != after.candidate_root
        {
            return Err(native_status::denied);
        }
        for (index, (mut old, new)) in prior.paths.into_iter().zip(after.paths).enumerate() {
            if (index as u64) < readonly_pages {
                old[3] &= !paging::writable;
            }
            if old != new {
                return Err(native_status::bad_copy);
            }
        }
        Ok(after)
    }
}

impl readonly_sample<'_> {
    /// # Safety
    /// All six pages belong to the authenticated inactive DATA lease.
    /// Neither buffer aliases the physical source or another active reader.
    unsafe fn read(
        self,
        access: &mut bootstrap_physical_access_group<3>,
        start: u64,
    ) -> Result<u64, native_status> {
        let mut digest = 0xcbf29ce484222325u64;
        let mut read_page = |index: usize, page: &mut [u8]| {
            let range = physical_range::new(start + index as u64 * page_size, page_size);
            // SAFETY: Each bounded page is part of the verified private span.
            if !unsafe { source_memory::read(access, range, page) } {
                return Err(native_status::bad_copy);
            }
            for byte in page {
                digest = (digest ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
            }
            Ok(())
        };
        match self {
            Self::capture(bytes) => {
                for (index, page) in bytes.chunks_exact_mut(4096).enumerate() {
                    if let Err(status) = read_page(index, page) {
                        clear(bytes);
                        return Err(status);
                    }
                }
            }
            Self::compare(bytes, scratch) => {
                let result = bytes
                    .chunks_exact(4096)
                    .enumerate()
                    .try_for_each(|(index, page)| {
                        read_page(index, scratch)?;
                        if page != scratch {
                            return Err(native_status::bad_copy);
                        }
                        Ok(())
                    });
                clear(scratch);
                result?;
            }
        }
        Ok(digest)
    }
}
