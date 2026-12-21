use super::*;
use crate::arch::x86_64::owned_mapping::pdpt_graft::anonymous::{
    anonymous_graft, copy_origin, owners,
};
use crate::arch::x86_64::runtime_mapping::{
    publication_result, runtime_budget, runtime_error, runtime_mapping, runtime_phase, runtime_plan,
};

const anonymous_base: u64 = 5 << 30;
const anonymous_slot: usize = 5;

unsafe fn publish_primary(
    caller: &staged_mapping,
    primary: &staged_mapping,
    allocator: &frame_allocator<'_>,
    memory: &mut model_memory,
) -> pdpt_graft {
    // SAFETY: Tests retain both inactive private owners through final detach.
    unsafe {
        let mut graft = pdpt_graft::prepare(
            caller,
            primary,
            window_base + 3 * page_size,
            allocator,
            memory,
        )
        .unwrap();
        graft.publish(caller, primary, allocator, memory).unwrap();
        graft
            .admit_hardware_use(caller, primary, allocator, memory)
            .unwrap();
        graft
    }
}

unsafe fn prepare_anonymous(
    caller: &staged_mapping,
    allocator: &mut frame_allocator<'_>,
    memory: &mut model_memory,
) -> runtime_mapping<()> {
    let plan = runtime_plan::place_anonymous(
        caller.plan(),
        &[],
        anonymous_base..anonymous_base + (1 << 30),
        2 * page_size,
        runtime_budget {
            virtual_pages: 2,
            data_pages: 2,
            table_frames: 4,
        },
    )
    .unwrap();
    assert_eq!(plan.geometry().start(), anonymous_base);
    let mut detached = runtime_mapping::new(plan, ());
    // SAFETY: Exact model leases are isolated and the population check rereads
    // every word of both DATA pages without changing any memory.
    unsafe {
        detached.prepare(allocator, memory, |mapping, _, memory| {
            let data = mapping.data_range(0).unwrap();
            data.length == 2 * page_size
                && memory.words[(data.base / 8) as usize..(data.end().unwrap() / 8) as usize]
                    .iter()
                    .all(|word| *word == 0)
        })
    }
    .unwrap();
    detached
}

unsafe fn finish_primary(
    graft: &mut pdpt_graft,
    caller: &mut staged_mapping,
    primary: &mut staged_mapping,
    allocator: &mut frame_allocator<'_>,
    memory: &mut model_memory,
) {
    // SAFETY: The anonymous owner is detached and released. No modeled caller
    // or cached translation remains when the last edge is withdrawn.
    unsafe {
        graft.detach(caller, primary, memory).unwrap();
        graft.confirm_invalidation(caller, primary, memory).unwrap();
        release_pair(caller, primary, allocator, memory);
    }
}

fn composed<'a>(
    caller: &'a staged_mapping,
    primary: &'a pdpt_graft,
    primary_mapping: &'a staged_mapping,
    anonymous: &'a staged_mapping,
) -> owners<'a> {
    owners {
        caller,
        primary,
        primary_mapping,
        anonymous,
    }
}

fn check_single_page_windows(graft: &anonymous_graft) {
    // Exhaust both pages, including their last valid aligned start and all
    // addresses where the first word fits but the complete head does not.
    for offset in 0..=2 * page_size {
        let expected = (offset < 2 * page_size
            && offset.is_multiple_of(8)
            && offset % page_size <= page_size - 24)
            .then_some(offset);
        assert_eq!(
            graft.single_page_offset(anonymous_base + offset, 24, 8),
            expected
        );
    }
    assert_eq!(
        graft.single_page_offset(anonymous_base + page_size - 4, 4, 4),
        Some(page_size - 4)
    );
    for (address, length, alignment) in [
        (anonymous_base - 8, 24, 8),
        (anonymous_base, 0, 8),
        (anonymous_base, 24, 0),
        (anonymous_base, 24, 3),
        (anonymous_base, u64::MAX, 8),
        (u64::MAX - 7, 24, 8),
    ] {
        assert_eq!(graft.single_page_offset(address, length, alignment), None);
    }
}

