//! Thread storage, named random state, guarded stacks and allocator storage for a suspended launch.
//! A proposal records placement and identity. Only a live, prepared scheduler
//! reply can publish it, using the same retained root and allocator.
use super::*;
#[path = "android_name.rs"]
mod name;
#[path = "android_relro.rs"]
pub(in crate::arch::x86_64) mod relro;
use crate::arch::x86_64::android_globals::{self as globals, change};
use crate::arch::x86_64::dispatcher_runtime::fail;
use crate::arch::x86_64::interrupts;
use crate::arch::x86_64::linux_loader_plan::android_bss_span;
use crate::arch::x86_64::owned_mapping::pdpt_graft::anonymous::{anonymous_graft, owners};
use crate::arch::x86_64::owned_mapping::pdpt_graft::{graft_phase, pdpt_graft};
use crate::arch::x86_64::owned_source::source_memory;
use crate::arch::x86_64::runtime_mapping::{
    publication_result, runtime_budget, runtime_mapping, runtime_phase, runtime_plan,
};
use crate::circle::circle_child_kind;
use crate::memory::physical::frame_accounting;
use crate::scheduler::{prepared_scheduler_call_reply, scheduler_context};

pub(in crate::arch::x86_64) const length: u64 = 3 * page_size;
const start: u64 = 1 << 32;
pub(in crate::arch::x86_64) const state_length: u64 = 1104;
const state_start: u64 = 5 << 30;
pub(in crate::arch::x86_64) const stack_length: u64 = 12 * page_size;
pub(in crate::arch::x86_64) const stack_guard_length: u64 = 4 * page_size;
const stack_start: u64 = 6 << 30;
pub(in crate::arch::x86_64) const allocator_start: u64 = name::allocator_span[0];
const budget: runtime_budget = runtime_budget {
    virtual_pages: 3,
    data_pages: 3,
    table_frames: 4,
};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::arch::x86_64) struct proposal {
    pub(super) caller: task_identity,
    veil: task_identity,
    pub(super) root: u64,
    correlation: [u64; 4],
    before: frame_accounting,
    pub(in crate::arch::x86_64) address: u64,
    pub(in crate::arch::x86_64) requested: u64,
}

// This label belongs to the original load, not to any anonymous sibling.
pub(in crate::arch::x86_64) struct bss_update {
    pub(in crate::arch::x86_64) tail: android_bss_span,
    pub(in crate::arch::x86_64) request: Option<[u64; 2]>,
    pub(in crate::arch::x86_64) label: [u8; 5],
}

pub(in crate::arch::x86_64) struct allocator_update {
    pub(in crate::arch::x86_64) request: Option<[u64; 2]>,
    pub(in crate::arch::x86_64) label: [u8; 27],
}

// Bind all name transitions to the prepared reply that produced them.
pub(in crate::arch::x86_64) struct prepared_names {
    ticket: [u64; 4],
    state: name::binding,
    stack: name::stack_binding,
    bss: Option<name::bss_binding>,
    allocator: Option<name::allocator_binding>,
}

pub(super) struct retained {
    pub(super) proposal: proposal,
    owner: runtime_mapping<()>,
    graft: Option<pdpt_graft>,
    fingerprint: u64,
    state: Option<sibling>,
    stack: Option<sibling>,
    allocator_page: Option<sibling>,
    allocator_name: Option<name::allocator_binding>,
    relro_ticket: Option<[u64; 4]>,
    globals: Option<(change, globals::ticket)>,
    bss_name: Option<name::bss_binding>,
    live: frame_accounting,
    committed: bool,
}

struct sibling {
    name: Option<name::binding>,
    stack_name: Option<name::stack_binding>,
    proposal: proposal,
    owner: runtime_mapping<()>,
    graft: Option<anonymous_graft>,
    live: frame_accounting,
    committed: bool,
}

impl sibling {
    fn guarded_span(&self) -> Option<[u64; 2]> {
        let (graft, _) = self.admitted().ok()?;
        (self.proposal.address == stack_start
            && self.proposal.requested == stack_length
            && graft.phase() == graft_phase::published
            && graft.guard_length() == stack_guard_length)
            .then_some([
                stack_start + stack_guard_length,
                stack_length - stack_guard_length,
            ])
    }

    fn attached(&self, parent: proposal, before: frame_accounting) -> bool {
        self.committed
            && self.proposal.caller == parent.caller
            && self.proposal.root == parent.root
            && self.proposal.veil == parent.veil
            && self.proposal.before == before
            && self.graft.is_some()
            && self.owner.phase() == runtime_phase::published
    }

    fn admitted(&self) -> Result<(&anonymous_graft, &staged_mapping), user_copy_error> {
        if !self.committed || self.owner.phase() != runtime_phase::published {
            return Err(user_copy_error::owner_unavailable);
        }
        Ok((
            self.graft
                .as_ref()
                .ok_or(user_copy_error::owner_unavailable)?,
            self.owner.mapping(),
        ))
    }
}

impl retained {
    pub(super) fn admitted(&self) -> Result<(&pdpt_graft, &staged_mapping), user_copy_error> {
        let graft = self
            .graft
            .as_ref()
            .ok_or(user_copy_error::owner_unavailable)?;
        if !self.committed
            || !graft.hardware_admitted()
            || self.owner.phase() != runtime_phase::published
        {
            return Err(user_copy_error::owner_unavailable);
        }
        Ok((graft, self.owner.mapping()))
    }

