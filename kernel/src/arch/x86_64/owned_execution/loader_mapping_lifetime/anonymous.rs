//! Sealed anonymous allocations. Publish in order and retire the newest owner first.

use super::execute::execute_controls_valid;
use super::*;
use crate::arch::x86_64::linux_loader_reply::{
    cat_last_call, echo_last_call, follows_mapping, frame_words, returned_frame,
};
use crate::arch::x86_64::owned_mapping::pdpt_graft::anonymous::{
    anonymous_graft, copy_origin, owners,
};
use crate::arch::x86_64::owned_mapping::pdpt_graft::{graft_error, graft_phase};
use crate::arch::x86_64::owned_mapping::{checked_copy_spans, mapping_memory};
use crate::arch::x86_64::owned_source::source_memory;
use crate::scheduler::{prepared_scheduler_call_reply, scheduler_context, scheduler_dispatch};
use anomalous_veil_protocol::source_read::source_binding;

pub(in crate::arch::x86_64) const loader_anonymous_base: u64 = 5 << 30;
const anonymous_bytes: u64 = 2 * page_size;
const anonymous_sequence: u64 = 17;
pub(in crate::arch::x86_64) const loader_heap_sequence: u64 = 31;
pub(in crate::arch::x86_64) const loader_heap_base: u64 = 6 << 30;
pub(in crate::arch::x86_64) const loader_heap_bytes: u64 = 1 << 20;
const fs_window_bytes: u64 = 24;
const word_sequence: u64 = anonymous_sequence + 2;
const head_sequence: u64 = word_sequence + 1;
const protection_sequence: u64 = head_sequence + 2;
const executable_sequence: u64 = protection_sequence + 1;
const interpreter_sequence: u64 = executable_sequence + 1;
const stack_output_sequence: u64 = interpreter_sequence + 1;
// Keep each build's retained mapping window bounded by its final held call.
const retirement_sequence: u64 = if cfg!(feature = "linux_loader_echo_test") {
    echo_last_call
} else if cfg!(feature = "linux_loader_cat_test") {
    cat_last_call
} else {
    stack_output_sequence + 1
};

mod readonly;
pub(in crate::arch::x86_64) use readonly::{
    loader_readonly_observation, readonly_restoration, readonly_sample, readonly_target,
};
const retirement_word_bytes: usize = 4;
const retirement_head_bytes: usize = 24;
const anonymous_budget: runtime_budget = runtime_budget {
    virtual_pages: 2,
    data_pages: 2,
    table_frames: 4,
};

pub(in crate::arch::x86_64) struct loader_anonymous_context<'a> {
    pub sequence: u64,
    pub incarnation: u64,
    pub binding: source_binding,
    pub close_correlation: [u64; 4],
    pub byte_length: u64,
    pub result_base: u64,
    pub zero: &'a loader_zero_observation,
}

#[derive(Default)]
pub(in crate::arch::x86_64) struct loader_anonymous_observation {
    pub sequence: u64,
    pub close_correlation: [u64; 4],
    pub correlation: [u64; 4],
    pub caller_root: u64,
    pub candidate_root: u64,
    pub base: u64,
    pub byte_length: u64,
    pub data_physical_base: u64,
    pub data_pages: u64,
    pub table_frames: u64,
    pub leases: u64,
    pub verified_zero_bytes: u64,
    pub zero_fnv64: u64,
    pub parent_before: u64,
    pub parent_ready: u64,
    pub paths: [[u64; 4]; 2],
    pub prior_source_fnv64: u64,
    pub prior_paths: [[u64; 4]; 6],
}

pub(in crate::arch::x86_64) struct loader_anonymous_terminal_observation {
    pub parent_terminal: u64,
    pub paths: [[u64; 4]; 2],
    pub data_fnv64: u64,
    pub nonzero_bytes: u64,
    pub seam: [u8; 8],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::arch::x86_64) struct loader_address_observation {
    pub base: u64,
    pub caller_root: u64,
    pub candidate_root: u64,
    pub data_physical_base: u64,
    pub physical_address: u64,
    pub path: [u64; 4],
}

pub(in crate::arch::x86_64) type loader_fs_observation = loader_address_observation;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::arch::x86_64) struct loader_registration_observation<const byte_count: usize> {
    pub owner: loader_address_observation,
    pub bytes: [u8; byte_count],
    pub correlation: [u64; 4],
}

pub(in crate::arch::x86_64) type loader_word_observation =
    loader_registration_observation<retirement_word_bytes>;
pub(in crate::arch::x86_64) type loader_head_observation =
    loader_registration_observation<retirement_head_bytes>;

pub(super) struct loader_anonymous_state {
    owner: runtime_mapping<()>,
    graft: Option<anonymous_graft>,
    live: frame_accounting,
    correlation: [u64; 4],
    circle_attached: bool,
    committed: bool,
}

