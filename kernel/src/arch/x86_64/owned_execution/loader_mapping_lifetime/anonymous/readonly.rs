//! Downgrade a prefix of an existing image without replacing any data frame.
//! Both backing owners use the same held-reply and byte verification rules.

use super::*;
use anomalous_veil_protocol::readonly_stage::readonly_pages;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::arch::x86_64) enum readonly_target {
    private,
    executable,
    interpreter,
}

impl readonly_target {
    pub(in crate::arch::x86_64) const fn sequence(self) -> u64 {
        match self {
            Self::private => protection_sequence,
            Self::executable => executable_sequence,
            Self::interpreter => interpreter_sequence,
        }
    }

    pub(in crate::arch::x86_64) const fn protected_pages(self) -> u64 {
        match self {
            Self::private => readonly_pages,
            Self::executable => 1,
            Self::interpreter => 2,
        }
    }

    // Earlier stops retain their full-image check where the writable tail
    // is still untouched. Past the stack reply, application startup can
    // legitimately mutate writable pages in any of the three images.
    pub(in crate::arch::x86_64) const fn terminal_bytes(self, pending: u64) -> usize {
        if matches!(self, Self::interpreter) || pending > stack_output_sequence {
            self.protected_pages() as usize * page_size as usize
        } else {
            self.image_bytes()
        }
    }

    pub(in crate::arch::x86_64) const fn image_bytes(self) -> usize {
        match self {
            Self::private => 6 * page_size as usize,
            Self::executable => 2 * page_size as usize,
            Self::interpreter => 4 * page_size as usize,
        }
    }
}