    pub(super) fn has_state(&self) -> bool {
        self.state.is_some()
    }

    pub(super) fn has_stack(&self) -> bool {
        self.stack.is_some()
    }

    pub(super) fn has_allocator_page(&self) -> bool {
        self.allocator_page.is_some()
    }

    pub(super) fn composition<'a>(
        &'a self,
        caller: &'a staged_mapping,
    ) -> Result<(&'a anonymous_graft, owners<'a>), user_copy_error> {
        let (primary, primary_mapping) = self.admitted()?;
        let state = self
            .state
            .as_ref()
            .ok_or(user_copy_error::owner_unavailable)?;
        // Only the newest edge authenticates the complete composed tree.
        let state_view = state.admitted()?;
        let ((graft, anonymous), older, oldest) = match (&self.stack, &self.allocator_page) {
            (Some(stack), Some(page)) => {
                (page.admitted()?, Some(stack.admitted()?), Some(state_view))
            }
            (Some(stack), None) => (stack.admitted()?, Some(state_view), None),
            (None, None) => (state_view, None, None),
            (None, Some(_)) => return Err(user_copy_error::owner_unavailable),
        };
        Ok((
            graft,
            owners {
                caller,
                primary,
                primary_mapping,
                anonymous,
                older,
                oldest,
            },
        ))
    }

    pub(super) fn attached(&self, caller: task_identity, index: usize, root: u64) -> bool {
        index == 0
            && self.proposal.caller == caller
            && self.proposal.root == root
            && self.admitted().is_ok()
            && self.allocator_name.is_none_or(|name| {
                self.allocator_page.as_ref().is_some_and(|page| {
                    name.span == [page.proposal.address, page.proposal.requested]
                })
            })
            && self.allocator_page.as_ref().is_none_or(|page| {
                self.stack.as_ref().is_some_and(|stack| {
                    stack.stack_name.is_some()
                        && page.name.is_none()
                        && page.stack_name.is_none()
                        && page.proposal.address == allocator_start
                        && page.proposal.requested == page_size
                        && page.attached(self.proposal, stack.live)
                })
            })
            && match &self.state {
                None => self.stack.is_none(),
                Some(state) => {
                    state.attached(self.proposal, self.live)
                        && state.stack_name.is_none()
                        && self.stack.as_ref().is_none_or(|stack| {
                            state.name.is_some()
                                && stack.name.is_none()
                                && stack
                                    .stack_name
                                    .is_none_or(|name| stack.guarded_span() == Some(name.span))
                                && stack.attached(self.proposal, state.live)
                        })
                }
            }
    }

    pub(super) fn successor(&self, call: &scheduler_call_authorization) -> bool {
        let previous = self
            .allocator_page
            .as_ref()
            .or(self.stack.as_ref())
            .or(self.state.as_ref())
            .map_or(self.proposal.correlation, |entry| {
                entry.proposal.correlation
            });
        let current = call.correlation_words();
        self.proposal.caller == call.caller()
            && self.proposal.veil == call.veil()
            && current[..2] == previous[..2]
            && current[2] > previous[3]
            && current[2].checked_add(1) == Some(current[3])
    }
}

impl owned_execution_group<3> {
    pub(in crate::arch::x86_64) fn has_android_state_mapping(&self) -> bool {
        self.android_mapping
            .as_ref()
            .is_some_and(retained::has_state)
    }

    pub(in crate::arch::x86_64) fn has_android_stack_mapping(&self) -> bool {
        self.android_mapping
            .as_ref()
            .is_some_and(retained::has_stack)
    }

    pub(in crate::arch::x86_64) fn has_android_allocator_page(&self) -> bool {
        self.android_mapping
            .as_ref()
            .is_some_and(retained::has_allocator_page)
    }

    pub(in crate::arch::x86_64) fn has_android_stack_guard(&self) -> bool {
        self.android_mapping
            .as_ref()
            .and_then(|slot| slot.stack.as_ref())
            .and_then(|stack| stack.admitted().ok())
            .is_some_and(|(graft, _)| {
                graft.phase() == graft_phase::published
                    && graft.guard_length() == stack_guard_length
            })
    }

    // Derive the registerable range from the retained publication. Caller
    // bytes can never select a different sibling or include a guard page.
    pub(in crate::arch::x86_64) fn android_guarded_span(
        &self,
        call: &scheduler_call_authorization,
    ) -> Option<[u64; 2]> {
        let slot = self.android_mapping.as_ref()?;
        let stack = slot.stack.as_ref()?;
        if !slot.attached(call.caller(), 0, self.root(0).ok()?) || !slot.successor(call) {
            return None;
        }
        stack.guarded_span()
    }

    pub(in crate::arch::x86_64) fn android_stack_named(&self) -> bool {
        self.android_mapping
            .as_ref()
            .and_then(|slot| slot.stack.as_ref())
            .is_some_and(|stack| stack.stack_name.is_some())
    }

    pub(in crate::arch::x86_64) fn android_state_named(&self) -> bool {
        self.android_mapping
            .as_ref()
            .and_then(|slot| slot.state.as_ref())
            .is_some_and(|state| state.name.is_some())
    }

