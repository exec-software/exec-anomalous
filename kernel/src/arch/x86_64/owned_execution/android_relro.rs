//! Reversible protection of the complete RELRO segment in the retained
//! Android interpreter. Its original pages already contain relocations.
use super::*;
use crate::arch::x86_64::linux_loader_reply::follows_mapping;
use crate::arch::x86_64::owned_execution::loader_mapping_lifetime::execute_controls_valid;

pub(in crate::arch::x86_64) const base: u64 = 0x6018_0000;
pub(in crate::arch::x86_64) const bytes: u64 = 10 * page_size;

impl owned_execution_group<3> {
    pub(in crate::arch::x86_64) fn android_relro_ticket(&self) -> Option<[u64; 4]> {
        self.android_mapping.as_ref()?.relro_ticket
    }

    // Revalidate the complete composed tree around the permission stores.
    // In particular, a matching virtual address in a different allocation
    // cannot supply either the RELRO pages or their writable neighbour.
    #[inline(never)]
    fn android_relro_paths(
        &mut self,
        allocator: &frame_allocator<'_>,
        current: u64,
    ) -> [[u64; 4]; 10] {
        let slot = self.android_mapping.as_ref().unwrap();
        let launch = self.launches[0].as_ref().unwrap();
        let caller = launch.mapping();
        let (graft, view) = slot
            .composition(caller)
            .unwrap_or_else(|_| fail("android_relro_composition"));
        let root = slot.proposal.root;
        if !execute_controls_valid()
            || !self.access.is_current()
            || paging::read_cr3() != current
            || paging::entry_address(current) == root
            || launch.task() != Some(slot.proposal.caller)
            || launch.stack_region() != 8
            || !slot.attached(slot.proposal.caller, 0, root)
            || !self.android_stack_named()
            || !self.has_android_stack_guard()
            || slot.stack.as_ref().unwrap().live != allocator.accounting()
            || view.verify_leases(allocator).is_err()
        {
            fail("android_relro_owner");
        }
        let mut regions = caller.plan().regions().skip(6);
        let image = regions
            .next()
            .unwrap_or_else(|| fail("android_relro_region"));
        let data = regions.next().unwrap_or_else(|| fail("android_relro_data"));
        if image.extent().start() != base
            || image.extent().end() != base + bytes
            || data.extent().start() != 0x6018_c000
            || data.extent().end() != 0x601a_9000
            || [image, data].iter().any(|region| {
                let flags = region.permissions();
                !flags.user || !flags.writable || flags.executable
            })
        {
            fail("android_relro_geometry");
        }
        // SAFETY: The sole BSP has the independent privileged alias selected.
        // The original launch and all three attached owners remain pinned.
        unsafe {
            if graft.verify_selection(view, &mut self.access) != Ok(root) {
                fail("android_relro_walk");
            }
            caller
                .observe_android_readonly(base, &mut self.access)
                .unwrap_or_else(|_| fail("android_relro_paths"))
        }
    }

    #[inline(never)]
    fn change_android_relro(
        &mut self,
        allocator: &frame_allocator<'_>,
        current: u64,
        restoring: bool,
    ) {
        let mut expected = self.android_relro_paths(allocator, current);
        for path in &mut expected {
            if (path[3] & paging::writable != 0) == restoring {
                fail("android_relro_permissions");
            }
            path[3] ^= paging::writable;
        }
        let launch = self.launches[0].as_mut().unwrap();
        // SAFETY: A prepared scheduler reply or terminal bootstrap exclusion
        // prevents selection. All owners stay live on any uncertain store.
        // No PCID or global translations are admitted by execute_controls_valid.
        unsafe {
            let caller = launch
                .committed_mapping_mut()
                .unwrap_or_else(|_| fail("android_relro_launch"));
            let changed = if restoring {
                caller.withdraw_android_readonly(base, &mut self.access)
            } else {
                caller.protect_android_readonly(base, &mut self.access)
            };
            if changed != Ok(expected) || paging::read_cr3() != current {
                fail("android_relro_change");
            }
            paging::write_cr3(current);
        }
        if self.android_relro_paths(allocator, current) != expected {
            fail("android_relro_readback");
        }
    }

    pub(in crate::arch::x86_64) fn protect_android_relro(
        &mut self,
        allocator: &frame_allocator<'_>,
        circles: &circle_table,
        prepared: &prepared_scheduler_call_reply<'_>,
        request: [u64; 3],
    ) {
        let call = prepared.authorization();
        let ticket = call.correlation_words();
        let (caller, current) = self
            .suspended_caller_index(prepared.tasks(), circles, prepared.scheduler(), call)
            .unwrap_or_else(|_| fail("android_relro_caller"));
        let slot = self.android_mapping.as_ref().unwrap();
        if caller != 0
            || request != [base, bytes, 1]
            || slot.relro_ticket.is_some()
            || !slot.successor(call)
            || prepared.transition().task() != call.caller()
            || prepared.transition().context() != scheduler_context::saved
            || prepared.transition().sequence() != ticket[3]
            || !follows_mapping(slot.stack.as_ref().unwrap().proposal.correlation, ticket, 4)
        {
            fail("android_relro_binding");
        }
        self.change_android_relro(allocator, current, false);
        self.android_mapping.as_mut().unwrap().relro_ticket = Some(ticket);
    }

    /// # Safety
    /// The independent bootstrap root is current and all tasks and their
    /// continuations have irrevocably retired. No owner has been detached.
    pub(super) unsafe fn restore_android_relro(&mut self, allocator: &frame_allocator<'_>) {
        if self.android_relro_ticket().is_some() {
            self.change_android_relro(allocator, paging::read_cr3(), true);
            self.android_mapping.as_mut().unwrap().relro_ticket = None;
        }
    }
}
