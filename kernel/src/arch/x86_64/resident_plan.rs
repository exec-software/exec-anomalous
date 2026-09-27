#![cfg_attr(not(test), allow(dead_code))]
#![forbid(unsafe_code)]

//! Checked geometry for one bounded low supervisor island and a borrowed alias.
//!
//! These numbers prove neither residency nor authority. The activation caller
//! must prove that every executing path, live stack, descriptor, and exception
//! stack is covered, and retain ownership/lifetimes of all borrowed storage.

use super::mapping_plan::{mapping_plan, table_frame_capacity, table_level};
use super::paging::{self, no_execute, page_permissions, page_size, present, writable};

pub(super) const resident_capacity: usize = 8;
pub(super) const resident_limit: u64 = 2 * 1024 * 1024;
pub(super) const resident_alias_slot: usize = 288;
pub(super) const resident_alias_base: u64 = 0xffff_9000_0000_0000;
const accessed: u64 = 1 << 5;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum resident_error {
    empty,
    capacity_exhausted,
    invalid_extent,
    invalid_permissions,
    overlap,
    user_collision,
    missing_low_branch,
    invalid_alias,
    invalid_budget,
    table_budget_exhausted,
    changed_table_count,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct resident_request {
    pub virtual_address: u64,
    pub page_count: u64,
    pub permissions: page_permissions,
}

/// One identity-mapped supervisor interval, with no ownership claim.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct resident_region {
    start: u64,
    end: u64,
    permissions: page_permissions,
}

impl resident_region {
    pub(super) const fn start(self) -> u64 {
        self.start
    }

    pub(super) const fn end(self) -> u64 {
        self.end
    }

    pub(super) const fn permissions(self) -> page_permissions {
        self.permissions
    }
}

/// An immutable bounded profile, not evidence that its borrowed pages are live.
#[derive(Debug, Eq, PartialEq)]
pub(super) struct resident_plan {
    regions: [Option<resident_region>; resident_capacity],
    alias_entry: u64,
    table_count: usize,
    table_budget: usize,
}

impl resident_plan {
    pub(super) fn new(
        user: &mapping_plan,
        requests: &[resident_request],
        borrowed_alias_entry: u64,
        table_budget: usize,
    ) -> Result<Self, resident_error> {
        if requests.is_empty() {
            return Err(resident_error::empty);
        }
        if requests.len() > resident_capacity {
            return Err(resident_error::capacity_exhausted);
        }
        if !(1..=table_frame_capacity).contains(&table_budget) {
            return Err(resident_error::invalid_budget);
        }
        let child = paging::entry_address(borrowed_alias_entry);
        let alias_entry = child | present | writable | no_execute;
        if child == 0
            || child >= paging::identity_map_limit
            || borrowed_alias_entry & !accessed != alias_entry
            || paging::indexes(resident_alias_base).pml4 != resident_alias_slot
        {
            return Err(resident_error::invalid_alias);
        }
        let table_count = user
            .tables()
            .len()
            .checked_add(1)
            .ok_or(resident_error::table_budget_exhausted)?;
        let mut plan = Self {
            regions: [None; resident_capacity],
            alias_entry,
            table_count,
            table_budget,
        };
        plan.validate_user_plan(user)?;
        for (index, request) in requests.iter().enumerate() {
            let start = request.virtual_address;
            let end = request
                .page_count
                .checked_mul(page_size)
                .and_then(|length| start.checked_add(length))
                .filter(|end| *end > start && *end <= resident_limit)
                .ok_or(resident_error::invalid_extent)?;
            if !start.is_multiple_of(page_size) {
                return Err(resident_error::invalid_extent);
            }
            if request.permissions.user || paging::leaf_flags(request.permissions).is_none() {
                return Err(resident_error::invalid_permissions);
            }
            if plan
                .regions()
                .any(|other| start < other.end && other.start < end)
            {
                return Err(resident_error::overlap);
            }
            plan.regions[index] = Some(resident_region {
                start,
                end,
                permissions: request.permissions,
            });
        }
        plan.regions[..requests.len()]
            .sort_unstable_by_key(|region| region.map(|range| range.start));
        Ok(plan)
    }