    fn name_owner(&mut self, prepared: &prepared_scheduler_call_reply<'_>) -> &mut sibling {
        let call = prepared.authorization();
        let root = self.root(0).unwrap_or_else(|e| fail(e));
        let slot = self
            .android_mapping
            .as_mut()
            .unwrap_or_else(|| fail("android_name_mapping"));
        if interrupts::interrupts_enabled()
            || prepared.transition().task() != call.caller()
            || prepared.transition().context() != scheduler_context::saved
            || prepared.transition().sequence() != call.correlation_words()[3]
            || !slot.attached(call.caller(), 0, root)
            || !slot.successor(call)
        {
            fail("android_name_owner");
        }
        slot.state
            .as_mut()
            .unwrap_or_else(|| fail("android_name_allocation"))
    }

    /// Only the suspended caller's exact committed sibling can receive a name.
    /// The name lives inside that allocation and is dropped on withdrawal.
    pub(in crate::arch::x86_64) fn commit_android_name(
        &mut self,
        prepared: prepared_scheduler_call_reply<'_>,
        requested: [u64; 2],
        label: [u8; name::width],
    ) {
        let state = self.name_owner(&prepared);
        if state.name.is_some() {
            fail("android_name_duplicate");
        }
        let proposal = state.proposal;
        let checked = name::binding::prepare(
            [proposal.address, proposal.requested],
            requested,
            proposal.correlation,
            prepared.authorization().correlation_words(),
            label,
        )
        .unwrap_or_else(|| fail("android_name_proposal"));
        prepared.commit();
        state.name = Some(checked);
    }

    fn next_android_name(
        &mut self,
        prepared: &prepared_scheduler_call_reply<'_>,
        fresh: [u8; name::width],
    ) -> (&mut sibling, name::binding) {
        let ticket = prepared.authorization().correlation_words();
        let state = self.name_owner(prepared);
        let checked = state
            .name
            .and_then(|name| name.successor(ticket, fresh))
            .unwrap_or_else(|| fail("android_name_successor"));
        (state, checked)
    }

    pub(in crate::arch::x86_64) fn android_bss_named(&self) -> bool {
        self.android_mapping
            .as_ref()
            .is_some_and(|slot| slot.bss_name.is_some())
    }

    pub(in crate::arch::x86_64) fn android_allocator_named(&self) -> bool {
        self.android_mapping
            .as_ref()
            .is_some_and(|slot| slot.allocator_name.is_some())
    }

    fn next_allocator_name(
        &self,
        ticket: [u64; 4],
        update: Option<allocator_update>,
    ) -> Option<name::allocator_binding> {
        let slot = self.android_mapping.as_ref().unwrap();
        let Some(update) = update else {
            if slot.allocator_name.is_some() {
                fail("android_allocator_name_required");
            }
            return None;
        };
        let page = slot
            .allocator_page
            .as_ref()
            .unwrap_or_else(|| fail("android_allocator_name_page"));
        let span = [page.proposal.address, page.proposal.requested];
        let checked = match (slot.allocator_name, update.request) {
            (None, Some(request)) => name::allocator_binding::prepare(
                span,
                request,
                page.proposal.correlation,
                ticket,
                update.label,
            ),
            (Some(binding), None) => binding.successor(span, ticket, update.label),
            _ => None,
        };
        Some(checked.unwrap_or_else(|| fail("android_allocator_name_transition")))
    }

    fn next_bss_name(
        &self,
        call: &scheduler_call_authorization,
        update: Option<bss_update>,
    ) -> Option<name::bss_binding> {
        let slot = self.android_mapping.as_ref().unwrap();
        let Some(update) = update else {
            if slot.bss_name.is_some() {
                fail("android_bss_name_required");
            }
            return None;
        };
        // Bind the plan-derived suffix to the same retained load and
        // backing as the exit word. Its own preflight checks the live word.
        let (region, backing) = self
            .android_thread_region(call)
            .unwrap_or_else(|| fail("android_bss_owner"));
        let extent = region.extent();
        let flags = region.permissions();
        if !update.tail.matches_load([extent.start(), extent.end()])
            || backing.length != extent.end() - extent.start()
            || !flags.user
            || !flags.writable
            || flags.executable
        {
            fail("android_bss_load");
        }
        let relro = slot
            .relro_ticket
            .unwrap_or_else(|| fail("android_bss_relro"));
        let ticket = call.correlation_words();
        let checked = match (slot.bss_name, update.request) {
            (None, Some(range)) => {
                name::bss_binding::prepare(update.tail, range, relro, ticket, update.label)
            }
            (Some(binding), None) => binding.successor(update.tail.range(), ticket, update.label),
            _ => None,
        };
        Some(checked.unwrap_or_else(|| fail("android_bss_name_transition")))
    }