#[test]
fn anonymous_sibling_composes_and_releases_without_disturbing_primary() {
    let mut ledger = vec![0; frames];
    let mut allocator = allocator(&mut ledger);
    let initial = allocator.accounting();
    let mut memory = model_memory::new();
    let mut caller = owner(original_base, 1, read_only, 0);
    let mut primary = owner(window_base, 2, read_only, 1);
    // SAFETY: All model state is exclusively retained and root modes are
    // changed only for the current-caller checked-copy witness.
    unsafe {
        build_pair(&mut caller, &mut primary, &mut allocator, &mut memory);
        let mut first = publish_primary(&caller, &primary, &allocator, &mut memory);
        let checkpoint = allocator.accounting();
        let file_data = primary.data_range(0).unwrap();
        memory.set(file_data.base, 0, 0x1234);
        let mut anon = prepare_anonymous(&caller, &mut allocator, &mut memory);
        let live = allocator.accounting();
        assert_eq!(live.data_owned, checkpoint.data_owned + 2);
        assert_eq!(live.table_owned, checkpoint.table_owned + 4);
        assert_eq!(live.active_leases, checkpoint.active_leases + 2);
        assert_eq!(live.bound_leases, checkpoint.bound_leases + 2);
        let before = memory.words.clone();
        let mut second = anonymous_graft::prepare(
            composed(&caller, &first, &primary, anon.mapping()),
            &allocator,
            &mut memory,
        )
        .unwrap();
        assert_eq!(memory.words, before);
        anon.publish(|mapping, _, _| {
            second
                .publish(
                    composed(&caller, &first, &primary, mapping),
                    &allocator,
                    &mut memory,
                )
                .unwrap();
            publication_result::published
        })
        .unwrap();
        let view = composed(&caller, &first, &primary, anon.mapping());
        assert_eq!(
            memory
                .words
                .iter()
                .zip(&before)
                .filter(|(a, b)| a != b)
                .count(),
            1
        );
        assert_eq!(
            memory.get(first.parent_table_address(), parent_slot),
            first.installed_entry()
        );
        assert_eq!(
            second.verify_selection(view, &mut memory),
            Err(graft_error::invalid_state)
        );
        assert_eq!(
            second
                .preflight_user_copy(
                    view,
                    &mut memory,
                    copy_origin::suspended_under(other_root),
                    copy_direction::from_user,
                    anonymous_base,
                    1
                )
                .err(),
            Some(user_copy_error::owner_unavailable),
        );
        second
            .admit_hardware_use(view, &allocator, &mut memory)
            .unwrap();
        assert_eq!(
            second.verify_selection(view, &mut memory),
            Ok(caller.root_address().unwrap())
        );
        assert!(
            first
                .verify_selection(&caller, &primary, &mut memory)
                .is_err()
        );

        check_single_page_windows(&second);
        let data = anon.mapping().data_range(0).unwrap();
        let paths = second.observe_two_pages(view, &mut memory).unwrap();
        for (i, path) in paths.iter().enumerate() {
            assert_eq!(
                paging::entry_address(path[3]),
                data.base + i as u64 * page_size
            );
        }
        let leaf_node =
            table_index(anon.mapping(), table_level::leaf, anonymous_base >> 21).unwrap();
        let leaf_table = anon.mapping().table_address(leaf_node).unwrap();
        let entry = data.base
            | present
            | writable
            | user_accessible
            | ownership_marker
            | paging::no_execute;
        assert_eq!(memory.get(leaf_table, 0), entry);
        assert_eq!(memory.get(leaf_table, 1), entry + page_size);
        assert_eq!(memory.get(leaf_table, 2), 0);
        memory.set(leaf_table, 0, entry | accessed | (1 << 6));
        let parent = first.parent_table_address();
        let second_edge = memory.get(parent, anonymous_slot);
        memory.set(parent, anonymous_slot, second_edge | accessed);

        memory.active = caller.root_address().unwrap();
        let spanning = second
            .preflight_user_copy(
                view,
                &mut memory,
                copy_origin::current_caller,
                copy_direction::to_user,
                anonymous_base + page_size - 4,
                8,
            )
            .unwrap();
        assert_eq!(
            spanning.ranges(),
            &[
                physical_range::new(data.base + page_size - 4, 4),
                physical_range::new(data.base + page_size, 4),
            ]
        );
        assert_eq!(
            second.verify_selection(view, &mut memory),
            Err(graft_error::active_root)
        );
        memory.active = other_root;
        let copied = second
            .preflight_user_copy(
                view,
                &mut memory,
                copy_origin::suspended_under(other_root),
                copy_direction::from_user,
                window_base,
                8,
            )
            .unwrap();
        assert_eq!(copied.ranges(), &[physical_range::new(file_data.base, 8)]);
        assert_eq!(
            second
                .preflight_user_copy(
                    view,
                    &mut memory,
                    copy_origin::suspended_under(other_root),
                    copy_direction::to_user,
                    window_base,
                    8
                )
                .err(),
            Some(user_copy_error::permission_denied)
        );
        for address in [
            window_base + 2 * page_size - 4,
            anonymous_base + 2 * page_size - 4,
        ] {
            assert_eq!(
                second
                    .preflight_user_copy(
                        view,
                        &mut memory,
                        copy_origin::suspended_under(other_root),
                        copy_direction::from_user,
                        address,
                        8
                    )
                    .err(),
                Some(user_copy_error::unmapped)
            );
        }
        let original = second
            .preflight_user_copy(
                view,
                &mut memory,
                copy_origin::suspended_under(other_root),
                copy_direction::from_user,
                original_base,
                8,
            )
            .unwrap();
        assert_eq!(
            original.ranges(),
            &[physical_range::new(caller.data_range(0).unwrap().base, 8)]
        );

        // Neither private PDPT nor unrelated absent caller/leaf slots may
        // acquire bits. The whole walk catches them even for an original copy.
        let candidate_parent = anon
            .mapping()
            .table_address(table_index(anon.mapping(), table_level::directory_pointer, 0).unwrap())
            .unwrap();
        for (table, slot, delta) in [
            (parent, anonymous_slot, 1 << 6),
            (parent, anonymous_slot + 1, present | writable),
            (candidate_parent, anonymous_slot, accessed),
            (leaf_table, 2, accessed),
            (leaf_table, 0, paging::no_execute),
            (leaf_table, 1, writable),
            (leaf_table, 1, user_accessible),
            (leaf_table, 1, paging::no_execute),
            (leaf_table, 1, page_size),
        ] {
            let old = memory.get(table, slot);
            memory.set(table, slot, old ^ delta);
            assert!(second.observe_two_pages(view, &mut memory).is_err());
            assert_eq!(
                second
                    .preflight_user_copy(
                        view,
                        &mut memory,
                        copy_origin::suspended_under(other_root),
                        copy_direction::from_user,
                        original_base,
                        1
                    )
                    .err(),
                Some(user_copy_error::translation_mismatch)
            );
            memory.set(table, slot, old);
        }
        let private_root = anon.mapping().root_address().unwrap();
        memory.active = private_root;
        assert_eq!(
            second
                .preflight_user_copy(
                    view,
                    &mut memory,
                    copy_origin::suspended_under(private_root),
                    copy_direction::from_user,
                    anonymous_base,
                    1
                )
                .err(),
            Some(user_copy_error::owner_unavailable)
        );
        memory.active = other_root;
        assert_eq!(
            second.confirm_invalidation(view, &mut memory),
            Err(graft_error::invalid_state)
        );
        second.detach(view, &mut memory).unwrap();
        assert_eq!(memory.get(parent, anonymous_slot), 0);
        assert_eq!(
            second.verify_selection(view, &mut memory),
            Err(graft_error::invalid_state)
        );
        assert_eq!(
            first.verify_selection(&caller, &primary, &mut memory),
            Ok(caller.root_address().unwrap())
        );
        second.confirm_invalidation(view, &mut memory).unwrap();
        anon.confirm_withdrawal().unwrap();
        anon.cleanup(&mut allocator, &mut memory).unwrap();
        assert_eq!(allocator.accounting(), checkpoint);
        assert_eq!(memory.get(file_data.base, 0), 0x1234);
        finish_primary(
            &mut first,
            &mut caller,
            &mut primary,
            &mut allocator,
            &mut memory,
        );
        assert_eq!(allocator.accounting(), initial);
    }
}

