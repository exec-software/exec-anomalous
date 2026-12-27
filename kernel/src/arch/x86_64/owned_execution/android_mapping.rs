//! One standalone anonymous subtree for a suspended multi-region launch.
//! A proposal records placement and identity. Only a live, prepared scheduler
//! reply can publish it, using the same retained root and allocator.
use super::*;
use crate::arch::x86_64::dispatcher_runtime::fail;
use crate::arch::x86_64::interrupts;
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
}

pub(super) struct retained {
    pub(super) proposal: proposal,
    owner: runtime_mapping<()>,
    graft: Option<pdpt_graft>,
    fingerprint: u64,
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

    pub(super) fn attached(&self, caller: task_identity, index: usize, root: u64) -> bool {
        index == 0
            && self.proposal.caller == caller
            && self.proposal.root == root
            && self.admitted().is_ok()
    }

    pub(super) fn successor(&self, call: &scheduler_call_authorization) -> bool {
        let previous = self.proposal.correlation;
        let current = call.correlation_words();
        self.proposal.caller == call.caller()
            && self.proposal.veil == call.veil()
            && current[..2] == previous[..2]
            && current[2] > previous[3]
            && current[2].checked_add(1) == Some(current[3])
    }
}

impl owned_execution_group<3> {
    fn android_plan(&self) -> runtime_plan {
        let launch = self.launches[0].as_ref().unwrap();
        if !launch.has_multi_region_profile()
            || self.loader_mapping.is_some()
            || self.android_mapping.is_some()
        {
            fail("android_mapping_owner");
        }
        let plan = runtime_plan::place_anonymous(
            launch.mapping().plan(),
            &[],
            start..start + (1 << 30),
            length,
            budget,
        )
        .unwrap_or_else(|_| fail("android_mapping_plan"));
        if plan.geometry().start() != start || plan.geometry().end() != start + length {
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
        let plan = self.android_plan();
        (
            proposal {
                caller: call.caller(),
                veil: call.veil(),
                root: self.root(caller).unwrap_or_else(|e| fail(e)),
                correlation: call.correlation_words(),
                before,
                address: plan.geometry().start(),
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
            live: staged.before,
            committed: false,
        });
        let slot = self.android_mapping.as_mut().unwrap();
        // SAFETY: Only the bound inactive data lease is sampled. Check all
        // three pages before publication, including their last bytes.
        unsafe {
            slot.owner
                .prepare(allocator, &mut self.access, |candidate, _, memory| {
                    let Some(data) = candidate.data_range(0) else {
                        return false;
                    };
                    let mut block = [0; 128];
                    data.length == length
                        && (0..length).step_by(block.len()).all(|offset| {
                            let range = physical_range::new(data.base + offset, block.len() as u64);
                            source_memory::read(memory, range, &mut block) && block == [0; 128]
                        })
                })
        }
        .unwrap_or_else(|_| fail("android_mapping_zero"));
        let before = staged.before;
        let live = allocator.accounting();
        if live.unavailable != before.unavailable
            || live.free.checked_add(7) != Some(before.free)
            || live.data_owned != before.data_owned + 3
            || live.table_owned != before.table_owned + 4
            || live.active_leases != before.active_leases + 2
            || live.bound_leases != before.bound_leases + 2
        {
            fail("android_mapping_accounting");
        }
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
        slot.owner
            .mapping()
            .disjoint_from(data)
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
            || allocator.accounting() != slot.live
        {
            fail("android_mapping_release");
        }
        slot.committed = false;
        let base = self.launches[0].as_ref().unwrap().mapping();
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