    // Validate all live names under one suspended ticket. Publish the
    // metadata only after every permission and contents check has passed.
    pub(in crate::arch::x86_64) fn prepare_android_names(
        &mut self,
        prepared: &prepared_scheduler_call_reply<'_>,
        fresh: [u8; name::width],
        request: Option<[u64; 2]>,
        label: [u8; name::stack_width],
        bss: Option<bss_update>,
        allocator: Option<allocator_update>,
    ) -> prepared_names {
        let call = prepared.authorization();
        let ticket = call.correlation_words();
        let span = self
            .android_guarded_span(call)
            .unwrap_or_else(|| fail("android_stack_name_span"));
        let bss_name = self.next_bss_name(call, bss);
        let allocator = self.next_allocator_name(ticket, allocator);
        let (_, checked) = self.next_android_name(prepared, fresh);
        let slot = self.android_mapping.as_mut().unwrap();
        let stack = slot.stack.as_ref().unwrap();
        let named = match (stack.stack_name, request) {
            (None, Some(range)) => {
                name::stack_binding::prepare(span, range, stack.proposal.correlation, ticket, label)
            }
            (Some(binding), None) => binding.successor(span, ticket, label),
            _ => None,
        }
        .unwrap_or_else(|| fail("android_stack_name_transition"));
        prepared_names {
            ticket,
            state: checked,
            stack: named,
            bss: bss_name,
            allocator,
        }
    }

    // All live names advance together. If present, the new page is visible
    // only on the same scheduler transition as its checked return address.
    #[inline(never)]
    pub(in crate::arch::x86_64) fn commit_android_names(
        &mut self,
        prepared: prepared_scheduler_call_reply<'_>,
        names: prepared_names,
        circles: &mut circle_table,
        page: Option<(proposal, u64)>,
    ) {
        if names.ticket != prepared.authorization().correlation_words() {
            fail("android_name_ticket");
        }
        if let Some((staged, result)) = page {
            crate::memory::with_frame_allocator(|allocator| {
                let plan = self.confirmed_android_plan(allocator, circles, &prepared, staged, result);
                let base = self.launches[0].as_ref().unwrap().mapping();
                let slot = self.android_mapping.as_mut().unwrap();
                if staged.address != allocator_start || staged.requested != page_size
                    || !matches!(slot.globals, Some((change::sealed, ticket))
                        if crate::arch::x86_64::linux_loader_reply::follows_mapping(ticket, names.ticket, 3)) {
                    fail("android_allocator_ticket");
                }
                slot.publish_sibling(base, plan, staged, allocator, circles, &mut self.access);
            }).unwrap_or_else(|e| fail(e.reason()));
        }
        let slot = self.android_mapping.as_mut().unwrap();
        let state = slot.state.as_mut().unwrap();
        let stack = slot.stack.as_mut().unwrap();
        let published = page.map(|_| slot.allocator_page.as_mut().unwrap());
        prepared.commit();
        state.name = Some(names.state);
        stack.stack_name = Some(names.stack);
        slot.bss_name = names.bss;
        slot.allocator_name = names.allocator;
        if let Some(entry) = published {
            entry.committed = true;
        }
    }

    // Consume the next ticket only at commit. A refused result must leave
    // the live name anchored to the preceding publication.
    pub(in crate::arch::x86_64) fn commit_android_named_successor(
        &mut self,
        prepared: prepared_scheduler_call_reply<'_>,
        fresh: [u8; name::width],
    ) {
        if self.android_stack_named() {
            fail("android_stack_name_required");
        }
        let (state, checked) = self.next_android_name(&prepared, fresh);
        prepared.commit();
        state.name = Some(checked);
    }

    pub(in crate::arch::x86_64) fn android_mapping_baseline(
        &self,
        initial: frame_accounting,
    ) -> frame_accounting {
        match &self.android_mapping {
            None => initial,
            Some(slot) if slot.proposal.before == initial && !slot.has_allocator_page() => slot
                .stack
                .as_ref()
                .or(slot.state.as_ref())
                .map_or(slot.live, |entry| entry.live),
            _ => fail("android_mapping_baseline"),
        }
    }

    fn android_plan(&self, before: frame_accounting) -> runtime_plan {
        let launch = self.launches[0].as_ref().unwrap();
        if !launch.has_multi_region_profile() || self.loader_mapping.is_some() {
            fail("android_mapping_owner");
        }
        let thread;
        let both;
        let three;
        let (occupied, address, requested, limit) = match &self.android_mapping {
            None => (&[][..], start, length, budget),
            Some(slot) if slot.live == before && !slot.has_state() => {
                thread = [slot.owner.geometry()];
                (
                    &thread[..],
                    state_start,
                    state_length,
                    runtime_budget {
                        virtual_pages: 1,
                        data_pages: 1,
                        table_frames: 4,
                    },
                )
            }
            Some(slot) if slot.stack.is_none() => {
                let state = slot
                    .state
                    .as_ref()
                    .filter(|state| state.name.is_some() && state.live == before)
                    .unwrap_or_else(|| fail("android_stack_baseline"));
                both = [slot.owner.geometry(), state.owner.geometry()];
                (
                    &both[..],
                    stack_start,
                    stack_length,
                    runtime_budget {
                        virtual_pages: stack_length / page_size,
                        data_pages: stack_length / page_size,
                        table_frames: 4,
                    },
                )
            }
            Some(slot) if !slot.has_allocator_page() => {
                let state = slot.state.as_ref().unwrap();
                let stack = slot.stack.as_ref().unwrap();
                if stack.live != before
                    || stack.stack_name.is_none()
                    || stack.guarded_span().is_none()
                    || slot.bss_name.is_none()
                    || !matches!(slot.globals, Some((change::sealed, _)))
                {
                    fail("android_allocator_baseline");
                }
                three = [
                    slot.owner.geometry(),
                    state.owner.geometry(),
                    stack.owner.geometry(),
                ];
                (
                    &three[..],
                    allocator_start,
                    page_size,
                    runtime_budget {
                        virtual_pages: 1,
                        data_pages: 1,
                        table_frames: 4,
                    },
                )
            }
            _ => fail("android_mapping_capacity"),
        };
        let plan = runtime_plan::place_anonymous(
            launch.mapping().plan(),
            occupied,
            address..address + (1 << 30),
            requested,
            limit,
        )
        .unwrap_or_else(|_| fail("android_mapping_plan"));
        let geometry = plan.geometry();
        if geometry.start() != address
            || geometry.byte_length() != requested
            || geometry.end() != address + limit.virtual_pages * page_size
            || geometry.populated_end() != geometry.end()
        {
            fail("android_mapping_extent");
        }
        plan
    }