impl loader_anonymous_state {
    pub(super) fn committed(&self) -> bool {
        self.committed
            && self.circle_attached
            && self.owner.phase() == runtime_phase::published
            && self
                .graft
                .as_ref()
                .is_some_and(|graft| graft.phase() == graft_phase::published)
    }
}

impl retained_mapping {
    pub(in crate::arch::x86_64) fn anonymous_attached(&self) -> bool {
        self.anonymous
            .as_ref()
            .is_some_and(|state| state.circle_attached)
    }

    pub(in crate::arch::x86_64) fn heap_attached(&self) -> bool {
        self.heap
            .as_ref()
            .is_some_and(|state| state.circle_attached)
    }

    fn newest(&self) -> Option<&loader_anonymous_state> {
        self.heap.as_ref().or(self.anonymous.as_ref())
    }

    pub(in crate::arch::x86_64) unsafe fn verify_anonymous_selection(
        &self,
        base: &staged_mapping,
        memory: &mut impl mapping_memory,
    ) -> Option<Result<u64, graft_error>> {
        let state = self.newest()?;
        Some((|| {
            if !state.committed() {
                return Err(graft_error::invalid_state);
            }
            let view = composition(base, self)?;
            // SAFETY: Exact retained callers and admitted ownership remain live.
            unsafe { state.graft.as_ref().unwrap().verify_selection(view, memory) }
        })())
    }

    pub(in crate::arch::x86_64) unsafe fn preflight_anonymous_copy<'a>(
        &'a self,
        base: &'a staged_mapping,
        memory: &mut impl mapping_memory,
        inactive_root: Option<u64>,
        direction: copy_direction,
        address: u64,
        length: usize,
    ) -> Option<Result<checked_copy_spans<'a>, user_copy_error>> {
        let state = self.newest()?;
        Some((|| {
            if !state.committed() {
                return Err(user_copy_error::owner_unavailable);
            }
            let view = composition(base, self).map_err(|_| user_copy_error::owner_unavailable)?;
            let origin =
                inactive_root.map_or(copy_origin::current_caller, copy_origin::suspended_under);
            // SAFETY: Caller authenticated the exact current or suspended task;
            // the returned spans borrow all actual owners until alias use ends.
            unsafe {
                state
                    .graft
                    .as_ref()
                    .unwrap()
                    .preflight_user_copy(view, memory, origin, direction, address, length)
            }
        })())
    }
}

impl loader_anonymous_state {
    fn admitted(&self) -> Result<(&anonymous_graft, &staged_mapping), graft_error> {
        if !self.committed() {
            return Err(graft_error::invalid_state);
        }
        Ok((self.graft.as_ref().unwrap(), self.owner.mapping()))
    }
}

fn composition<'a>(
    base: &'a staged_mapping,
    slot: &'a retained_mapping,
) -> Result<owners<'a>, graft_error> {
    let thread = slot
        .anonymous
        .as_ref()
        .ok_or(graft_error::invalid_state)?
        .admitted()?;
    let (anonymous, older) = if let Some(heap) = &slot.heap {
        (heap.admitted()?.1, Some(thread))
    } else {
        (thread.1, None)
    };
    Ok(owners {
        caller: base,
        primary: slot.graft.as_ref().ok_or(graft_error::invalid_state)?,
        primary_mapping: slot.owner.mapping(),
        anonymous,
        #[cfg(any(test, feature = "android_linker_test"))]
        oldest: None,
        older,
    })
}

fn ordered(previous: [u64; 4], next: [u64; 4]) -> bool {
    previous[..2] == next[..2]
        && previous[3].checked_add(1) == Some(next[2])
        && next[2].checked_add(1) == Some(next[3])
}

impl owned_execution_group<3> {
    /// Verify the observed FS-relative window in the exact anonymous mapping.
    /// This records only inert geometry; the prepared scheduler reply must
    /// repeat the verification before consuming the native TLS proposal.
    #[inline(never)]
    pub(in crate::arch::x86_64) fn inspect_loader_fs_base(
        &mut self,
        allocator: &frame_allocator<'_>,
        context: lifetime_context<'_>,
        circles: &circle_table,
        base: u64,
    ) -> Result<loader_fs_observation, native_status> {
        if context.sequence != anonymous_sequence + 1 {
            return Err(native_status::invalid);
        }
        self.inspect_anonymous_window(allocator, &context, circles, base, fs_window_bytes, 1)
    }

