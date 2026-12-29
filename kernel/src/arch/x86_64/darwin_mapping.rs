#![forbid(unsafe_code)]

//! Fixed x86-64 Darwin caller layout (ADR 0259). The low reservation only
//! excludes user mappings. Supervisor residency is checked independently.

use super::darwin_application_fixture::pagezero_limit;
use super::mapping_plan::{
    mapping_budget, mapping_plan, mapping_request, plan_error, reserved_request,
};
use super::paging::{page_permissions, page_size};

pub(super) const darwin_stack_top: u64 = 0x7ffe_fff0_0000;
pub(super) const darwin_stack_bytes: u64 = 2 * page_size;
const stack_base: u64 = darwin_stack_top - darwin_stack_bytes;

pub(super) const region_count: u16 = if cfg!(feature = "darwin_startup_test") {
    7
} else if cfg!(feature = "darwin_dynamic_test") {
    4
} else {
    2
};

#[cfg(any(test, not(feature = "darwin_discovery_test")))]
pub(super) fn plan() -> Result<mapping_plan, plan_error> {
    image_plan(
        #[cfg(feature = "darwin_startup_test")]
        [
            pagezero_limit,
            super::darwin_dynamic_fixture::library_base,
            super::darwin_dynamic_fixture::reply_base,
        ],
    )
}