    pub(in crate::arch::x86_64) fn propose_android_mapping(
        &self,
        tasks: &task_table,
        circles: &circle_table,
        scheduler: &scheduler_table,
        call: &scheduler_call_authorization,
        before: frame_accounting,
    ) -> (proposal, runtime_plan) {
        let (caller, _) = self
            .suspended_caller_index(tasks, circles, scheduler, call)
            .unwrap_or_else(|_| fail("android_mapping_caller"));
        if caller != 0
            || self.launches[2].as_ref().and_then(prepared_launch::task) != Some(call.veil())
        {
            fail("android_mapping_pair");
        }
        let plan = self.android_plan(before);
        (
            proposal {
                caller: call.caller(),
                veil: call.veil(),
                root: self.root(caller).unwrap_or_else(|e| fail(e)),
                correlation: call.correlation_words(),
                before,
                address: plan.geometry().start(),
                requested: plan.geometry().byte_length(),
            },
            plan,
        )
    }

    fn confirmed_android_plan(
        &self,
        allocator: &frame_allocator<'_>,
        circles: &circle_table,
        prepared: &prepared_scheduler_call_reply<'_>,
        staged: proposal,
        result: u64,
    ) -> runtime_plan {
        let (current, plan) = self.propose_android_mapping(
            prepared.tasks(),
            circles,
            prepared.scheduler(),
            prepared.authorization(),
            allocator.accounting(),
        );
        if prepared.transition().task() != staged.caller
            || prepared.transition().context() != scheduler_context::saved
            || result != staged.address
            || interrupts::interrupts_enabled()
            || current != staged
        {
            fail("android_mapping_proposal");
        }
        plan
    }

    /// Publish the third extent and advance the existing name under one
    /// prepared reply. Neither becomes visible to a resumed task separately.
    #[inline(never)]
    pub(in crate::arch::x86_64) fn commit_android_stack_mapping(
        &mut self,
        allocator: &mut frame_allocator<'_>,
        circles: &mut circle_table,
        prepared: prepared_scheduler_call_reply<'_>,
        staged: proposal,
        result: u64,
        fresh: [u8; name::width],
    ) {
        let plan = self.confirmed_android_plan(allocator, circles, &prepared, staged, result);
        let (_, checked) = self.next_android_name(&prepared, fresh);
        let base = self.launches[0].as_ref().unwrap().mapping();
        let slot = self.android_mapping.as_mut().unwrap();
        slot.publish_sibling(base, plan, staged, allocator, circles, &mut self.access);
        let state = slot.state.as_mut().unwrap();
        let stack = slot.stack.as_mut().unwrap();
        prepared.commit();
        state.name = Some(checked);
        stack.committed = true;
    }

    /// Remove access to the exact stack prefix under the next prepared
    /// reply. No task can observe the changed leaves before the name and
    /// scheduler transition advance together.
    #[inline(never)]
    pub(in crate::arch::x86_64) fn commit_android_stack_guard(
        &mut self,
        allocator: &mut frame_allocator<'_>,
        circles: &circle_table,
        prepared: prepared_scheduler_call_reply<'_>,
        requested: [u64; 2],
        fresh: [u8; name::width],
    ) {
        let (caller, current) = self
            .suspended_caller_index(
                prepared.tasks(),
                circles,
                prepared.scheduler(),
                prepared.authorization(),
            )
            .unwrap_or_else(|_| fail("android_stack_guard_caller"));
        let (_, checked) = self.next_android_name(&prepared, fresh);
        let slot = self.android_mapping.as_mut().unwrap();
        let state = slot.state.as_mut().unwrap();
        let stack = slot
            .stack
            .as_mut()
            .unwrap_or_else(|| fail("android_stack_guard_owner"));
        if caller != 0
            || requested != [stack.proposal.address, stack_guard_length]
            || stack.proposal.address != stack_start
            || stack.proposal.requested != stack_length
            || stack.live != allocator.accounting()
            || !crate::arch::x86_64::linux_loader_reply::follows_mapping(
                stack.proposal.correlation,
                prepared.authorization().correlation_words(),
                1,
            )
        {
            fail("android_stack_guard_binding");
        }
        let view = owners {
            caller: self.launches[0].as_ref().unwrap().mapping(),
            primary: slot.graft.as_ref().unwrap(),
            primary_mapping: slot.owner.mapping(),
            anonymous: stack.owner.mapping(),
            older: Some((state.graft.as_ref().unwrap(), state.owner.mapping())),
            oldest: None,
        };
        let graft = stack.graft.as_mut().unwrap();
        // SAFETY: The prepared reply holds the inactive caller under sole-BSP
        // dispatch exclusion. Reload the live veil root to flush non-global
        // translations. An ambiguous update halts with every owner retained.
        unsafe {
            graft.guard_prefix(view, allocator, &mut self.access, requested, |access| {
                if paging::read_cr3() != current {
                    return false;
                }
                paging::write_cr3(current);
                paging::read_cr3() == current && access.is_current()
            })
        }
        .unwrap_or_else(|_| fail("android_stack_guard_install"));
        if graft.guard_length() != stack_guard_length || allocator.accounting() != stack.live {
            fail("android_stack_guard_accounting");
        }
        prepared.commit();
        state.name = Some(checked);
    }