    /// Capture the exact writable word under registration or its subsequent
    /// retirement call. The receipt carries no memory or scheduler authority.
    #[inline(never)]
    pub(in crate::arch::x86_64) fn inspect_loader_retirement_word(
        &mut self,
        allocator: &frame_allocator<'_>,
        context: lifetime_context<'_>,
        circles: &circle_table,
        address: u64,
    ) -> Result<loader_word_observation, native_status> {
        if !(word_sequence..=retirement_sequence).contains(&context.sequence) {
            return Err(native_status::invalid);
        }
        self.inspect_registration(
            allocator,
            context,
            circles,
            address,
            retirement_word_bytes as u64,
        )
    }

    /// Sample only the fixed head. Its contents never authorize a second read.
    #[inline(never)]
    pub(in crate::arch::x86_64) fn inspect_loader_retirement_head(
        &mut self,
        allocator: &frame_allocator<'_>,
        context: lifetime_context<'_>,
        circles: &circle_table,
        address: u64,
    ) -> Result<loader_head_observation, native_status> {
        if !(head_sequence..=retirement_sequence).contains(&context.sequence) {
            return Err(native_status::invalid);
        }
        self.inspect_registration(allocator, context, circles, address, 8)
    }

    fn inspect_registration<const byte_count: usize>(
        &mut self,
        allocator: &frame_allocator<'_>,
        context: lifetime_context<'_>,
        circles: &circle_table,
        address: u64,
        alignment: u64,
    ) -> Result<loader_registration_observation<byte_count>, native_status> {
        let owner = self.inspect_anonymous_window(
            allocator,
            &context,
            circles,
            address,
            byte_count as u64,
            alignment,
        )?;
        let mut bytes = [0; byte_count];
        let range = physical_range::new(owner.physical_address, byte_count as u64);
        // SAFETY: The suspended caller and bound DATA lease cover the entire
        // single-page window. No scheduler, root or mapping operation intervenes.
        if !unsafe { source_memory::read(&mut self.access, range, &mut bytes) } {
            return Err(native_status::bad_copy);
        }
        Ok(loader_registration_observation {
            owner,
            bytes,
            correlation: context.authorization.correlation_words(),
        })
    }

    #[inline(never)]
    fn inspect_anonymous_window(
        &mut self,
        allocator: &frame_allocator<'_>,
        context: &lifetime_context<'_>,
        circles: &circle_table,
        base: u64,
        length: u64,
        alignment: u64,
    ) -> Result<loader_address_observation, native_status> {
        let caller = self.authenticated_overlay(allocator, context, circles)?;
        let slot = self.loader_mapping.as_ref().unwrap();
        let state = slot.anonymous.as_ref().unwrap();
        let graft = state.graft.as_ref().ok_or(native_status::denied)?;
        let offset = graft
            .single_page_offset(base, length, alignment)
            .ok_or(native_status::invalid)?;
        let candidate = state.owner.mapping();
        let data = candidate.data_range(0).ok_or(native_status::denied)?;
        let candidate_root = candidate.root_address().ok_or(native_status::denied)?;
        let original = self.launches[caller].as_ref().unwrap().mapping();
        let view = composition(original, slot).map_err(|_| native_status::denied)?;
        // SAFETY: The authenticated independent veil root owns this named
        // interval, with the caller and both private candidate roots inactive.
        let overlay = slot.newest().unwrap().graft.as_ref().unwrap();
        let paths = unsafe { overlay.observe_thread_pages(view, &mut self.access) }
            .map_err(|_| native_status::bad_copy)?;
        let path = paths[(offset / page_size) as usize];
        let physical_address = data.base.checked_add(offset).ok_or(native_status::denied)?;
        let permissions = paging::effective_permissions_from_path(&path);
        if data.length != anonymous_bytes
            || !permissions.present
            || !permissions.user
            || !permissions.writable
            || permissions.executable
            || paging::entry_address(path[3]) != physical_address & !(page_size - 1)
        {
            return Err(native_status::denied);
        }
        Ok(loader_address_observation {
            base,
            caller_root: slot.caller_root,
            candidate_root,
            data_physical_base: data.base,
            physical_address,
            path,
        })
    }