pub(super) fn image_plan(
    #[cfg(feature = "darwin_startup_test")] bases: [u64; 3],
) -> Result<mapping_plan, plan_error> {
    let page = |virtual_address, executable| mapping_request {
        virtual_address,
        page_count: 1,
        permissions: page_permissions {
            user: true,
            writable: false,
            executable,
        },
    };
    let regions = [
        #[cfg(not(feature = "darwin_startup_test"))]
        page(pagezero_limit, true),
        #[cfg(all(feature = "darwin_dynamic_test", not(feature = "darwin_startup_test")))]
        page(super::darwin_dynamic_fixture::got, false),
        #[cfg(all(feature = "darwin_dynamic_test", not(feature = "darwin_startup_test")))]
        page(super::darwin_dynamic_fixture::library_base, true),
        #[cfg(feature = "darwin_startup_test")]
        page(bases[0], true),
        #[cfg(feature = "darwin_startup_test")]
        page(bases[0] + page_size, false),
        #[cfg(feature = "darwin_startup_test")]
        page(bases[1], true),
        #[cfg(feature = "darwin_startup_test")]
        page(bases[1] + page_size, false),
        #[cfg(feature = "darwin_startup_test")]
        page(bases[2], true),
        #[cfg(feature = "darwin_startup_test")]
        page(bases[2] + page_size, false),
        mapping_request {
            virtual_address: stack_base,
            page_count: darwin_stack_bytes / page_size,
            permissions: page_permissions {
                user: true,
                writable: true,
                executable: false,
            },
        },
    ];
    let reserved = [
        (0, pagezero_limit / page_size),
        (stack_base - page_size, 1),
        (darwin_stack_top, 1),
    ]
    .map(|(virtual_address, page_count)| reserved_request {
        virtual_address,
        page_count,
    });
    mapping_plan::new(
        &regions,
        &reserved,
        mapping_budget {
            data_pages: u64::from(region_count) + 1,
            // One root and two branches. All linked pages share a PT.
            table_frames: 7,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(feature = "darwin_dynamic_test"))]
    use crate::arch::x86_64::darwin_application_fixture::{entry_rip, fixture_size};
    use crate::arch::x86_64::darwin_application_fixture::{message, message_address};
    use crate::arch::x86_64::user_copy::{copy_direction, copy_plan, user_copy_error};
    #[cfg(not(feature = "darwin_dynamic_test"))]
    use crate::arch::x86_64::user_entry_plan::{user_entry_error, user_entry_plan};

    #[test]
    fn caller_pages_respect_permissions_reservations_and_guards() {
        let plan = plan().unwrap();
        assert_eq!(plan.data_pages(), u64::from(region_count) + 1);
        assert_eq!(plan.tables().len(), 7);
        let mut regions = plan.regions();
        let text = regions.next().unwrap();
        assert_eq!(text.extent().start(), 0x1_0000_0000);
        assert_eq!(text.extent().page_count(), 1);
        assert!(text.permissions().user && text.permissions().executable);
        assert!(!text.permissions().writable);
        #[cfg(feature = "darwin_dynamic_test")]
        {
            let got = regions.next().unwrap();
            assert_eq!(got.extent().start(), 0x1_0000_1000);
            assert!(
                got.permissions().user
                    && !got.permissions().executable
                    && !got.permissions().writable
            );
            let library = regions.next().unwrap();
            assert_eq!(library.extent().start(), 0x1_0000_3000);
            assert!(
                library.permissions().user
                    && library.permissions().executable
                    && !library.permissions().writable
            );
            assert_eq!(
                copy_plan::new(&plan, copy_direction::to_user, got.extent().start(), 8),
                Err(user_copy_error::permission_denied)
            );
        }
        #[cfg(feature = "darwin_startup_test")]
        for (offset, executable) in [(0x4000, false), (0x6000, true), (0x7000, false)] {
            let region = regions.next().unwrap();
            assert_eq!(region.extent().start(), pagezero_limit + offset);
            assert_eq!(region.extent().page_count(), 1);
            assert_eq!(
                region.permissions(),
                page_permissions {
                    user: true,
                    writable: false,
                    executable
                }
            );
            assert_eq!(
                copy_plan::new(&plan, copy_direction::to_user, region.extent().start(), 8),
                Err(user_copy_error::permission_denied)
            );
        }
        let stack = regions.next().unwrap();
        assert_eq!(stack.extent().start(), 0x7ffe_ffef_e000);
        assert_eq!(stack.extent().end(), 0x7ffe_fff0_0000);
        assert!(stack.permissions().user && stack.permissions().writable);
        assert!(!stack.permissions().executable);
        assert_eq!(regions.next(), None);
        assert!(
            plan.reservations()
                .map(|range| (range.start(), range.end()))
                .eq([
                    (0, 0x1_0000_0000),
                    (stack_base - page_size, stack_base),
                    (darwin_stack_top, darwin_stack_top + page_size),
                ])
        );

        let read = copy_plan::new(
            &plan,
            copy_direction::from_user,
            message_address,
            message.len(),
        )
        .unwrap();
        assert_eq!(
            read.spans()[0].region_offset,
            message_address - pagezero_limit
        );
        assert_eq!(
            copy_plan::new(
                &plan,
                copy_direction::to_user,
                message_address,
                message.len()
            ),
            Err(user_copy_error::permission_denied)
        );
        for address in [
            0,
            0x400000,
            pagezero_limit - 1,
            pagezero_limit + (1 + u64::from(cfg!(feature = "darwin_dynamic_test"))) * page_size - 1,
            stack_base - 1,
            darwin_stack_top - 1,
        ] {
            assert_eq!(
                copy_plan::new(&plan, copy_direction::from_user, address, 2),
                Err(user_copy_error::unmapped)
            );
        }
    }

    #[test]
    #[cfg(not(feature = "darwin_dynamic_test"))]
    fn entry_and_returns_must_stay_within_the_file_backed_prefix() {
        let plan = plan().unwrap();
        let bytes = fixture_size as u64;
        let admission =
            user_entry_plan::new(&plan, 0, bytes, entry_rip, 1, darwin_stack_top).unwrap();
        assert!(admission.accepts_return(entry_rip, darwin_stack_top));
        assert!(!admission.accepts_return(pagezero_limit + bytes, darwin_stack_top));
        assert_eq!(
            user_entry_plan::new(&plan, 0, bytes, pagezero_limit + bytes, 1, darwin_stack_top),
            Err(user_entry_error::entry_outside_payload)
        );
    }
}