    /// Consume the exact prepared transition here, before dispatch can resume.
    #[inline(never)]
    pub(in crate::arch::x86_64) fn commit_android_mapping(
        &mut self,
        allocator: &mut frame_allocator<'_>,
        circles: &mut circle_table,
        prepared: prepared_scheduler_call_reply<'_>,
        staged: proposal,
        result: u64,
    ) {
        if self.has_android_state_mapping() {
            fail("android_mapping_needs_name");
        }
        let plan = self.confirmed_android_plan(allocator, circles, &prepared, staged, result);
        let base = self.launches[0].as_ref().unwrap().mapping();
        if let Some(slot) = self.android_mapping.as_mut() {
            slot.publish_sibling(base, plan, staged, allocator, circles, &mut self.access);
            prepared.commit();
            slot.state.as_mut().unwrap().committed = true;
            return;
        }
        // SAFETY: The prepared call holds the inactive caller and live veil
        // root under the dispatch exclusion. Store the owner before allocation.
        let fingerprint =
            unsafe { base.verified_inactive_fingerprint(allocator, &mut self.access) }
                .unwrap_or_else(|_| fail("android_mapping_tree"));
        self.android_mapping = Some(retained {
            proposal: staged,
            owner: runtime_mapping::new(plan, ()),
            graft: None,
            fingerprint,
            state: None,
            stack: None,
            allocator_page: None,
            allocator_name: None,
            relro_ticket: None,
            globals: None,
            bss_name: None,
            live: staged.before,
            committed: false,
        });
        let slot = self.android_mapping.as_mut().unwrap();
        let live = prepare_zeroed(&mut slot.owner, allocator, &mut self.access, staged);
        slot.live = live;
        // SAFETY: Both owners are inactive, reachable from the aggregate and
        // inaccessible to either participant until exact publication and reply.
        let graft = unsafe {
            pdpt_graft::prepare_anonymous(base, slot.owner.mapping(), allocator, &mut self.access)
        }
        .unwrap_or_else(|_| fail("android_mapping_graft"));
        circles
            .attach_child(staged.caller.circle(), circle_child_kind::mapping)
            .unwrap_or_else(|_| fail("android_mapping_child"));
        let graft = slot.graft.insert(graft);
        // SAFETY: No fallible return after the external parent store. Any
        // ambiguous outcome stops with all owners pinned in the aggregate.
        unsafe {
            slot.owner.publish(|candidate, _, _| {
                graft
                    .publish(base, candidate, allocator, &mut self.access)
                    .unwrap_or_else(|_| fail("android_mapping_publish"));
                publication_result::published
            })
        }
        .unwrap_or_else(|_| fail("android_mapping_phase"));
        // SAFETY: The authentic saved caller still cannot run. Its candidate
        // root is never selected. Only the composed caller is admitted.
        let root = unsafe {
            graft.admit_hardware_use(base, slot.owner.mapping(), allocator, &mut self.access)
        }
        .unwrap_or_else(|_| fail("android_mapping_admission"));
        if root != staged.root || allocator.accounting() != live {
            fail("android_mapping_root");
        }
        prepared.commit();
        slot.committed = true;
    }

    // The pinned image has eight load regions followed by the initial
    // stack. Never substitute the new anonymous pages for the last load.
    pub(in crate::arch::x86_64) fn android_thread_region(
        &self,
        call: &scheduler_call_authorization,
    ) -> Option<(
        crate::arch::x86_64::mapping_plan::planned_region,
        physical_range,
    )> {
        let slot = self.android_mapping.as_ref()?;
        let caller = self.launches[0].as_ref()?;
        if self.loader_mapping.is_some()
            || !slot.attached(call.caller(), 0, self.root(0).ok()?)
            || !slot.successor(call)
            || caller.task()? != call.caller()
            || caller.stack_region() != 8
        {
            return None;
        }
        let base = caller.mapping();
        let region = *base.plan().regions().nth(7)?;
        let data = base.data_range(7)?;
        (slot.owner.mapping().disjoint_from(data)
            && slot
                .state
                .iter()
                .chain(slot.stack.iter())
                .all(|entry| entry.owner.mapping().disjoint_from(data)))
        .then_some((region, data))
    }

    pub(in crate::arch::x86_64) fn has_android_mapping(&self) -> bool {
        self.android_mapping.is_some()
    }