    #[inline(never)]
    // Both the thread data and the earlier private libc mapping are now
    // reached through the same live two-graft caller. Authenticate every
    // lease and the exact scheduler hop before observing either one.
    fn authenticated_overlay(
        &self,
        allocator: &frame_allocator<'_>,
        context: &lifetime_context<'_>,
        circles: &circle_table,
    ) -> Result<usize, native_status> {
        let steps = context
            .sequence
            .checked_sub(anonymous_sequence)
            .filter(|steps| (1..=retirement_sequence - anonymous_sequence).contains(steps))
            .ok_or(native_status::invalid)?;
        if !execute_controls_valid() || !self.access.is_current() || !self.current_stack_is_owned()
        {
            return Err(native_status::denied);
        }
        let (caller, _) = self
            .suspended_caller_index(
                context.tasks,
                circles,
                context.scheduler,
                context.authorization,
            )
            .map_err(|_| native_status::denied)?;
        let slot = self.loader_mapping.as_ref().ok_or(native_status::denied)?;
        let state = slot.anonymous.as_ref().ok_or(native_status::denied)?;
        let correlation = context.authorization.correlation_words();
        if !slot.attached_to(
            context.authorization.caller(),
            caller,
            self.root(caller).unwrap_or(0),
        ) || slot.veil != context.authorization.veil()
            || slot.binding != context.binding
            || slot.incarnation != context.incarnation
            || !slot.resume_committed()
            || !follows_mapping(state.correlation, correlation, steps)
            || allocator.accounting() != slot.newest().unwrap().live
            || match &slot.heap {
                Some(heap) => !context
                    .sequence
                    .checked_sub(loader_heap_sequence)
                    .is_some_and(|distance| {
                        follows_mapping(heap.correlation, correlation, distance)
                    }),
                None => context.sequence > loader_heap_sequence,
            }
        {
            return Err(native_status::denied);
        }
        let candidate = state.owner.mapping();
        let original = self.launches[caller].as_ref().unwrap().mapping();
        let view = composition(original, slot).map_err(|_| native_status::denied)?;
        view.verify_leases(allocator)
            .map_err(|_| native_status::denied)?;
        slot.owner
            .backing()
            .verify_retained_binding(allocator)
            .map_err(|_| native_status::denied)?;
        let zero = slot.zero.as_ref().ok_or(native_status::denied)?;
        zero.backing
            .verify_additional_owner(slot.owner.mapping(), candidate, allocator)
            .map_err(|_| native_status::denied)?;
        if let Some(heap) = &slot.heap {
            zero.backing
                .verify_additional_owner(slot.owner.mapping(), heap.owner.mapping(), allocator)
                .map_err(|_| native_status::denied)?;
        }
        Ok(caller)
    }

    #[inline(never)]
    fn anonymous_plan(
        &self,
        context: lifetime_context<'_>,
        circles: &circle_table,
        close_correlation: [u64; 4],
        byte_length: u64,
    ) -> Result<(usize, runtime_plan), native_status> {
        if context.sequence != anonymous_sequence || byte_length != anonymous_bytes {
            return Err(native_status::invalid);
        }
        if !execute_controls_valid() || !self.access.is_current() || !self.current_stack_is_owned()
        {
            return Err(native_status::denied);
        }
        let (caller, _) = self
            .suspended_caller_index(
                context.tasks,
                circles,
                context.scheduler,
                context.authorization,
            )
            .map_err(|_| native_status::denied)?;
        let slot = self.loader_mapping.as_ref().ok_or(native_status::denied)?;
        let zero = slot.zero.as_ref().ok_or(native_status::denied)?;
        let correlation = context.authorization.correlation_words();
        if !slot.attached_to(
            context.authorization.caller(),
            caller,
            self.root(caller).unwrap_or(0),
        ) || slot.veil != context.authorization.veil()
            || slot.incarnation != context.incarnation
            || slot.binding != context.binding
            || !slot.inspected
            || !slot.owner.backing().is_ready()
            || !slot.resume_committed()
            || slot.anonymous.is_some()
            || !zero.committed
            || zero.request.sequence() != anonymous_sequence - 2
            || !ordered(zero.correlation, close_correlation)
            || !ordered(close_correlation, correlation)
        {
            return Err(native_status::denied);
        }
        let base = self.launches[caller].as_ref().unwrap().mapping();
        let plan = runtime_plan::place_anonymous(
            base.plan(),
            &[slot.owner.geometry()],
            loader_anonymous_base..loader_anonymous_base + (1 << 30),
            byte_length,
            anonymous_budget,
        )
        .map_err(|_| native_status::exhausted)?;
        Ok((caller, plan))
    }

    pub(in crate::arch::x86_64) fn plan_loader_anonymous(
        &self,
        context: lifetime_context<'_>,
        circles: &circle_table,
        close_correlation: [u64; 4],
        byte_length: u64,
    ) -> Result<u64, native_status> {
        self.anonymous_plan(context, circles, close_correlation, byte_length)
            .map(|(_, plan)| plan.geometry().start())
    }

    /// Retain ownership before allocation, attach before publication, and admit
    /// use only through the real prepared reply for the authenticated caller.
    #[inline(never)]
    pub(in crate::arch::x86_64) fn complete_loader_anonymous(
        &mut self,
        allocator: &mut frame_allocator<'_>,
        prepared: prepared_scheduler_call_reply<'_>,
        circles: &mut circle_table,
        context: loader_anonymous_context<'_>,
        scratch: (&mut [u8; 4096], &mut [u8; 4096]),
        observation: &mut loader_anonymous_observation,
    ) -> Result<scheduler_dispatch, native_status> {
        *observation = loader_anonymous_observation::default();
        let result = self.complete_anonymous_inner(
            allocator,
            prepared,
            circles,
            context,
            (&mut *scratch.0, &mut *scratch.1),
            observation,
        );
        clear(scratch.0);
        clear(scratch.1);
        if result.is_err() {
            *observation = loader_anonymous_observation::default();
        }
        result
    }