    /// Recheck compatibility when the resident profile is attached to an owner.
    pub(super) fn validate_user_plan(&self, user: &mapping_plan) -> Result<(), resident_error> {
        if user
            .regions()
            .any(|region| region.extent().start() < resident_limit)
        {
            return Err(resident_error::user_collision);
        }
        for level in [table_level::directory_pointer, table_level::directory] {
            if !user
                .tables()
                .iter()
                .any(|node| node.level() == level && node.prefix() == 0)
            {
                return Err(resident_error::missing_low_branch);
            }
        }
        let count = user
            .tables()
            .len()
            .checked_add(1)
            .ok_or(resident_error::table_budget_exhausted)?;
        if count > self.table_budget || count > table_frame_capacity {
            return Err(resident_error::table_budget_exhausted);
        }
        if count != self.table_count {
            return Err(resident_error::changed_table_count);
        }
        Ok(())
    }

    pub(super) fn regions(&self) -> impl Iterator<Item = &resident_region> {
        self.regions.iter().flatten()
    }

    pub(super) const fn alias_entry(&self) -> u64 {
        self.alias_entry
    }

    pub(super) const fn alias_slot(&self) -> usize {
        resident_alias_slot
    }

    pub(super) const fn table_count(&self) -> usize {
        self.table_count
    }
}

#[cfg(test)]
mod tests {
    use super::super::mapping_plan::{mapping_budget, mapping_request};
    use super::super::paging::{huge_page, ownership_marker, user_accessible};
    use super::*;

    const alias: u64 = 0x13000 | present | writable | no_execute;
    const read_execute: page_permissions = page_permissions {
        user: false,
        writable: false,
        executable: true,
    };
    const read_write: page_permissions = page_permissions {
        user: false,
        writable: true,
        executable: false,
    };

    fn user(address: u64, pages: u64) -> mapping_plan {
        mapping_plan::new(
            &[mapping_request {
                virtual_address: address,
                page_count: pages,
                permissions: page_permissions {
                    user: true,
                    writable: false,
                    executable: true,
                },
            }],
            &[],
            mapping_budget {
                data_pages: u64::MAX,
                table_frames: table_frame_capacity,
            },
        )
        .unwrap()
    }

    fn request(address: u64, pages: u64, permissions: page_permissions) -> resident_request {
        resident_request {
            virtual_address: address,
            page_count: pages,
            permissions,
        }
    }

    #[test]
    fn disjoint_residency_is_sorted_and_leaves_gaps_undescribed() {
        let user = user(0x400000, 1);
        let profile = resident_plan::new(
            &user,
            &[
                request(0x18000, 16, read_write),
                request(0x110000, 2, read_write),
                request(0x100000, 8, read_execute),
            ],
            alias | accessed,
            5,
        )
        .unwrap();
        assert_eq!(profile.table_count(), 5);
        assert_eq!(profile.alias_entry(), alias);
        assert_eq!(profile.alias_slot(), 288);
        let mut regions = profile.regions();
        assert_eq!(regions.next().unwrap().start(), 0x18000);
        let text = regions.next().unwrap();
        assert_eq!(
            (text.start(), text.end(), text.permissions()),
            (0x100000, 0x108000, read_execute)
        );
        assert_eq!(regions.next().unwrap().start(), 0x110000);
        assert!(regions.next().is_none());
    }