    /// # Safety
    /// All participants are terminal, bootstrap CR3 and stack are restored,
    /// single BSP, interrupts and NMIs excluded, no PCID or global mappings.
    #[inline(never)]
    pub(in crate::arch::x86_64) unsafe fn release_android_mapping(
        &mut self,
        allocator: &mut frame_allocator<'_>,
        circles: &mut circle_table,
    ) {
        let slot = self.android_mapping.as_mut().unwrap();
        if !self.access.is_current()
            || interrupts::interrupts_enabled()
            || paging::entry_address(paging::read_cr3()) == slot.proposal.root
            || slot.admitted().is_err()
        {
            fail("android_mapping_release");
        }
        if slot.has_allocator_page() {
            // SAFETY: Remove only the newest edge under terminal exclusion.
            // The two image reductions and guarded stack remain in force.
            let base = self.launches[0].as_ref().unwrap().mapping();
            unsafe { slot.release_latest(base, allocator, circles, &mut self.access) };
            slot.allocator_name = None;
        }
        // SAFETY: The original three mappings are still retained. Restore
        // the protections under the same bootstrap exclusion as withdrawal.
        unsafe { self.restore_android_protections(allocator) };
        let slot = self.android_mapping.as_mut().unwrap();
        let base = self.launches[0].as_ref().unwrap().mapping();
        while slot.has_state() {
            // SAFETY: The same terminal exclusion covers every detachment.
            // Remove stacks before state, then the original thread pages.
            unsafe { slot.release_latest(base, allocator, circles, &mut self.access) };
        }
        if allocator.accounting() != slot.live {
            fail("android_mapping_remaining");
        }
        slot.committed = false;
        let graft = slot.graft.as_mut().unwrap();
        // SAFETY: Revoke selection, remove the parent, verify the complete
        // original tree and flush non-global translations before any release.
        unsafe {
            graft
                .detach(base, slot.owner.mapping(), &mut self.access)
                .unwrap_or_else(|_| fail("android_mapping_detach"));
            if base.verified_inactive_fingerprint(allocator, &mut self.access)
                != Ok(slot.fingerprint)
            {
                fail("android_mapping_restore");
            }
            paging::write_cr3(paging::read_cr3());
            if !self.access.is_current() {
                fail("android_mapping_flush");
            }
            graft
                .confirm_invalidation(base, slot.owner.mapping(), &mut self.access)
                .unwrap_or_else(|_| fail("android_mapping_invalidate"));
            slot.owner
                .confirm_withdrawal()
                .unwrap_or_else(|_| fail("android_mapping_withdraw"));
            if slot.owner.cleanup(allocator, &mut self.access).is_err()
                && slot.owner.cleanup(allocator, &mut self.access).is_err()
            {
                fail("android_mapping_cleanup");
            }
        }
        circles
            .detach_child(slot.proposal.caller.circle(), circle_child_kind::mapping)
            .unwrap_or_else(|_| fail("android_mapping_unbind"));
        if allocator.accounting() != slot.proposal.before
            || slot.owner.mapping().retained_leases() != 0
        {
            fail("android_mapping_leases");
        }
        self.android_mapping = None;
    }
}

// The primary and sibling own separate data and table leases. Check the
// complete rounded extent, including the unrequested tail of the last page.
fn prepare_zeroed(
    owner: &mut runtime_mapping<()>,
    allocator: &mut frame_allocator<'_>,
    access: &mut bootstrap_physical_access_group<3>,
    staged: proposal,
) -> frame_accounting {
    let before = staged.before;
    let pages = staged.requested.div_ceil(page_size);
    let bytes = pages * page_size;
    // SAFETY: Only the bound inactive lease of the retained owner is sampled
    // under exclusive dispatch. No candidate edge is published at this point.
    unsafe {
        owner.prepare(allocator, access, |candidate, _, memory| {
            let Some(data) = candidate.data_range(0) else {
                return false;
            };
            let mut block = [0; 128];
            data.length == bytes
                && (0..bytes).step_by(block.len()).all(|offset| {
                    let range = physical_range::new(data.base + offset, block.len() as u64);
                    source_memory::read(memory, range, &mut block) && block == [0; 128]
                })
        })
    }
    .unwrap_or_else(|_| fail("android_mapping_zero"));
    let live = allocator.accounting();
    if live.unavailable != before.unavailable
        || live.free.checked_add(pages as usize + 4) != Some(before.free)
        || live.data_owned != before.data_owned + pages as usize
        || live.table_owned != before.table_owned + 4
        || live.active_leases != before.active_leases + 2
        || live.bound_leases != before.bound_leases + 2
    {
        fail("android_mapping_accounting");
    }
    live
}