    #[inline(never)]
    fn complete_anonymous_inner(
        &mut self,
        allocator: &mut frame_allocator<'_>,
        prepared: prepared_scheduler_call_reply<'_>,
        circles: &mut circle_table,
        context: loader_anonymous_context<'_>,
        scratch: (&mut [u8; 4096], &mut [u8; 4096]),
        observation: &mut loader_anonymous_observation,
    ) -> Result<scheduler_dispatch, native_status> {
        let lifetime = lifetime_context {
            tasks: prepared.tasks(),
            scheduler: prepared.scheduler(),
            authorization: prepared.authorization(),
            binding: context.binding,
            sequence: context.sequence,
            incarnation: context.incarnation,
        };
        let heap = context.sequence == loader_heap_sequence;
        let (caller, plan) = if heap {
            let caller = self.authenticated_overlay(allocator, &lifetime, circles)?;
            let slot = self.loader_mapping.as_ref().unwrap();
            let thread = slot.anonymous.as_ref().unwrap();
            if !cfg!(any(
                feature = "linux_loader_echo_test",
                feature = "linux_loader_cat_test"
            )) || slot.heap.is_some()
                || context.byte_length != loader_heap_bytes
                || !ordered(
                    context.close_correlation,
                    lifetime.authorization.correlation_words(),
                )
            {
                return Err(native_status::denied);
            }
            let pages = loader_heap_bytes / page_size;
            let plan = runtime_plan::place_anonymous(
                self.launches[caller].as_ref().unwrap().mapping().plan(),
                &[slot.owner.geometry(), thread.owner.geometry()],
                loader_heap_base..loader_heap_base + loader_heap_bytes,
                loader_heap_bytes,
                runtime_budget {
                    virtual_pages: pages,
                    data_pages: pages,
                    table_frames: 4,
                },
            )
            .map_err(|_| native_status::exhausted)?;
            (caller, plan)
        } else {
            self.anonymous_plan(
                lifetime,
                circles,
                context.close_correlation,
                context.byte_length,
            )?
        };
        let geometry = plan.geometry();
        let correlation = prepared.authorization().correlation_words();
        let slot = self.loader_mapping.as_ref().unwrap();
        let frame = self.frame(caller).map_err(|_| native_status::denied)?;
        if geometry.start() != context.result_base
            || geometry.start()
                != if heap {
                    loader_heap_base
                } else {
                    loader_anonymous_base
                }
            || allocator.accounting() != slot.newest().map_or(slot.live, |state| state.live)
            || !self.frame_owned(caller, frame)
            || prepared.transition().task() != slot.caller
            || prepared.transition().sequence() != correlation[3]
            || prepared.transition().context() != scheduler_context::saved
            || scratch
                .0
                .iter()
                .chain(scratch.1.iter())
                .any(|&byte| byte != 0)
        {
            return Err(native_status::denied);
        }
        // SAFETY: The exact caller frame is sealed and held by the scheduler.
        let before = unsafe { ptr::read(frame) };
        let prior = if heap {
            // The overlay check and publication walk cover the relocated
            // image. Its earlier zero-fill snapshot predates relocation.
            None
        } else {
            Some(self.inspect_loader_zero_terminal(
                allocator,
                (&mut *scratch.0, &mut *scratch.1),
                context.zero,
            )?)
        };
        let slot = self.loader_mapping.as_mut().unwrap();
        let base = self.launches[caller].as_ref().unwrap().mapping();
        let source = slot
            .owner
            .backing()
            .reader()
            .map_err(|_| native_status::denied)?
            .verified_retained_range(allocator)
            .map_err(|_| native_status::denied)?;
        let (destination, older, before_live) = if heap {
            let thread = slot.anonymous.as_ref().unwrap();
            (
                &mut slot.heap,
                Some(thread.admitted().map_err(|_| native_status::denied)?),
                thread.live,
            )
        } else {
            (&mut slot.anonymous, None, slot.live)
        };
        *destination = Some(loader_anonymous_state {
            owner: runtime_mapping::new(plan, ()),
            graft: None,
            live: before_live,
            correlation,
            circle_attached: false,
            committed: false,
        });
        let secondary = destination.as_mut().unwrap();
        let mut zero_fnv64 = 0;
        // SAFETY: The actual aggregate retained the isolated owner before any
        // allocation. Its full data lease is independently read and verified.
        unsafe {
            secondary
                .owner
                .prepare(allocator, &mut self.access, |candidate, _, memory| {
                    let Some(range) = candidate.data_range(0) else {
                        return false;
                    };
                    let Ok(sample) = sample_data(memory, range, context.byte_length, scratch.0)
                    else {
                        return false;
                    };
                    zero_fnv64 = sample.data_fnv64;
                    sample.nonzero_bytes == 0
                })
        }
        .map_err(|_| native_status::exhausted)?;
        secondary.live = allocator.accounting();
        if !accounted(before_live, secondary.live, geometry.page_count() as usize)
            || !secondary.owner.mapping().disjoint_from(source)
        {
            return Err(native_status::denied);
        }
        slot.zero
            .as_ref()
            .unwrap()
            .backing
            .verify_additional_owner(slot.owner.mapping(), secondary.owner.mapping(), allocator)
            .map_err(|_| native_status::denied)?;
        let primary = slot.graft.as_ref().ok_or(native_status::denied)?;
        let primary_mapping = slot.owner.mapping();
        let view = owners {
            caller: base,
            primary,
            primary_mapping,
            anonymous: secondary.owner.mapping(),
            #[cfg(any(test, feature = "android_linker_test"))]
            oldest: None,
            older,
        };
        // SAFETY: Three inactive owners and a separately live alias remain held.
        let graft = unsafe { anonymous_graft::prepare(view, allocator, &mut self.access) }
            .map_err(|_| native_status::bad_copy)?;
        let parent_before = unsafe { graft.observe_parent(view, &mut self.access) }
            .map_err(|_| native_status::bad_copy)?;
        if parent_before != 0 {
            return Err(native_status::denied);
        }
        circles
            .attach_child(
                slot.caller.circle(),
                crate::circle::circle_child_kind::mapping,
            )
            .map_err(|_| native_status::exhausted)?;
        secondary.circle_attached = true;
        secondary.graft = Some(graft);
        let graft = secondary.graft.as_mut().unwrap();
        // SAFETY: Runtime marks itself uncertain before the first possible edge
        // store. Firmware roots, both candidates and all sources stay retained.
        unsafe {
            secondary.owner.publish(|candidate, _, _| {
                match graft.publish(
                    owners {
                        caller: base,
                        primary,
                        primary_mapping,
                        anonymous: candidate,
                        #[cfg(any(test, feature = "android_linker_test"))]
                        oldest: None,
                        older,
                    },
                    allocator,
                    &mut self.access,
                ) {
                    Ok(()) => publication_result::published,
                    Err(_) if graft.phase() == graft_phase::prepared => {
                        publication_result::rejected
                    }
                    Err(_) => publication_result::unknown,
                }
            })
        }
        .map_err(|_| native_status::bad_copy)?;
        let candidate = secondary.owner.mapping();
        let view = owners {
            caller: base,
            primary,
            primary_mapping,
            anonymous: candidate,
            #[cfg(any(test, feature = "android_linker_test"))]
            oldest: None,
            older,
        };
        let candidate_root = candidate.root_address().ok_or(native_status::denied)?;
        let tables = candidate.table_range().ok_or(native_status::denied)?;
        let data = candidate.data_range(0).ok_or(native_status::denied)?;
        // SAFETY: Caller stays blocked under the actual prepared reply; no
        // root selection or userspace access can occur before it is committed.
        let root = unsafe { graft.admit_hardware_use(view, allocator, &mut self.access) }
            .map_err(|_| native_status::bad_copy)?;
        let paths = unsafe { graft.observe_endpoints(view, &mut self.access) }
            .map_err(|_| native_status::bad_copy)?;
        if root != slot.caller_root
            || candidate_root != tables.base
            || candidate.retained_leases() != 2
            || tables.length != 4 * page_size
            || data.length != context.byte_length
            || allocator.accounting() != secondary.live
            || frame_words(unsafe { ptr::read(frame) }) != frame_words(before)
        {
            return Err(native_status::denied);
        }
        let evidence = loader_anonymous_observation {
            sequence: context.sequence,
            close_correlation: context.close_correlation,
            correlation,
            caller_root: root,
            candidate_root,
            base: geometry.start(),
            byte_length: geometry.byte_length(),
            data_physical_base: data.base,
            data_pages: geometry.page_count(),
            table_frames: 4,
            leases: 2,
            verified_zero_bytes: data.length,
            zero_fnv64,
            parent_before,
            parent_ready: paths[0][1],
            paths,
            prior_source_fnv64: prior.as_ref().map_or(0, |value| value.source_fnv64),
            prior_paths: prior.map_or([[0; 4]; 6], |value| value.paths),
        };
        let expected = returned_frame(before, geometry.start());
        let transition = prepared.commit();
        // SAFETY: Only RAX changes in the exact prepared caller frame.
        unsafe { (*frame).accumulator = geometry.start() };
        if frame_words(unsafe { ptr::read(frame) }) != frame_words(expected) {
            fail("loader_anonymous_frame_commit");
        }
        secondary.committed = true;
        *observation = evidence;
        Ok(transition)
    }

