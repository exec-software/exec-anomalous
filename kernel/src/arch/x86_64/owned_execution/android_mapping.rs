//! Thread storage and one independent anonymous sibling in a suspended launch.
//! A proposal records placement and identity. Only a live, prepared scheduler
//! reply can publish it, using the same retained root and allocator.
use super::*;
#[path = "android_name.rs"]
mod name;
use crate::arch::x86_64::dispatcher_runtime::fail;
use crate::arch::x86_64::interrupts;
use crate::arch::x86_64::owned_mapping::pdpt_graft::anonymous::{anonymous_graft, owners};
use crate::arch::x86_64::owned_mapping::pdpt_graft::pdpt_graft;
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

pub(super) struct retained {
    pub(super) proposal: proposal,
    owner: runtime_mapping<()>,
    graft: Option<pdpt_graft>,
    fingerprint: u64,
    state: Option<state_allocation>,
    live: frame_accounting,
    committed: bool,
}

struct state_allocation {
    name: Option<name::binding>,
    proposal: proposal,
    owner: runtime_mapping<()>,
    graft: Option<anonymous_graft>,
    live: frame_accounting,
    committed: bool,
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

    pub(super) fn composition<'a>(
        &'a self,
        caller: &'a staged_mapping,
    ) -> Result<(&'a anonymous_graft, owners<'a>), user_copy_error> {
        let (primary, primary_mapping) = self.admitted()?;
        let state = self
            .state
            .as_ref()
            .ok_or(user_copy_error::owner_unavailable)?;
        if !state.committed || state.owner.phase() != runtime_phase::published {
            return Err(user_copy_error::owner_unavailable);
        }
        Ok((
            state
                .graft
                .as_ref()
                .ok_or(user_copy_error::owner_unavailable)?,
            owners {
                caller,
                primary,
                primary_mapping,
                anonymous: state.owner.mapping(),
                older: None,
            },
        ))
    }

    pub(super) fn attached(&self, caller: task_identity, index: usize, root: u64) -> bool {
        index == 0
            && self.proposal.caller == caller
            && self.proposal.root == root
            && self.admitted().is_ok()
            && self.state.as_ref().is_none_or(|state| {
                state.committed
                    && state.proposal.caller == caller
                    && state.proposal.root == root
                    && state.proposal.veil == self.proposal.veil
                    && state.proposal.before == self.live
                    && state.graft.is_some()
                    && state.owner.phase() == runtime_phase::published
            })
    }

    pub(super) fn successor(&self, call: &scheduler_call_authorization) -> bool {
        let previous = self
            .state
            .as_ref()
            .map_or(self.proposal.correlation, |state| {
                state.proposal.correlation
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

    pub(in crate::arch::x86_64) fn android_state_named(&self) -> bool {
        self.android_mapping
            .as_ref()
            .and_then(|slot| slot.state.as_ref())
            .is_some_and(|state| state.name.is_some())
    }

    fn name_owner(
        &mut self,
        prepared: &prepared_scheduler_call_reply<'_>,
    ) -> &mut state_allocation {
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

    // Consume the next ticket only at commit. A refused result must leave
    // the live name anchored to the preceding publication.
    pub(in crate::arch::x86_64) fn commit_android_named_successor(
        &mut self,
        prepared: prepared_scheduler_call_reply<'_>,
        fresh: [u8; name::width],
    ) {
        let state = self.name_owner(&prepared);
        let ticket = prepared.authorization().correlation_words();
        let checked = state
            .name
            .and_then(|name| name.successor(ticket, fresh))
            .unwrap_or_else(|| fail("android_name_successor"));
        prepared.commit();
        state.name = Some(checked);
    }

    pub(in crate::arch::x86_64) fn android_mapping_baseline(
        &self,
        initial: frame_accounting,
    ) -> frame_accounting {
        match &self.android_mapping {
            None => initial,
            Some(slot) if slot.proposal.before == initial && !slot.has_state() => slot.live,
            _ => fail("android_mapping_baseline"),
        }
    }

    fn android_plan(&self, before: frame_accounting) -> runtime_plan {
        let launch = self.launches[0].as_ref().unwrap();
        if !launch.has_multi_region_profile() || self.loader_mapping.is_some() {
            fail("android_mapping_owner");
        }
        let retained;
        let (occupied, address, requested, limit) = match &self.android_mapping {
            None => (&[][..], start, length, budget),
            Some(slot) if slot.live == before && !slot.has_state() => {
                retained = [slot.owner.geometry()];
                (
                    &retained[..],
                    state_start,
                    state_length,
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
        let base = self.launches[0].as_ref().unwrap().mapping();
        if let Some(slot) = self.android_mapping.as_mut() {
            slot.publish_state(base, plan, staged, allocator, circles, &mut self.access);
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
                .as_ref()
                .is_none_or(|state| state.owner.mapping().disjoint_from(data)))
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
        let base = self.launches[0].as_ref().unwrap().mapping();
        if slot.has_state() {
            // SAFETY: The same terminal exclusion covers both detachments.
            unsafe { slot.release_state(base, allocator, circles, &mut self.access) };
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
    fn publish_state(
        &mut self,
        caller: &staged_mapping,
        plan: runtime_plan,
        staged: proposal,
        allocator: &mut frame_allocator<'_>,
        circles: &mut circle_table,
        access: &mut bootstrap_physical_access_group<3>,
    ) {
        if self.state.is_some()
            || !self.attached(staged.caller, 0, staged.root)
            || staged.before != self.live
            || staged.requested != state_length
        {
            fail("android_state_owner");
        }
        let primary = self.graft.as_ref().unwrap();
        let primary_mapping = self.owner.mapping();
        let state = self.state.insert(state_allocation {
            name: None,
            proposal: staged,
            owner: runtime_mapping::new(plan, ()),
            graft: None,
            live: staged.before,
            committed: false,
        });
        state.live = prepare_zeroed(&mut state.owner, allocator, access, staged);
        let view = owners {
            caller,
            primary,
            primary_mapping,
            anonymous: state.owner.mapping(),
            older: None,
        };
        // SAFETY: All three owners are retained, inactive and exclusively
        // controlled by the prepared reply. Verify the empty sibling slot.
        let graft = unsafe { anonymous_graft::prepare(view, allocator, access) }
            .unwrap_or_else(|_| fail("android_state_graft"));
        circles
            .attach_child(staged.caller.circle(), circle_child_kind::mapping)
            .unwrap_or_else(|_| fail("android_state_child"));
        let graft = state.graft.insert(graft);
        // SAFETY: Neither participant can resume during publication. Any
        // uncertain parent store halts with all owners and leases retained.
        unsafe {
            state.owner.publish(|mapping, _, _| {
                let view = owners {
                    caller,
                    primary,
                    primary_mapping,
                    anonymous: mapping,
                    older: None,
                };
                graft
                    .publish(view, allocator, access)
                    .unwrap_or_else(|_| fail("android_state_publish"));
                publication_result::published
            })
        }
        .unwrap_or_else(|_| fail("android_state_phase"));
        let view = owners {
            caller,
            primary,
            primary_mapping,
            anonymous: state.owner.mapping(),
            older: None,
        };
        // SAFETY: Both directories and the original caller tree remain
        // pinned. Only the composed caller root can be selected on commit.
        let root = unsafe { graft.admit_hardware_use(view, allocator, access) }
            .unwrap_or_else(|_| fail("android_state_admission"));
        if root != staged.root || allocator.accounting() != state.live {
            fail("android_state_root");
        }
    }

    /// # Safety
    /// All tasks are terminal on the bootstrap root. Keep the primary
    /// directory, both sets of leases and the independent alias pinned.
    unsafe fn release_state(
        &mut self,
        caller: &staged_mapping,
        allocator: &mut frame_allocator<'_>,
        circles: &mut circle_table,
        access: &mut bootstrap_physical_access_group<3>,
    ) {
        if !self.attached(self.proposal.caller, 0, self.proposal.root) {
            fail("android_state_binding");
        }
        let state = self.state.as_mut().unwrap();
        if state.live != allocator.accounting() {
            fail("android_state_accounting");
        }
        state.committed = false;
        let view = owners {
            caller,
            primary: self.graft.as_ref().unwrap(),
            primary_mapping: self.owner.mapping(),
            anonymous: state.owner.mapping(),
            older: None,
        };
        let graft = state.graft.as_mut().unwrap();
        view.verify_leases(allocator)
            .unwrap_or_else(|_| fail("android_state_leases"));
        // SAFETY: Remove only this edge, invalidate non-global translations
        // on the sole BSP and revalidate the surviving primary before free.
        unsafe {
            graft
                .detach(view, access)
                .unwrap_or_else(|_| fail("android_state_detach"));
            paging::write_cr3(paging::read_cr3());
            if !access.is_current() {
                fail("android_state_flush");
            }
            graft
                .confirm_invalidation(view, access)
                .unwrap_or_else(|_| fail("android_state_invalidate"));
            state
                .owner
                .confirm_withdrawal()
                .unwrap_or_else(|_| fail("android_state_withdraw"));
            if state.owner.cleanup(allocator, access).is_err()
                && state.owner.cleanup(allocator, access).is_err()
            {
                fail("android_state_cleanup");
            }
        }
        circles
            .detach_child(state.proposal.caller.circle(), circle_child_kind::mapping)
            .unwrap_or_else(|_| fail("android_state_unbind"));
        if allocator.accounting() != self.live || state.owner.mapping().retained_leases() != 0 {
            fail("android_state_restore");
        }
        self.state = None;
    }
}