impl retained {
    #[inline(never)]
    fn publish_sibling(
        &mut self,
        caller: &staged_mapping,
        plan: runtime_plan,
        staged: proposal,
        allocator: &mut frame_allocator<'_>,
        circles: &mut circle_table,
        access: &mut bootstrap_physical_access_group<3>,
    ) {
        if self.has_allocator_page() || !self.attached(staged.caller, 0, staged.root) {
            fail("android_sibling_owner");
        }
        let (target, older, oldest) = match staged.requested {
            state_length if self.state.is_none() && staged.before == self.live => {
                (&mut self.state, None, None)
            }
            stack_length if self.stack.is_none() => {
                let state = self
                    .state
                    .as_ref()
                    .filter(|state| state.name.is_some() && staged.before == state.live)
                    .unwrap_or_else(|| fail("android_stack_owner"));
                (
                    &mut self.stack,
                    Some((state.graft.as_ref().unwrap(), state.owner.mapping())),
                    None,
                )
            }
            page_size if staged.address == allocator_start => {
                let state = self.state.as_ref().unwrap();
                let stack = self
                    .stack
                    .as_ref()
                    .filter(|stack| stack.live == staged.before && stack.stack_name.is_some())
                    .unwrap_or_else(|| fail("android_allocator_owner"));
                (
                    &mut self.allocator_page,
                    Some((stack.graft.as_ref().unwrap(), stack.owner.mapping())),
                    Some((state.graft.as_ref().unwrap(), state.owner.mapping())),
                )
            }
            _ => fail("android_sibling_size"),
        };
        let primary = self.graft.as_ref().unwrap();
        let primary_mapping = self.owner.mapping();
        let entry = target.insert(sibling {
            name: None,
            stack_name: None,
            proposal: staged,
            owner: runtime_mapping::new(plan, ()),
            graft: None,
            live: staged.before,
            committed: false,
        });
        entry.live = prepare_zeroed(&mut entry.owner, allocator, access, staged);
        let view = owners {
            caller,
            primary,
            primary_mapping,
            anonymous: entry.owner.mapping(),
            older,
            oldest,
        };
        // SAFETY: All owners are retained, inactive and exclusively
        // controlled by the prepared reply. Verify the empty sibling slot.
        let graft = unsafe { anonymous_graft::prepare(view, allocator, access) }
            .unwrap_or_else(|_| fail("android_sibling_graft"));
        circles
            .attach_child(staged.caller.circle(), circle_child_kind::mapping)
            .unwrap_or_else(|_| fail("android_sibling_child"));
        let graft = entry.graft.insert(graft);
        // SAFETY: Neither participant can resume during publication. Any
        // uncertain parent store halts with all owners and leases retained.
        unsafe {
            entry.owner.publish(|mapping, _, _| {
                let view = owners {
                    caller,
                    primary,
                    primary_mapping,
                    anonymous: mapping,
                    older,
                    oldest,
                };
                graft
                    .publish(view, allocator, access)
                    .unwrap_or_else(|_| fail("android_sibling_publish"));
                publication_result::published
            })
        }
        .unwrap_or_else(|_| fail("android_sibling_phase"));
        let view = owners {
            caller,
            primary,
            primary_mapping,
            anonymous: entry.owner.mapping(),
            older,
            oldest,
        };
        // SAFETY: All directories and the original caller tree remain
        // pinned. Only the composed caller root can be selected on commit.
        let root = unsafe { graft.admit_hardware_use(view, allocator, access) }
            .unwrap_or_else(|_| fail("android_sibling_admission"));
        if root != staged.root || allocator.accounting() != entry.live {
            fail("android_sibling_root");
        }
    }

    /// # Safety
    /// All tasks are terminal on the bootstrap root. Keep the primary
    /// directory, all surviving owners and the independent alias pinned.
    unsafe fn release_latest(
        &mut self,
        caller: &staged_mapping,
        allocator: &mut frame_allocator<'_>,
        circles: &mut circle_table,
        access: &mut bootstrap_physical_access_group<3>,
    ) {
        if !self.attached(self.proposal.caller, 0, self.proposal.root) {
            fail("android_sibling_binding");
        }
        let (target, older, oldest, previous) = if self.allocator_page.is_some() {
            let state = self.state.as_ref().unwrap();
            let stack = self.stack.as_ref().unwrap();
            (
                &mut self.allocator_page,
                Some((stack.graft.as_ref().unwrap(), stack.owner.mapping())),
                Some((state.graft.as_ref().unwrap(), state.owner.mapping())),
                stack.live,
            )
        } else if self.stack.is_some() {
            let state = self.state.as_ref().unwrap();
            (
                &mut self.stack,
                Some((state.graft.as_ref().unwrap(), state.owner.mapping())),
                None,
                state.live,
            )
        } else {
            (&mut self.state, None, None, self.live)
        };
        let entry = target.as_mut().unwrap();
        if entry.live != allocator.accounting() {
            fail("android_sibling_accounting");
        }
        entry.committed = false;
        let view = owners {
            caller,
            primary: self.graft.as_ref().unwrap(),
            primary_mapping: self.owner.mapping(),
            anonymous: entry.owner.mapping(),
            older,
            oldest,
        };
        let graft = entry.graft.as_mut().unwrap();
        view.verify_leases(allocator)
            .unwrap_or_else(|_| fail("android_sibling_leases"));
        // SAFETY: Remove only this edge, invalidate non-global translations
        // on the sole BSP and revalidate surviving owners before release.
        unsafe {
            graft
                .detach(view, access)
                .unwrap_or_else(|_| fail("android_sibling_detach"));
            paging::write_cr3(paging::read_cr3());
            if !access.is_current() {
                fail("android_sibling_flush");
            }
            graft
                .confirm_invalidation(view, access)
                .unwrap_or_else(|_| fail("android_sibling_invalidate"));
            entry
                .owner
                .confirm_withdrawal()
                .unwrap_or_else(|_| fail("android_sibling_withdraw"));
            if entry.owner.cleanup(allocator, access).is_err()
                && entry.owner.cleanup(allocator, access).is_err()
            {
                fail("android_sibling_cleanup");
            }
        }
        circles
            .detach_child(entry.proposal.caller.circle(), circle_child_kind::mapping)
            .unwrap_or_else(|_| fail("android_sibling_unbind"));
        if allocator.accounting() != previous || entry.owner.mapping().retained_leases() != 0 {
            fail("android_sibling_restore");
        }
        *target = None;
    }
}