    #[inline(never)]
    pub(in crate::arch::x86_64) fn inspect_loader_anonymous_terminal(
        &mut self,
        allocator: &frame_allocator<'_>,
        scratch: &mut [u8; 4096],
        ready: &loader_anonymous_observation,
    ) -> Result<loader_anonymous_terminal_observation, native_status> {
        if !self.anonymous_terminal_context() || scratch.iter().any(|&byte| byte != 0) {
            return Err(native_status::denied);
        }
        let slot = self.loader_mapping.as_ref().ok_or(native_status::denied)?;
        let state = slot.newest().ok_or(native_status::denied)?;
        let candidate = state.owner.mapping();
        let data = candidate.data_range(0).ok_or(native_status::denied)?;
        if !state.committed()
            || allocator.accounting() != state.live
            || state.correlation != ready.correlation
            || ready.sequence
                != if slot.heap.is_some() {
                    loader_heap_sequence
                } else {
                    anonymous_sequence
                }
            || state.owner.geometry().start() != ready.base
            || state.owner.geometry().byte_length() != ready.byte_length
            || slot.caller_root != ready.caller_root
            || candidate.root_address() != Some(ready.candidate_root)
            || data.base != ready.data_physical_base
        {
            return Err(native_status::denied);
        }
        let source = slot
            .owner
            .backing()
            .reader()
            .map_err(|_| native_status::denied)?
            .verified_retained_range(allocator)
            .map_err(|_| native_status::denied)?;
        if !candidate.disjoint_from(source) {
            return Err(native_status::denied);
        }
        slot.zero
            .as_ref()
            .ok_or(native_status::denied)?
            .backing
            .verify_additional_owner(slot.owner.mapping(), candidate, allocator)
            .map_err(|_| native_status::denied)?;
        let base = self.launches[slot.caller_index].as_ref().unwrap().mapping();
        let view = composition(base, slot).map_err(|_| native_status::denied)?;
        view.verify_leases(allocator)
            .map_err(|_| native_status::denied)?;
        let graft = state.graft.as_ref().unwrap();
        // SAFETY: Actual terminal bootstrap and all candidate/source owners remain live.
        let paths = unsafe { graft.observe_endpoints(view, &mut self.access) }
            .map_err(|_| native_status::bad_copy)?;
        let mut observation =
            unsafe { sample_data(&mut self.access, data, ready.byte_length, scratch) }?;
        observation.parent_terminal = paths[0][1];
        observation.paths = paths;
        Ok(observation)
    }