pub(in crate::arch::x86_64) enum readonly_sample<'a> {
    capture(&'a mut [u8]),
    compare(&'a [u8], &'a mut [u8; 4096]),
    terminal(&'a [u8], &'a mut [u8; 4096]),
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum image_paths {
    private([[u64; 4]; 6]),
    executable([[u64; 4]; 2]),
    interpreter([[u64; 4]; 4]),
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::arch::x86_64) struct loader_readonly_observation {
    pub base: u64,
    pub caller_root: u64,
    pub candidate_root: Option<u64>,
    paths: image_paths,
    pub digest: u64,
    pub protected_digest: u64,
    pub correlation: [u64; 4],
}

pub(in crate::arch::x86_64) struct readonly_restoration {
    pub executable: [[u64; 4]; 2],
    pub interpreter: Option<[[u64; 4]; 4]>,
}

impl loader_readonly_observation {
    pub(in crate::arch::x86_64) fn paths(&self) -> &[[u64; 4]] {
        match &self.paths {
            image_paths::private(paths) => paths,
            image_paths::executable(paths) => paths,
            image_paths::interpreter(paths) => paths,
        }
    }

    pub(in crate::arch::x86_64) fn target(&self) -> readonly_target {
        match self.paths {
            image_paths::private(_) => readonly_target::private,
            image_paths::executable(_) => readonly_target::executable,
            image_paths::interpreter(_) => readonly_target::interpreter,
        }
    }
}

impl owned_execution_group<3> {
    #[inline(never)]
    pub(in crate::arch::x86_64) fn inspect_loader_readonly(
        &mut self,
        allocator: &frame_allocator<'_>,
        context: lifetime_context<'_>,
        circles: &circle_table,
        target: readonly_target,
        address: u64,
        sample: readonly_sample<'_>,
    ) -> Result<loader_readonly_observation, native_status> {
        if !(target.sequence()..=retirement_sequence).contains(&context.sequence)
            || matches!(sample, readonly_sample::terminal(..))
                != (context.sequence > target.sequence())
        {
            return Err(native_status::invalid);
        }
        if let readonly_sample::terminal(bytes, _) = &sample
            && bytes.len() != target.terminal_bytes(context.sequence)
        {
            return Err(native_status::invalid);
        }
        self.authenticated_overlay(allocator, &context, circles)?;
        let slot = self.loader_mapping.as_ref().unwrap();
        let write = slot.write.as_ref().ok_or(native_status::denied)?;
        let correlation = context.authorization.correlation_words();
        if !write.precedes(context.sequence, correlation) {
            return Err(native_status::invalid);
        }
        self.sample_readonly_image(
            allocator,
            target,
            address,
            correlation,
            context.sequence > target.sequence(),
            sample,
        )
    }

    // Authenticate all three owners on each walk. For both launch regions the
    // original caller supplies DATA, while libc still has to be protected.
    #[inline(never)]
    fn sample_readonly_image(
        &mut self,
        allocator: &frame_allocator<'_>,
        target: readonly_target,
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
        let (request, _) = slot
            .write
            .as_ref()
            .ok_or(native_status::denied)?
            .zero_predecessor();
        // SAFETY: The independent veil root is active. The composed caller
        // and both candidates stay inactive, leased and fenced against use.
        let private = unsafe {
            overlay.observe_private_write(view, allocator, &mut self.access, request.base())
        }
        .map_err(|_| native_status::bad_copy)?;
        if target != readonly_target::private
            && private[..readonly_pages as usize]
                .iter()
                .any(|path| path[3] & paging::writable != 0)
        {
            return Err(native_status::denied);
        }
        let (paths, candidate_root, start) = match target {
            readonly_target::private => {
                let candidate = slot.owner.mapping();
                let data = candidate.data_range(0).ok_or(native_status::denied)?;
                let offset = address
                    .checked_sub(slot.creation.base())
                    .ok_or(native_status::invalid)?;
                if request.base() != address
                    || request.byte_length() != target.image_bytes() as u64
                    || offset
                        .checked_add(request.byte_length())
                        .is_none_or(|end| end > data.length)
                {
                    return Err(native_status::denied);
                }
                let start = data.base.checked_add(offset).ok_or(native_status::denied)?;
                let root = candidate.root_address().ok_or(native_status::denied)?;
                (image_paths::private(private), Some(root), start)
            }
            readonly_target::executable => {
                // SAFETY: The composition check just verified this caller's
                // leases. The whole two-page DATA region must start here.
                let paths = unsafe { caller.observe_caller_readonly(address, &mut self.access) }
                    .map_err(|_| native_status::bad_copy)?;
                (
                    image_paths::executable(paths),
                    None,
                    paging::entry_address(paths[0][3]),
                )
            }
            readonly_target::interpreter => {
                // SAFETY: The composition check just verified this caller's
                // leases. The whole four-page DATA region must start here.
                let paths =
                    unsafe { caller.observe_interpreter_readonly(address, &mut self.access) }
                        .map_err(|_| native_status::bad_copy)?;
                (
                    image_paths::interpreter(paths),
                    None,
                    paging::entry_address(paths[0][3]),
                )
            }
        };
        let mut observed = loader_readonly_observation {
            base: address,
            caller_root: slot.caller_root,
            candidate_root,
            paths,
            digest: 0,
            protected_digest: 0,
            correlation,
        };
        for (index, path) in observed.paths().iter().enumerate() {
            let permissions = paging::effective_permissions_from_path(path);
            if !permissions.present
                || !permissions.user
                || permissions.executable
                || permissions.writable != (!protected || index as u64 >= target.protected_pages())
                || paging::entry_address(path[3]) != start + index as u64 * page_size
            {
                return Err(native_status::denied);
            }
        }
        // SAFETY: The complete contiguous span belongs to the verified DATA
        // lease. Only independent BSS buffers are used as destinations.
        (observed.digest, observed.protected_digest) =
            unsafe { sample.read(&mut self.access, start, target) }?;
        Ok(observed)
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
        bytes: &[u8],
        scratch: &mut [u8; 4096],
    ) -> Result<loader_readonly_observation, native_status> {
        let before = self.inspect_loader_readonly(
            allocator,
            lifetime_context {
                tasks: prepared.tasks(),
                scheduler: prepared.scheduler(),
                authorization: prepared.authorization(),
                binding,
                sequence: prior.target().sequence(),
                incarnation,
            },
            circles,
            prior.target(),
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
        let result = self.reduce_image_permissions(allocator, prior, bytes, scratch);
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
    fn reduce_image_permissions(
        &mut self,
        allocator: &frame_allocator<'_>,
        prior: &loader_readonly_observation,
        bytes: &[u8],
        scratch: &mut [u8; 4096],
    ) -> Result<loader_readonly_observation, native_status> {
        let slot = self.loader_mapping.as_mut().unwrap();
        let launch = self.launches[slot.caller_index].as_mut().unwrap();
        let installed = match prior.target() {
            readonly_target::private => {
                let secondary = slot.anonymous.as_ref().unwrap();
                let primary = slot.graft.as_mut().unwrap();
                // SAFETY: The prepared reply holds the suspended caller under
                // the independent veil root with IF clear and NMI masked.
                let paths = unsafe {
                    primary.protect_readonly(
                        launch.mapping(),
                        slot.owner.mapping(),
                        secondary.graft.as_ref().unwrap(),
                        secondary.owner.mapping(),
                        allocator,
                        &mut self.access,
                        prior.base,
                    )
                }
                .map_err(|_| native_status::bad_copy)?;
                image_paths::private(paths)
            }
            readonly_target::executable => {
                // SAFETY: The same prepared reply fences all selection. The
                // retained launch keeps its root, DATA and frames throughout.
                let caller =
                    unsafe { launch.committed_mapping_mut() }.map_err(|_| native_status::denied)?;
                let paths = unsafe { caller.protect_caller_readonly(prior.base, &mut self.access) }
                    .map_err(|_| native_status::bad_copy)?;
                image_paths::executable(paths)
            }
            readonly_target::interpreter => {
                // SAFETY: The same prepared reply fences all selection. The
                // retained launch keeps its root, DATA and frames throughout.
                let caller =
                    unsafe { launch.committed_mapping_mut() }.map_err(|_| native_status::denied)?;
                let paths =
                    unsafe { caller.protect_interpreter_readonly(prior.base, &mut self.access) }
                        .map_err(|_| native_status::bad_copy)?;
                image_paths::interpreter(paths)
            }
        };
        // SAFETY: Flush all non-global translations before admission. No
        // asynchronous switch or user execution can intervene.
        unsafe { paging::write_cr3(paging::read_cr3()) };
        if !self.access.is_current() || !execute_controls_valid() {
            return Err(native_status::denied);
        }
        let after = self.sample_readonly_image(
            allocator,
            prior.target(),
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
        for (index, (mut old, new)) in prior
            .paths()
            .iter()
            .copied()
            .zip(after.paths().iter().copied())
            .enumerate()
        {
            if (index as u64) < prior.target().protected_pages() {
                old[3] &= !paging::writable;
            }
            if old != new {
                return Err(native_status::bad_copy);
            }
        }
        Ok(after)
    }

    /// Restore launch leaves in reverse order before the original-tree check.
    ///
    /// # Safety
    /// All tasks are irrevocably terminal on the independent bootstrap root.
    /// The anonymous graft has already been detached. Keep the remaining
    /// owners fenced on every error and through primary withdrawal.
    #[inline(never)]
    pub(in crate::arch::x86_64) unsafe fn withdraw_loader_launch_readonly(
        &mut self,
        allocator: &frame_allocator<'_>,
        terminal: &loader_readonly_observation,
        interpreter: Option<&loader_readonly_observation>,
    ) -> Result<readonly_restoration, native_status> {
        let image_paths::executable(mut expected) = terminal.paths else {
            return Err(native_status::invalid);
        };
        if !self.anonymous_terminal_context() {
            return Err(native_status::denied);
        }
        let slot = self.loader_mapping.as_mut().ok_or(native_status::denied)?;
        if slot.anonymous.is_some()
            || !slot.resume_committed()
            || slot.caller_root != terminal.caller_root
            || allocator.accounting() != slot.live
        {
            return Err(native_status::denied);
        }
        slot.resume = resume_phase::revoked;
        let primary = slot.graft.as_ref().ok_or(native_status::denied)?;
        let candidate = slot.owner.mapping();
        let launch = self.launches[slot.caller_index]
            .as_mut()
            .ok_or(native_status::denied)?;
        // SAFETY: The committed launch remains inactive under the independent
        // bootstrap alias. No task or continuation may be selected again.
        let caller =
            unsafe { launch.committed_mapping_mut() }.map_err(|_| native_status::denied)?;
        if unsafe { primary.verify_hardware_use(caller, candidate, allocator, &mut self.access) }
            != Ok(terminal.caller_root)
            || unsafe { caller.observe_caller_readonly(terminal.base, &mut self.access) }
                != Ok(expected)
        {
            return Err(native_status::bad_copy);
        }
        let restored_interpreter = if let Some(observed) = interpreter {
            let image_paths::interpreter(mut paths) = observed.paths else {
                return Err(native_status::invalid);
            };
            if observed.caller_root != terminal.caller_root
                || terminal.correlation != observed.correlation
                || unsafe { caller.observe_interpreter_readonly(observed.base, &mut self.access) }
                    != Ok(paths)
            {
                return Err(native_status::bad_copy);
            }
            for path in &mut paths[..readonly_target::interpreter.protected_pages() as usize] {
                path[3] |= paging::writable;
            }
            // SAFETY: All users are terminal. Restore the newer reduction first
            // and verify the older one and its neighbour are still intact.
            if unsafe { caller.withdraw_interpreter_readonly(observed.base, &mut self.access) }
                != Ok(paths)
                || unsafe { caller.observe_caller_readonly(terminal.base, &mut self.access) }
                    != Ok(expected)
                || unsafe {
                    primary.verify_hardware_use(caller, candidate, allocator, &mut self.access)
                } != Ok(terminal.caller_root)
            {
                return Err(native_status::bad_copy);
            }
            Some(paths)
        } else {
            None
        };
        expected[0][3] |= paging::writable;
        // SAFETY: The verified terminal leaf belongs to this fenced caller.
        // Restore only W and flush non-global translations before rechecking.
        let restored = unsafe { caller.withdraw_caller_readonly(terminal.base, &mut self.access) }
            .map_err(|_| native_status::bad_copy)?;
        unsafe { paging::write_cr3(paging::read_cr3()) };
        if restored != expected
            || !self.access.is_current()
            || !execute_controls_valid()
            || unsafe {
                primary.verify_hardware_use(caller, candidate, allocator, &mut self.access)
            } != Ok(terminal.caller_root)
            || unsafe { caller.observe_caller_readonly(terminal.base, &mut self.access) }
                != Ok(expected)
        {
            return Err(native_status::bad_copy);
        }
        if let Some(observed) = interpreter
            && unsafe { caller.observe_interpreter_readonly(observed.base, &mut self.access) }
                .map_err(|_| native_status::bad_copy)?
                != restored_interpreter.ok_or(native_status::invalid)?
        {
            return Err(native_status::bad_copy);
        }
        Ok(readonly_restoration {
            executable: restored,
            interpreter: restored_interpreter,
        })
    }
}

impl readonly_sample<'_> {
    /// # Safety
    /// All pages in the exact span belong to the authenticated inactive DATA lease.
    /// Neither buffer aliases the physical source or another active reader.
    unsafe fn read(
        self,
        access: &mut bootstrap_physical_access_group<3>,
        start: u64,
        target: readonly_target,
    ) -> Result<(u64, u64), native_status> {
        let supplied = match &self {
            Self::capture(bytes) => bytes.len(),
            Self::compare(bytes, _) | Self::terminal(bytes, _) => bytes.len(),
        };
        let protected = target.protected_pages() as usize * page_size as usize;
        if supplied != target.image_bytes()
            && !(matches!(self, Self::terminal(..)) && supplied == protected)
        {
            return Err(native_status::invalid);
        }
        let mut protected_digest = 0;
        let mut digest = 0xcbf29ce484222325u64;
        let mut read_page = |index: usize, page: &mut [u8]| {
            let range = physical_range::new(start + index as u64 * page_size, page_size);
            // SAFETY: Each bounded page is part of the verified private span.
            if !unsafe { source_memory::read(access, range, page) } {
                return Err(native_status::bad_copy);
            }
            for byte in page.iter() {
                digest = (digest ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
            }
            if (index + 1) * page.len() == protected {
                protected_digest = digest;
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
            Self::compare(bytes, scratch) | Self::terminal(bytes, scratch) => {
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
        Ok((digest, protected_digest))
    }
}