#[test]
fn uncertain_secondary_stores_fence_copies_replay_and_cleanup() {
    for fail_readback in [true, false] {
        let mut ledger = vec![0; frames];
        let mut allocator = allocator(&mut ledger);
        let initial = allocator.accounting();
        let mut memory = model_memory::new();
        let mut caller = owner(original_base, 1, read_only, 0);
        let mut primary = owner(window_base, 2, read_only, 1);
        // SAFETY: Exclusive model failure injection keeps both owners live.
        unsafe {
            build_pair(&mut caller, &mut primary, &mut allocator, &mut memory);
            let mut first = publish_primary(&caller, &primary, &allocator, &mut memory);
            let checkpoint = allocator.accounting();
            let mut anon = prepare_anonymous(&caller, &mut allocator, &mut memory);
            let mut second = anonymous_graft::prepare(
                composed(&caller, &first, &primary, anon.mapping()),
                &allocator,
                &mut memory,
            )
            .unwrap();
            memory.fail_read_after_store = fail_readback;
            memory.fail_write_after_store = !fail_readback;
            assert_eq!(
                anon.publish(|mapping, _, _| {
                    assert_eq!(
                        second.publish(
                            composed(&caller, &first, &primary, mapping),
                            &allocator,
                            &mut memory
                        ),
                        Err(graft_error::publication_unknown)
                    );
                    publication_result::unknown
                }),
                Err(runtime_error::publication_unknown)
            );
            assert_eq!(anon.phase(), runtime_phase::uncertain);
            assert_eq!(
                anon.cleanup(&mut allocator, &mut memory),
                Err(runtime_error::invalid_phase)
            );
            let view = composed(&caller, &first, &primary, anon.mapping());
            let parent = first.parent_table_address();
            let installed = memory.get(parent, anonymous_slot);
            assert_ne!(installed, 0);
            let writes = memory.writes;
            assert_eq!(
                second.publish(view, &allocator, &mut memory),
                Err(graft_error::invalid_state)
            );
            assert_eq!(
                second.verify_selection(view, &mut memory),
                Err(graft_error::invalid_state)
            );
            assert_eq!(
                second
                    .preflight_user_copy(
                        view,
                        &mut memory,
                        copy_origin::suspended_under(other_root),
                        copy_direction::from_user,
                        anonymous_base,
                        1
                    )
                    .err(),
                Some(user_copy_error::owner_unavailable)
            );
            assert_eq!(memory.writes, writes);

            memory.set(parent, anonymous_slot, installed ^ page_size);
            assert_eq!(
                second.detach(view, &mut memory),
                Err(graft_error::withdrawal_unknown)
            );
            assert_eq!(memory.writes, writes);
            memory.set(parent, anonymous_slot, installed);
            memory.fail_read_after_store = fail_readback;
            memory.fail_write_after_store = !fail_readback;
            assert!(second.detach(view, &mut memory).is_err());
            assert_eq!(memory.get(parent, anonymous_slot), 0);
            assert_eq!(
                second.confirm_invalidation(view, &mut memory),
                Err(graft_error::invalid_state)
            );
            assert_eq!(memory.get(parent, parent_slot), first.installed_entry());
            second.detach(view, &mut memory).unwrap();
            second.confirm_invalidation(view, &mut memory).unwrap();
            anon.confirm_withdrawal().unwrap();
            anon.cleanup(&mut allocator, &mut memory).unwrap();
            assert_eq!(allocator.accounting(), checkpoint);
            finish_primary(
                &mut first,
                &mut caller,
                &mut primary,
                &mut allocator,
                &mut memory,
            );
            assert_eq!(allocator.accounting(), initial);
        }
    }
}

