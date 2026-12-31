#![cfg_attr(not(test), allow(dead_code))]
#![forbid(unsafe_code)]

//! Trusted geometry for the controlled executable-source qualification caller.
//! Executable/source metadata cannot select this launch profile. These inert
//! facts are shared by its boot controller and modeled launch integration test.

use super::mapping_plan::{mapping_budget, mapping_plan, mapping_request, reserved_request};
use super::owned_source_plan::{launch_input, source_span};
use super::paging::{cache_policy, page_permissions, page_size};
use super::user_entry_plan::user_entry_plan;
use crate::task::{executable_interval, executable_interval_set};

pub(super) const caller_code: u64 = 0x400000;
pub(super) const caller_stack: u64 = 0x7fff_0000_0000;
pub(super) const caller_stack_end: u64 = caller_stack + 16 * page_size;
pub(super) const source_length: u64 = 3 * page_size;
pub(super) const stack_region: usize = 8;

const fn region(address: u64, pages: u64, writable: bool, executable: bool) -> mapping_request {
    mapping_request {
        virtual_address: address,
        page_count: pages,
        permissions: page_permissions {
            user: true,
            writable,
            executable,
            cache: cache_policy::write_back,
        },
    }
}

pub(super) const regions: [mapping_request; 9] = [
    region(caller_code, 1, false, true),
    region(0x800000, 2, true, false),
    region(0x1000000, 1, false, false),
    region(0x1200000, 1, false, false),
    region(0x1400000, 1, false, false),
    region(0x1600000, 1, false, false),
    region(0x1800000, 1, false, false),
    region(0x1a00000, 1, false, false),
    region(caller_stack, 16, true, false),
];
pub(super) const reservations: [reserved_request; 3] = [
    reserved_request {
        virtual_address: 0,
        page_count: 512,
    },
    reserved_request {
        virtual_address: caller_stack - page_size,
        page_count: 1,
    },
    reserved_request {
        virtual_address: caller_stack_end,
        page_count: 1,
    },
];
pub(super) const spans: [source_span; 1] = [source_span {
    destination: caller_code,
    source_offset: 0,
    length: page_size,
}];
const intervals: [executable_interval; 1] = [executable_interval {
    start: caller_code,
    end: caller_code + page_size,
}];

pub(super) fn input() -> launch_input<'static> {
    launch_input {
        regions: &regions,
        reservations: &reservations,
        budget: mapping_budget {
            data_pages: 25,
            table_frames: 32,
        },
        spans: &spans,
        executable: executable_interval_set::new(&intervals).unwrap(),
        entry: caller_code,
        stack_region,
        stack_pointer: caller_stack_end,
    }
}

pub(super) fn matches(
    plan: &mapping_plan,
    admission: user_entry_plan,
    selected_stack_region: usize,
) -> bool {
    let bounds = admission.bounds();
    selected_stack_region == stack_region
        && plan.data_pages() == 25
        && plan.regions().count() == regions.len()
        && plan.regions().zip(regions).all(|(actual, expected)| {
            actual.extent().start() == expected.virtual_address
                && actual.extent().page_count() == expected.page_count
                && actual.permissions() == expected.permissions
        })
        && plan.reservations().count() == reservations.len()
        && reservations.iter().all(|expected| {
            plan.reservations().any(|actual| {
                actual.start() == expected.virtual_address
                    && actual.page_count() == expected.page_count
            })
        })
        && bounds.entry() == caller_code
        && bounds.initial_stack_pointer() == caller_stack_end
        && bounds
            .executable_intervals()
            .is_some_and(|actual| actual.intervals() == intervals)
}
