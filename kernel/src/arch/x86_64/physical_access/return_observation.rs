//! Private read-only observation for one retained-return composition check.
//! Every table word is still read; only stable control/alias checks are scoped.

use super::{bootstrap_physical_access_group, paging, physical_range, ptr};

/// No pointer, copy admission or mutation operation is exposed by this scope.
/// It must finish before its caller can accept the observed return frame.
#[must_use = "finish the observation before accepting its tree result"]
pub(in crate::arch::x86_64) struct return_table_observation<'a, const task_count: usize> {
    access: observation_access<'a, task_count>,
    root: u64,
}

// Production has one concrete backend and no effectful callback or constructor
// accepting synthetic control observations. Host backing exists only in tests.
enum observation_access<'a, const task_count: usize> {
    hardware(&'a bootstrap_physical_access_group<task_count>),
    #[cfg(test)]
    backing {
        owner: &'a bootstrap_physical_access_group<task_count>,
        memory: &'a tests::backing,
    },
}

impl<const task_count: usize> observation_access<'_, task_count> {
    fn owner(&self) -> &bootstrap_physical_access_group<task_count> {
        match self {
            Self::hardware(owner) => owner,
            #[cfg(test)]
            Self::backing { owner, .. } => owner,
        }
    }

    fn current(&self) -> Option<u64> {
        match self {
            Self::hardware(owner) => {
                let root = paging::read_cr3();
                (owner.is_current() && paging::read_cr3() == root).then_some(root)
            }
            #[cfg(test)]
            Self::backing { owner, memory } => memory.current(owner),
        }
    }

    fn active_root(&self) -> u64 {
        match self {
            Self::hardware(_) => paging::entry_address(paging::read_cr3()),
            #[cfg(test)]
            Self::backing { memory, .. } => memory.root.get(),
        }
    }

    unsafe fn read(&self, address: u64, _physical: u64) -> Option<u64> {
        match self {
            Self::hardware(_) => {
                // SAFETY: The scope caller retains readable owned RAM and the
                // complete word's alias was checked immediately before this.
                Some(unsafe { ptr::read_volatile(address as *const u64) })
            }
            #[cfg(test)]
            Self::backing { memory, .. } => memory.read(_physical),
        }
    }
}

impl<const task_count: usize> bootstrap_physical_access_group<task_count> {
    /// Observe retained table words without repeating control reads per word.
    ///
    /// # Safety
    /// Sole BSP, IF clear/NMI masked throughout the observation. The caller
    /// retains the exact owners, allocator bindings and readable table RAM.
    /// No software root, control, alias, table, source or owner mutation,
    /// scheduling, effectful callback or user return may intervene before finish.
    /// Endpoint checks cannot make an intervening alias teardown safe. Only
    /// scalar reads may escape; their return-admission result depends on finish.
    pub(in crate::arch::x86_64) unsafe fn observe_return_tables(
        &self,
    ) -> Option<return_table_observation<'_, task_count>> {
        return_table_observation::begin(observation_access::hardware(self))
    }
}

impl<'a, const task_count: usize> return_table_observation<'a, task_count> {
    fn begin(access: observation_access<'a, task_count>) -> Option<Self> {
        access.owner().window?;
        let root = access.current()?;
        Some(Self { access, root })
    }

    /// # Safety
    /// The exact complete word is retained readable RAM belonging to a table
    /// owner. Its address must be derived from that owner, never an observed PTE.
    /// The construction exclusion contract still holds through finish.
    pub(in crate::arch::x86_64) unsafe fn read_word(&mut self, physical: u64) -> Option<u64> {
        if !physical.is_multiple_of(8) {
            return None;
        }
        let address = self
            .access
            .owner()
            .window?
            .plan_virtual_extent(physical_range::new(physical, 8))
            .ok()?
            .base();
        // SAFETY: The complete aligned alias extent and the caller's retained
        // RAM authority remain valid under the scope's no-mutation contract.
        unsafe { self.access.read(address, physical) }
    }

    pub(in crate::arch::x86_64) fn active_root(&self) -> u64 {
        self.access.active_root()
    }

    /// Always inspect the endpoint, including after a failed tree observation.
    /// Another registered root is insufficient: it must be the exact entry root.
    pub(in crate::arch::x86_64) fn finish(self, tree_valid: bool) -> bool {
        let current = self.access.current();
        tree_valid && current == Some(self.root)
    }
}

#[cfg(test)]
mod tests;