    fn anonymous_terminal_context(&self) -> bool {
        !self.selecting
            && !self.finishing
            && execute_controls_valid()
            && paging::read_cr3() == self.access.bootstrap_root()
            && self.access.is_current()
            && self.current_stack_is_owned()
    }

    /// # Safety
    /// All callers and continuations are terminal and quiescent on the actual
    /// bootstrap root/stack. No PCID, global TLB entries, SMP or NMI is admitted.
    /// Every error preserves outstanding owners and forbids further selection.
    #[inline(never)]
    pub(in crate::arch::x86_64) unsafe fn release_loader_anonymous_storage(
        &mut self,
        allocator: &mut frame_allocator<'_>,
        circles: &mut circle_table,
    ) -> Result<u64, native_status> {
        if !self.anonymous_terminal_context() {
            return Err(native_status::denied);
        }
        let slot = self.loader_mapping.as_mut().ok_or(native_status::denied)?;
        let (destination, older, before_live) = if slot.heap.is_some() {
            let thread = slot.anonymous.as_ref().ok_or(native_status::denied)?;
            (
                &mut slot.heap,
                Some(thread.admitted().map_err(|_| native_status::denied)?),
                thread.live,
            )
        } else {
            (&mut slot.anonymous, None, slot.live)
        };
        let state = destination.as_mut().ok_or(native_status::denied)?;
        state.committed = false;
        let base = self.launches[slot.caller_index].as_ref().unwrap().mapping();
        let primary = slot.graft.as_ref().ok_or(native_status::denied)?;
        let candidate = state.owner.mapping();
        let view = owners {
            caller: base,
            primary,
            primary_mapping: slot.owner.mapping(),
            anonymous: candidate,
            #[cfg(any(test, feature = "android_linker_test"))]
            oldest: None,
            older,
        };
        let mut parent_after = 0;
        if let Some(graft) = state.graft.as_mut()
            && !matches!(
                graft.phase(),
                graft_phase::prepared | graft_phase::withdrawn
            )
        {
            // SAFETY: The aggregate forbids resumption while the actual second
            // edge is detached, flushed and read back under bootstrap CR3.
            unsafe { graft.detach(view, &mut self.access) }.map_err(|_| native_status::bad_copy)?;
            unsafe { paging::write_cr3(paging::read_cr3()) };
            if !self.access.is_current() {
                return Err(native_status::denied);
            }
            unsafe { graft.confirm_invalidation(view, &mut self.access) }
                .map_err(|_| native_status::bad_copy)?;
            parent_after = unsafe { graft.observe_parent(view, &mut self.access) }
                .map_err(|_| native_status::bad_copy)?;
            if parent_after != 0 {
                return Err(native_status::denied);
            }
        }
        if state
            .graft
            .as_ref()
            .is_some_and(|graft| graft.phase() == graft_phase::withdrawn)
            && matches!(
                state.owner.phase(),
                runtime_phase::published | runtime_phase::uncertain
            )
        {
            unsafe { state.owner.confirm_withdrawal() }.map_err(|_| native_status::denied)?;
        }
        // SAFETY: There is no secondary reference or remaining consumer. The
        // owner retains cleanup progress until it clears and releases all RAM.
        unsafe { state.owner.cleanup(allocator, &mut self.access) }
            .map_err(|_| native_status::bad_copy)?;
        if state.circle_attached {
            circles
                .detach_child(
                    slot.caller.circle(),
                    crate::circle::circle_child_kind::mapping,
                )
                .map_err(|_| native_status::denied)?;
            state.circle_attached = false;
        }
        if allocator.accounting() != before_live || state.owner.mapping().retained_leases() != 0 {
            return Err(native_status::denied);
        }
        *destination = None;
        // SAFETY: Only the newest edge has been removed. Revalidate all
        // remaining inactive owners before attempting the next withdrawal.
        let root = if let Some(thread) = &slot.anonymous {
            let view = composition(base, slot).map_err(|_| native_status::denied)?;
            view.verify_leases(allocator)
                .map_err(|_| native_status::denied)?;
            unsafe {
                thread
                    .graft
                    .as_ref()
                    .unwrap()
                    .verify_selection(view, &mut self.access)
            }
        } else {
            unsafe {
                primary.verify_hardware_use(base, slot.owner.mapping(), allocator, &mut self.access)
            }
        };
        if root != Ok(slot.caller_root) {
            return Err(native_status::bad_copy);
        }
        Ok(parent_after)
    }
}