    #[test]
    fn malformed_extents_overlap_and_user_permissions_are_rejected() {
        let user = user(0x400000, 1);
        for item in [
            request(0x100000, 0, read_execute),
            request(0x100001, 1, read_execute),
            request(resident_limit - page_size, 2, read_execute),
            request(u64::MAX - page_size + 1, 1, read_execute),
            request(0, u64::MAX, read_execute),
        ] {
            assert_eq!(
                resident_plan::new(&user, &[item], alias, 5),
                Err(resident_error::invalid_extent)
            );
        }
        for permissions in [
            page_permissions {
                user: true,
                ..read_execute
            },
            page_permissions {
                writable: true,
                ..read_execute
            },
        ] {
            assert_eq!(
                resident_plan::new(&user, &[request(0x100000, 1, permissions)], alias, 5),
                Err(resident_error::invalid_permissions)
            );
        }
        assert_eq!(
            resident_plan::new(
                &user,
                &[
                    request(0x100000, 3, read_execute),
                    request(0x102000, 2, read_write),
                ],
                alias,
                5
            ),
            Err(resident_error::overlap)
        );
        assert!(
            resident_plan::new(
                &user,
                &[
                    request(0x100000, 2, read_execute),
                    request(0x102000, 2, read_write),
                ],
                alias,
                5
            )
            .is_ok()
        );
    }

    #[test]
    fn alias_requires_exact_supervisor_writable_nx_parent_and_valid_child() {
        let user = user(0x400000, 1);
        let regions = [request(0x100000, 1, read_execute)];
        for entry in [
            present | writable | no_execute,
            (1 << 32) | present | writable | no_execute,
            alias & !present,
            alias & !writable,
            alias & !no_execute,
            alias | user_accessible,
            alias | huge_page,
            alias | ownership_marker,
            alias | (1 << 8),
            alias | (1 << 6),
            alias | (1 << 4),
            alias | (1 << 59),
        ] {
            assert_eq!(
                resident_plan::new(&user, &regions, entry, 5),
                Err(resident_error::invalid_alias)
            );
        }
    }

    #[test]
    fn low_user_collision_and_missing_shared_branch_are_rejected() {
        let regions = [request(0x100000, 1, read_execute)];
        assert_eq!(
            resident_plan::new(&user(0x1000, 1), &regions, alias, 5),
            Err(resident_error::user_collision)
        );
        for address in [1 << 30, 1 << 39] {
            assert_eq!(
                resident_plan::new(&user(address, 1), &regions, alias, 5),
                Err(resident_error::missing_low_branch)
            );
        }
        let profile = resident_plan::new(&user(0x400000, 1), &regions, alias, 32).unwrap();
        assert_eq!(
            profile.validate_user_plan(&user(0x400000, 513)),
            Err(resident_error::changed_table_count)
        );
    }

    #[test]
    fn resident_and_combined_table_capacities_are_exact() {
        let user_plan = user(0x400000, 1);
        let eight = core::array::from_fn::<_, resident_capacity, _>(|index| {
            request(0x100000 + index as u64 * page_size, 1, read_execute)
        });
        let nine = [request(0x100000, 1, read_execute); resident_capacity + 1];
        assert!(resident_plan::new(&user_plan, &eight, alias, 5).is_ok());
        assert_eq!(
            resident_plan::new(&user_plan, &nine, alias, 5),
            Err(resident_error::capacity_exhausted)
        );
        assert_eq!(
            resident_plan::new(&user_plan, &[], alias, 5),
            Err(resident_error::empty)
        );
        for budget in [0, table_frame_capacity + 1] {
            assert_eq!(
                resident_plan::new(&user_plan, &eight, alias, budget),
                Err(resident_error::invalid_budget)
            );
        }
        assert_eq!(
            resident_plan::new(&user_plan, &eight, alias, 4),
            Err(resident_error::table_budget_exhausted)
        );
        let exact = user(resident_limit, 28 * 512);
        assert_eq!(exact.tables().len(), 31);
        assert_eq!(
            resident_plan::new(&exact, &eight, alias, 32)
                .unwrap()
                .table_count(),
            32
        );
        let exceeded = user(resident_limit, 29 * 512);
        assert_eq!(exceeded.tables().len(), 32);
        assert_eq!(
            resident_plan::new(&exceeded, &eight, alias, 32),
            Err(resident_error::table_budget_exhausted)
        );
    }
}