#[test]
fn secondary_requires_an_empty_sibling_slot_and_exact_rw_nx_ownership() {
    let mut ledger = vec![0; frames];
    let mut allocator = allocator(&mut ledger);
    let initial = allocator.accounting();
    let mut memory = model_memory::new();
    let mut caller = owner(original_base, 1, read_only, 0);
    let mut primary = owner(window_base, 2, read_only, 1);
    let rw = page_permissions {
        writable: true,
        ..read_only
    };
    // SAFETY: These model candidates never publish an edge. The first graft
    // owns and excludes the complete primary reservation until final detach.
    unsafe {
        build_pair(&mut caller, &mut primary, &mut allocator, &mut memory);
        let mut first = publish_primary(&caller, &primary, &allocator, &mut memory);
        let checkpoint = allocator.accounting();
        for (base, permissions, tail) in [
            (anonymous_base, read_only, 0),
            (
                anonymous_base,
                page_permissions {
                    executable: true,
                    ..read_only
                },
                0,
            ),
            (anonymous_base, rw, 1),
            (anonymous_base + (1 << 30) - page_size, rw, 0),
            (window_base + 3 * page_size, rw, 0),
        ] {
            let mut wrong = owner(base, 2, permissions, tail);
            wrong.build(&mut allocator, &mut memory).unwrap();
            let writes = memory.writes;
            assert!(matches!(
                anonymous_graft::prepare(
                    composed(&caller, &first, &primary, &wrong),
                    &allocator,
                    &mut memory,
                ),
                Err(graft_error::invalid_geometry)
            ));
            assert_eq!(memory.writes, writes);
            wrong.cleanup(&mut allocator, &mut memory).unwrap();
        }
        assert_eq!(allocator.accounting(), checkpoint);
        let mut detached = prepare_anonymous(&caller, &mut allocator, &mut memory);
        let view = composed(&caller, &first, &primary, detached.mapping());
        let parent = first.parent_table_address();
        let writes = memory.writes;
        memory.set(parent, anonymous_slot, first.installed_entry());
        assert!(matches!(
            anonymous_graft::prepare(view, &allocator, &mut memory),
            Err(graft_error::mapping(mapping_error::entry_mismatch))
        ));
        assert_eq!(memory.writes, writes);
        memory.set(parent, anonymous_slot, 0);

        let mut another_ledger = vec![0; frames];
        let unrelated = super::allocator(&mut another_ledger);
        assert!(matches!(
            anonymous_graft::prepare(view, &unrelated, &mut memory),
            Err(graft_error::mapping(_))
        ));
        assert!(matches!(
            anonymous_graft::prepare(
                composed(&caller, &first, &primary, &primary),
                &allocator,
                &mut memory,
            ),
            Err(graft_error::invalid_geometry)
        ));
        assert_eq!(memory.writes, writes);
        detached.cleanup(&mut allocator, &mut memory).unwrap();
        assert_eq!(allocator.accounting(), checkpoint);
        finish_primary(
            &mut first,
            &mut caller,
            &mut primary,
            &mut allocator,
            &mut memory,
        );
        assert_eq!(allocator.accounting(), initial);
    }
}