fn accounted(before: frame_accounting, live: frame_accounting, pages: usize) -> bool {
    live.unavailable == before.unavailable
        && live.free.checked_add(pages + 4) == Some(before.free)
        && before.data_owned.checked_add(pages) == Some(live.data_owned)
        && before.table_owned.checked_add(4) == Some(live.table_owned)
        && before.active_leases.checked_add(2) == Some(live.active_leases)
        && before.bound_leases.checked_add(2) == Some(live.bound_leases)
}

fn clear(bytes: &mut [u8]) {
    for byte in bytes {
        // SAFETY: Initialized exclusive retained journal, never an alias.
        unsafe { ptr::write_volatile(byte, 0) };
    }
}

/// # Safety
/// The owning mapping holds this complete readable DATA lease. The live alias
/// and independent scratch remain exclusive for the entire extent.
unsafe fn sample_data(
    memory: &mut bootstrap_physical_access_group<3>,
    data: physical_range,
    expected: u64,
    scratch: &mut [u8; 4096],
) -> Result<loader_anonymous_terminal_observation, native_status> {
    if data.length != expected || !matches!(expected, anonymous_bytes | loader_heap_bytes) {
        return Err(native_status::denied);
    }
    let mut sample = loader_anonymous_terminal_observation {
        parent_terminal: 0,
        paths: [[0; 4]; 2],
        data_fnv64: 0xcbf29ce484222325,
        nonzero_bytes: 0,
        seam: [0; 8],
    };
    for page in 0..data.length / page_size {
        let range = physical_range::new(data.base + page * page_size, page_size);
        // SAFETY: This exact extent is derived from an exclusive bound lease.
        if !unsafe { source_memory::read(memory, range, scratch) } {
            clear(scratch);
            return Err(native_status::bad_copy);
        }
        for &byte in scratch.iter() {
            sample.data_fnv64 = (sample.data_fnv64 ^ u64::from(byte)).wrapping_mul(0x100000001b3);
            sample.nonzero_bytes += u64::from(byte != 0);
        }
        if page == 0 {
            sample.seam[..4].copy_from_slice(&scratch[4092..]);
        } else if page == 1 {
            sample.seam[4..].copy_from_slice(&scratch[..4]);
        }
        clear(scratch);
    }
    Ok(sample)
}
