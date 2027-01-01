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
    // SAFETY: The caller owns all model RAM for the complete allocation.
    unsafe { prepare_extent(caller, allocator, memory, anonymous_base, 2) }
}

unsafe fn prepare_extent(
    caller: &staged_mapping,
    allocator: &mut frame_allocator<'_>,
    memory: &mut model_memory,
    base: u64,
    pages: u64,
) -> runtime_mapping<()> {
    let plan = runtime_plan::place_anonymous(
        caller.plan(),
        &[],
        base..base + (1 << 30),
        pages * page_size,
        runtime_budget {
            virtual_pages: pages,
            data_pages: pages,
            table_frames: 4,
        },
    )
    .unwrap();
    assert_eq!(plan.geometry().start(), base);
    let mut detached = runtime_mapping::new(plan, ());
    // SAFETY: Exact model leases are isolated and the population check rereads
    // every word of the DATA lease without changing any memory.
    unsafe {
        detached.prepare(allocator, memory, |mapping, _, memory| {
            let data = mapping.data_range(0).unwrap();
            data.length == pages * page_size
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
        oldest: None,
        older: None,
    }
}

fn with_newer<'a>(
    previous: owners<'a>,
    older: &'a anonymous_graft,
    newest: &'a staged_mapping,
) -> owners<'a> {
    owners {
        oldest: previous.older,
        older: Some((older, previous.anonymous)),
        anonymous: newest,
        ..previous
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

#[test]
fn latest_graft_retains_thread_pages_until_the_heap_is_withdrawn() {
    let mut ledger = vec![0; 384];
    let mut memory = model_memory::with_frame_count(ledger.len());
    let independent = memory.active;
    let mut allocator = allocator(&mut ledger);
    let initial = allocator.accounting();
    let mut caller = owner(original_base, 1, read_only, 0);
    let mut primary = owner(window_base, 2, read_only, 1);
    let heap_base = 6 << 30;
    let heap_pages = 256;
    // SAFETY: The model retains every owner and simulates a stopped caller
    // throughout publication, fault injection and reverse-order withdrawal.
    unsafe {
        build_pair(&mut caller, &mut primary, &mut allocator, &mut memory);
        let mut first = publish_primary(&caller, &primary, &allocator, &mut memory);
        let mut thread = prepare_anonymous(&caller, &mut allocator, &mut memory);
        let mut older = anonymous_graft::prepare(
            composed(&caller, &first, &primary, thread.mapping()),
            &allocator,
            &mut memory,
        )
        .unwrap();
        thread
            .publish(|mapping, _, _| {
                older
                    .publish(
                        composed(&caller, &first, &primary, mapping),
                        &allocator,
                        &mut memory,
                    )
                    .unwrap();
                publication_result::published
            })
            .unwrap();
        let prior = composed(&caller, &first, &primary, thread.mapping());
        let before_heap = allocator.accounting();
        let mut heap = prepare_extent(&caller, &mut allocator, &mut memory, heap_base, heap_pages);
        assert_eq!(
            allocator.accounting().data_owned,
            before_heap.data_owned + heap_pages as usize
        );
        assert_eq!(
            allocator.accounting().table_owned,
            before_heap.table_owned + 4
        );
        assert!(matches!(
            anonymous_graft::prepare(
                with_newer(prior, &older, heap.mapping()),
                &allocator,
                &mut memory
            ),
            Err(graft_error::invalid_state)
        ));
        older
            .admit_hardware_use(prior, &allocator, &mut memory)
            .unwrap();
        let thread_paths = older.observe_thread_pages(prior, &mut memory).unwrap();
        let parent = first.parent_table_address();
        let thread_edge = memory.get(parent, anonymous_slot);
        assert_eq!(memory.get(parent, 6), 0);

        // An allocation in another part of the older directory still collides.
        let mut collision = prepare_extent(
            &caller,
            &mut allocator,
            &mut memory,
            anonymous_base + 4 * page_size,
            1,
        );
        for wrong in [thread.mapping(), collision.mapping()] {
            assert!(matches!(
                anonymous_graft::prepare(with_newer(prior, &older, wrong), &allocator, &mut memory),
                Err(graft_error::invalid_geometry)
            ));
        }
        collision.cleanup(&mut allocator, &mut memory).unwrap();

        let mut latest = anonymous_graft::prepare(
            with_newer(prior, &older, heap.mapping()),
            &allocator,
            &mut memory,
        )
        .unwrap();
        heap.publish(|mapping, _, _| {
            latest
                .publish(with_newer(prior, &older, mapping), &allocator, &mut memory)
                .unwrap();
            publication_result::published
        })
        .unwrap();
        let view = with_newer(prior, &older, heap.mapping());
        assert!(latest.observe_thread_pages(view, &mut memory).is_err());
        latest
            .admit_hardware_use(view, &allocator, &mut memory)
            .unwrap();
        assert_eq!(
            latest.observe_thread_pages(view, &mut memory),
            Ok(thread_paths)
        );
        assert_eq!(
            latest.observe_two_pages(view, &mut memory),
            Err(graft_error::invalid_geometry)
        );
        assert!(older.verify_selection(prior, &mut memory).is_err());
        assert!(
            latest
                .verify_selection(
                    owners {
                        older: None,
                        ..view
                    },
                    &mut memory
                )
                .is_err()
        );
        assert!(
            older
                .verify_selection(with_newer(view, &latest, thread.mapping()), &mut memory)
                .is_err()
        );
        memory.active = thread.mapping().root_address().unwrap();
        assert_eq!(
            latest.verify_selection(view, &mut memory),
            Err(graft_error::active_root)
        );
        memory.active = independent;

        let heap_data = heap.mapping().data_range(0).unwrap();
        let heap_paths = latest.observe_endpoints(view, &mut memory).unwrap();
        assert_eq!(paging::entry_address(heap_paths[0][3]), heap_data.base);
        assert_eq!(
            paging::entry_address(heap_paths[1][3]),
            heap_data.end().unwrap() - page_size
        );
        let thread_data = thread.mapping().data_range(0).unwrap();
        for (base, data, seam) in [
            (anonymous_base, thread_data, page_size),
            (heap_base, heap_data, 255 * page_size),
        ] {
            memory.active = caller.root_address().unwrap();
            let copied = latest
                .preflight_user_copy(
                    view,
                    &mut memory,
                    copy_origin::current_caller,
                    copy_direction::to_user,
                    base + seam - 4,
                    8,
                )
                .unwrap();
            assert_eq!(
                copied.ranges(),
                &[
                    physical_range::new(data.base + seam - 4, 4),
                    physical_range::new(data.base + seam, 4),
                ]
            );
            memory.active = independent;
            assert_eq!(
                latest
                    .preflight_user_copy(
                        view,
                        &mut memory,
                        copy_origin::suspended_under(independent),
                        copy_direction::from_user,
                        base + data.length - 4,
                        8,
                    )
                    .err(),
                Some(user_copy_error::unmapped)
            );
        }

        // Even a copy of the caller's original mapping checks both siblings,
        // including a middle heap leaf and the first absent leaf after it.
        for (table, slot) in [
            (paging::entry_address(thread_paths[0][2]), 1),
            (paging::entry_address(heap_paths[0][2]), 127),
            (paging::entry_address(heap_paths[0][2]), 256),
            (parent, anonymous_slot),
            (parent, 6),
        ] {
            let original = memory.get(table, slot);
            memory.set(table, slot, original ^ writable);
            assert!(latest.observe_thread_pages(view, &mut memory).is_err());
            assert!(latest.observe_endpoints(view, &mut memory).is_err());
            assert_eq!(
                latest
                    .preflight_user_copy(
                        view,
                        &mut memory,
                        copy_origin::suspended_under(independent),
                        copy_direction::from_user,
                        original_base,
                        8,
                    )
                    .err(),
                Some(user_copy_error::translation_mismatch)
            );
            memory.set(table, slot, original);
        }

        memory.set(heap_data.base, 0, 0x55);
        memory.set(thread_data.base, 0, 0xaa);
        memory.fail_write_after_store = true;
        assert_eq!(
            latest.detach(view, &mut memory),
            Err(graft_error::withdrawal_unknown)
        );
        assert_eq!(memory.get(parent, 6), 0);
        assert_eq!(memory.get(parent, anonymous_slot), thread_edge);
        assert!(latest.confirm_invalidation(view, &mut memory).is_err());
        latest.detach(view, &mut memory).unwrap();
        latest.confirm_invalidation(view, &mut memory).unwrap();
        heap.confirm_withdrawal().unwrap();
        heap.cleanup(&mut allocator, &mut memory).unwrap();
        assert_eq!(allocator.accounting(), before_heap);
        assert_eq!(memory.get(heap_data.base, 0), 0);
        assert_eq!(memory.get(thread_data.base, 0), 0xaa);
        assert_eq!(
            older.observe_thread_pages(prior, &mut memory),
            Ok(thread_paths)
        );
        older.detach(prior, &mut memory).unwrap();
        older.confirm_invalidation(prior, &mut memory).unwrap();
        thread.confirm_withdrawal().unwrap();
        thread.cleanup(&mut allocator, &mut memory).unwrap();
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
fn android_second_mapping_keeps_three_thread_pages_until_reverse_withdrawal() {
    android_mapping_lifecycle(stack_case::absent);
}

#[test]
fn android_third_mapping_preserves_thread_and_state_through_twelve_stack_pages() {
    android_mapping_lifecycle(stack_case::writable);
}

#[test]
fn android_stack_guard_denies_only_the_first_four_pages_and_keeps_the_backing() {
    android_mapping_lifecycle(stack_case::guarded);
}

#[test]
fn android_fourth_mapping_preserves_the_guard_and_all_three_live_owners() {
    android_mapping_lifecycle(stack_case::allocator_page);
}

#[test]
fn android_stack_guard_fences_uncertain_stores_and_failed_invalidations_until_withdrawal() {
    for case in [
        stack_case::store_failed,
        stack_case::flush_failed,
        stack_case::readback_failed,
    ] {
        android_mapping_lifecycle(case);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum stack_case {
    absent,
    writable,
    guarded,
    allocator_page,
    store_failed,
    flush_failed,
    readback_failed,
}

fn android_mapping_lifecycle(case: stack_case) {
    let mut ledger = vec![0; frames];
    let mut allocator = allocator(&mut ledger);
    let initial = allocator.accounting();
    let mut memory = model_memory::new();
    let mut caller = owner(original_base, 1, read_only, 0);
    let rw = page_permissions {
        writable: true,
        ..read_only
    };
    let mut thread = owner(window_base, 3, rw, 0);
    // SAFETY: Private model RAM and all owners stay live under exclusive
    // control. Only the caller root is selected, then fenced before detach.
    unsafe {
        build_pair(&mut caller, &mut thread, &mut allocator, &mut memory);
        let original = caller
            .verified_inactive_fingerprint(&allocator, &mut memory)
            .unwrap();
        let root = caller.root_address().unwrap();
        let mut first =
            pdpt_graft::prepare_anonymous(&caller, &thread, &allocator, &mut memory).unwrap();
        first
            .publish(&caller, &thread, &allocator, &mut memory)
            .unwrap();
        first
            .admit_hardware_use(&caller, &thread, &allocator, &mut memory)
            .unwrap();
        let checkpoint = allocator.accounting();
        let tls = thread.data_range(0).unwrap();
        memory.set(tls.base, 0, 0x1234);

        // The planner must preserve the raw request while backing the entire page.
        let plan = runtime_plan::place_anonymous(
            caller.plan(),
            &[],
            anonymous_base..anonymous_base + (1 << 30),
            1104,
            runtime_budget {
                virtual_pages: 1,
                data_pages: 1,
                table_frames: 4,
            },
        )
        .unwrap();
        let geometry = plan.geometry();
        assert_eq!(geometry.start(), anonymous_base);
        assert_eq!(geometry.byte_length(), 1104);
        assert_eq!(geometry.populated_byte_length(), page_size);
        assert_eq!(geometry.permissions(), rw);
        let mut sibling = runtime_mapping::new(plan, ());
        sibling
            .prepare(&mut allocator, &mut memory, |mapping, _, memory| {
                let data = mapping.data_range(0).unwrap();
                data.length == page_size
                    && (0..entries_per_table).all(|i| memory.get(data.base, i) == 0)
            })
            .unwrap();
        let live = allocator.accounting();
        assert_eq!(live.data_owned, checkpoint.data_owned + 1);
        assert_eq!(live.table_owned, checkpoint.table_owned + 4);
        assert_eq!(live.active_leases, checkpoint.active_leases + 2);
        assert_eq!(live.bound_leases, checkpoint.bound_leases + 2);
        let mut second = anonymous_graft::prepare(
            composed(&caller, &first, &thread, sibling.mapping()),
            &allocator,
            &mut memory,
        )
        .unwrap();
        sibling
            .publish(|mapping, _, _| {
                second
                    .publish(
                        composed(&caller, &first, &thread, mapping),
                        &allocator,
                        &mut memory,
                    )
                    .unwrap();
                publication_result::published
            })
            .unwrap();
        let view = composed(&caller, &first, &thread, sibling.mapping());
        second
            .admit_hardware_use(view, &allocator, &mut memory)
            .unwrap();
        assert_eq!(second.verify_selection(view, &mut memory), Ok(root));
        assert_eq!(
            first.verify_selection(&caller, &thread, &mut memory),
            Err(graft_error::mapping(mapping_error::entry_mismatch))
        );

        let data = sibling.mapping().data_range(0).unwrap();
        for (direction, active) in [
            (copy_direction::to_user, root),
            (copy_direction::from_user, other_root),
        ] {
            memory.active = active;
            let mut copy = |address, length| {
                let origin = if active == root {
                    copy_origin::current_caller
                } else {
                    copy_origin::suspended_under(other_root)
                };
                second.preflight_user_copy(view, &mut memory, origin, direction, address, length)
            };
            for (base, physical, length) in [
                (window_base, tls.base, page_size),
                (window_base + page_size, tls.base + page_size, page_size),
                (
                    window_base + 2 * page_size,
                    tls.base + 2 * page_size,
                    page_size,
                ),
                (anonymous_base, data.base, 1104),
                (anonymous_base + 1104, data.base + 1104, page_size - 1104),
            ] {
                let spans = copy(base, length as usize).unwrap();
                assert_eq!(spans.ranges(), &[physical_range::new(physical, length)]);
            }
            for boundary in [
                window_base,
                anonymous_end,
                anonymous_base,
                anonymous_base + page_size,
            ] {
                assert_eq!(copy(boundary - 1, 2).err(), Some(user_copy_error::unmapped));
            }
        }

        memory.active = other_root;
        memory.set(data.base, 0, 0x5678);
        if case != stack_case::absent {
            exercise_android_stacks(view, &second, &mut allocator, &mut memory, case);
        }
        second.detach(view, &mut memory).unwrap();
        second.confirm_invalidation(view, &mut memory).unwrap();
        sibling.confirm_withdrawal().unwrap();
        sibling.cleanup(&mut allocator, &mut memory).unwrap();
        assert_eq!(allocator.accounting(), checkpoint);
        assert_eq!(memory.get(data.base, 0), 0);
        assert_eq!(memory.get(tls.base, 0), 0x1234);
        assert_eq!(
            first.verify_selection(&caller, &thread, &mut memory),
            Ok(root)
        );
        first.detach(&caller, &thread, &mut memory).unwrap();
        first
            .confirm_invalidation(&caller, &thread, &mut memory)
            .unwrap();
        assert_eq!(
            caller.verified_inactive_fingerprint(&allocator, &mut memory),
            Ok(original)
        );
        release_pair(&mut caller, &mut thread, &mut allocator, &mut memory);
        assert_eq!(allocator.accounting(), initial);
    }
}

/// Exercise the twelve-page sibling beside the original thread and state.
/// Its publication must not transfer ownership of either earlier extent.
unsafe fn exercise_android_stacks(
    prior: owners<'_>,
    state: &anonymous_graft,
    allocator: &mut frame_allocator<'_>,
    memory: &mut model_memory,
    case: stack_case,
) {
    let before = allocator.accounting();
    let root = prior.caller.root_address().unwrap();
    let tls = prior.primary_mapping.data_range(0).unwrap();
    let random = prior.anonymous.data_range(0).unwrap();
    let base = 6 << 30;
    // SAFETY: This model retains exclusive access to every owner, the
    // allocator and the inactive caller across publication and withdrawal.
    unsafe {
        let mut stacks = prepare_extent(prior.caller, allocator, memory, base, 12);
        let data = stacks.mapping().data_range(0).unwrap();
        let active = allocator.accounting();
        assert_eq!(active.data_owned, before.data_owned + 12);
        assert_eq!(active.table_owned, before.table_owned + 4);
        assert_eq!(active.active_leases, before.active_leases + 2);
        assert_eq!(active.bound_leases, before.bound_leases + 2);
        let mut third = anonymous_graft::prepare(
            with_newer(prior, state, stacks.mapping()),
            allocator,
            memory,
        )
        .unwrap();
        stacks
            .publish(|mapping, _, _| {
                third
                    .publish(with_newer(prior, state, mapping), allocator, memory)
                    .unwrap();
                publication_result::published
            })
            .unwrap();
        let view = with_newer(prior, state, stacks.mapping());
        assert_eq!(third.admit_hardware_use(view, allocator, memory), Ok(root));
        assert!(state.verify_selection(prior, memory).is_err());
        assert!(
            third
                .verify_selection(
                    owners {
                        older: None,
                        ..view
                    },
                    memory
                )
                .is_err()
        );
        assert_eq!(third.verify_selection(view, memory), Ok(root));

        for (direction, active_root) in [
            (copy_direction::to_user, root),
            (copy_direction::from_user, other_root),
        ] {
            memory.active = active_root;
            let mut copy = |address, length| {
                let origin = if active_root == root {
                    copy_origin::current_caller
                } else {
                    copy_origin::suspended_under(other_root)
                };
                third.preflight_user_copy(view, memory, origin, direction, address, length)
            };
            for (start, range) in [(window_base, tls), (anonymous_base, random), (base, data)] {
                for page in 0..range.length / page_size {
                    let offset = page * page_size;
                    let spans = copy(start + offset, page_size as usize).unwrap();
                    assert_eq!(
                        spans.ranges(),
                        &[physical_range::new(range.base + offset, page_size)]
                    );
                }
                assert_eq!(
                    copy(start + range.length - 1, 2).err(),
                    Some(user_copy_error::unmapped)
                );
            }
            for offset in [4 * page_size, 11 * page_size] {
                let spans = copy(base + offset - 1, 2).unwrap();
                assert_eq!(
                    spans.ranges(),
                    &[
                        physical_range::new(data.base + offset - 1, 1),
                        physical_range::new(data.base + offset, 1)
                    ]
                );
            }
        }

        memory.active = other_root;
        let paths = third.observe_endpoints(view, memory).unwrap();
        let table = paging::entry_address(paths[0][2]);
        // Reject a changed interior PTE or a new page beyond the extent,
        // even when accessing a different live owner.
        for slot in [4, 11, 12] {
            let word = memory.get(table, slot);
            memory.set(table, slot, word ^ writable);
            assert_eq!(
                third
                    .preflight_user_copy(
                        view,
                        memory,
                        copy_origin::suspended_under(other_root),
                        copy_direction::from_user,
                        anonymous_base,
                        8
                    )
                    .err(),
                Some(user_copy_error::translation_mismatch)
            );
            memory.set(table, slot, word);
        }
        memory.set(data.base, 0, 0xaaaa);
        memory.set(data.base + 11 * page_size, 0, 0xbbbb);
        if case == stack_case::allocator_page {
            // The fourth allocation must wait for confirmed guard installation.
            let mut early = prepare_extent(prior.caller, allocator, memory, 7 << 30, 1);
            assert!(matches!(
                anonymous_graft::prepare(
                    with_newer(view, &third, early.mapping()),
                    allocator,
                    memory
                ),
                Err(graft_error::invalid_geometry)
            ));
            early.cleanup(allocator, memory).unwrap();
            assert_eq!(allocator.accounting(), active);
        }
        if case != stack_case::writable {
            exercise_guard(&mut third, view, allocator, memory, table, case);
            if case == stack_case::allocator_page {
                exercise_android_page(view, &third, allocator, memory, table);
            }
            assert_eq!(allocator.accounting(), active);
            assert_eq!(memory.get(data.base, 0), 0xaaaa);
            assert_eq!(memory.get(data.base + 11 * page_size, 0), 0xbbbb);
        }
        third.detach(view, memory).unwrap();
        third.confirm_invalidation(view, memory).unwrap();
        stacks.confirm_withdrawal().unwrap();
        stacks.cleanup(allocator, memory).unwrap();
        assert_eq!(allocator.accounting(), before);
        assert_eq!(memory.get(data.base, 0), 0);
        assert_eq!(memory.get(data.base + 11 * page_size, 0), 0);
        assert_eq!(memory.get(random.base, 0), 0x5678);
        assert_eq!(memory.get(tls.base, 0), 0x1234);
        assert_eq!(state.verify_selection(prior, memory), Ok(root));
    }
}

unsafe fn exercise_guard(
    graft: &mut anonymous_graft,
    view: owners<'_>,
    allocator: &frame_allocator<'_>,
    memory: &mut model_memory,
    table: u64,
    case: stack_case,
) {
    let base = 6 << 30;
    let length = 4 * page_size;
    let request = [base, length];
    let root = view.caller.root_address().unwrap();
    let data = view.anonymous.data_range(0).unwrap();
    // Model a touched, dirty page at both ends of the new guard.
    for slot in [0, 3, 4, 11] {
        memory.set(table, slot, memory.get(table, slot) | accessed | (1 << 6));
    }
    let original: [u64; 12] = core::array::from_fn(|index| memory.get(table, index));
    let writes = memory.writes;
    // SAFETY: The model retains exclusive ownership of all backing. No real
    // TLB exists. The active-root control must fail before the first store.
    unsafe {
        for wrong in [
            [base, 0],
            [base, length - 1],
            [base + page_size, length],
            [base, data.length],
            [base, u64::MAX],
        ] {
            assert_eq!(
                graft.guard_prefix(view, allocator, memory, wrong, |_| unreachable!()),
                Err(graft_error::invalid_geometry)
            );
        }
        memory.active = root;
        assert_eq!(
            graft.guard_prefix(view, allocator, memory, request, |_| unreachable!()),
            Err(graft_error::active_root)
        );
        memory.active = other_root;
        memory.set(table, 9, 0);
        assert!(
            graft
                .guard_prefix(view, allocator, memory, request, |_| unreachable!())
                .is_err()
        );
        memory.set(table, 9, original[9]);
        assert_eq!(graft.guard_length(), 0);
        assert_eq!(memory.writes, writes);
        assert_eq!(graft.verify_selection(view, memory), Ok(root));

        memory.fail_write_after_store = case == stack_case::store_failed;
        let mut invalidated = false;
        let result = graft.guard_prefix(view, allocator, memory, request, |memory| {
            invalidated = true;
            assert!((0..4).all(|slot| memory.get(table, slot) == 0));
            memory.fail_next_read = case == stack_case::readback_failed;
            case != stack_case::flush_failed
        });
        assert_eq!(invalidated, case != stack_case::store_failed);
        let removed = if case == stack_case::store_failed {
            1
        } else {
            4
        };
        assert_eq!(graft.guard_length(), removed as u64 * page_size);
        assert_eq!(memory.writes, writes + removed);
        for (slot, word) in original.into_iter().enumerate() {
            assert_eq!(
                memory.get(table, slot),
                if slot < removed { 0 } else { word }
            );
        }
        assert_eq!(
            graft.guard_prefix(view, allocator, memory, request, |_| unreachable!()),
            Err(graft_error::invalid_state)
        );
        if !matches!(case, stack_case::guarded | stack_case::allocator_page) {
            assert!(result.is_err());
            assert_eq!(graft.phase(), graft_phase::uncertain);
            assert!(graft.verify_selection(view, memory).is_err());
            assert_eq!(
                graft
                    .preflight_user_copy(
                        view,
                        memory,
                        copy_origin::suspended_under(other_root),
                        copy_direction::from_user,
                        base + length,
                        8
                    )
                    .err(),
                Some(user_copy_error::owner_unavailable)
            );
            return;
        }
        assert_eq!(result, Ok(()));
        assert_eq!(graft.verify_selection(view, memory), Ok(root));
        assert_eq!(graft.single_page_offset(base + length - 8, 8, 8), None);
        assert_eq!(graft.single_page_offset(base + length, 8, 8), Some(length));

        for active in [root, other_root] {
            memory.active = active;
            for direction in [copy_direction::from_user, copy_direction::to_user] {
                let mut check = |address, length| {
                    let origin = if active == root {
                        copy_origin::current_caller
                    } else {
                        copy_origin::suspended_under(other_root)
                    };
                    graft.preflight_user_copy(view, memory, origin, direction, address, length)
                };
                for page in 0..12 {
                    let offset = page * page_size;
                    let spans = check(base + offset, page_size as usize);
                    if page < 4 {
                        assert_eq!(spans.err(), Some(user_copy_error::permission_denied));
                    } else {
                        assert_eq!(
                            spans.unwrap().ranges(),
                            &[physical_range::new(data.base + offset, page_size)]
                        );
                    }
                }
                assert_eq!(
                    check(base + length - 1, 2).err(),
                    Some(user_copy_error::permission_denied)
                );
                assert!(check(anonymous_base, 8).is_ok());
                assert!(check(window_base, 8).is_ok());
            }
        }

        // A stale or newly populated guard slot invalidates the whole tree.
        // Even an unrelated copy from the older sibling must stop.
        for (slot, word) in original[..4].iter().enumerate() {
            for invalid in [accessed, *word] {
                memory.set(table, slot, invalid);
                assert!(graft.verify_selection(view, memory).is_err());
                assert_eq!(
                    graft
                        .preflight_user_copy(
                            view,
                            memory,
                            copy_origin::suspended_under(other_root),
                            copy_direction::from_user,
                            anonymous_base,
                            8
                        )
                        .err(),
                    Some(user_copy_error::translation_mismatch)
                );
                memory.set(table, slot, 0);
            }
        }
        assert_eq!(graft.verify_selection(view, memory), Ok(root));
    }
}

/// Exercise a one-page allocation while the guarded stack, state and TLS
/// must remain independently owned and reachable through the same caller.
unsafe fn exercise_android_page(
    prior: owners<'_>,
    stack: &anonymous_graft,
    allocator: &mut frame_allocator<'_>,
    memory: &mut model_memory,
    guard_table: u64,
) {
    let before = allocator.accounting();
    let root = prior.caller.root_address().unwrap();
    let base = 7 << 30;
    let (state, state_mapping) = prior.older.unwrap();
    // SAFETY: Every owner stays pinned and fenced in the private model until
    // its edge has been detached and invalidation has been confirmed.
    unsafe {
        // The oldest sibling still owns its entire directory. A fresh
        // directory is eligible only for the one-page fourth allocation.
        for (address, pages) in [(anonymous_base + page_size, 1), (base, 2)] {
            let mut rejected = prepare_extent(prior.caller, allocator, memory, address, pages);
            assert!(matches!(
                anonymous_graft::prepare(
                    with_newer(prior, stack, rejected.mapping()),
                    allocator,
                    memory
                ),
                Err(graft_error::invalid_geometry)
            ));
            rejected.cleanup(allocator, memory).unwrap();
            assert_eq!(allocator.accounting(), before);
        }
        let mut page = prepare_extent(prior.caller, allocator, memory, base, 1);
        let data = page.mapping().data_range(0).unwrap();
        let live = allocator.accounting();
        assert_eq!(live.data_owned, before.data_owned + 1);
        assert_eq!(live.table_owned, before.table_owned + 4);
        assert_eq!(live.active_leases, before.active_leases + 2);
        assert_eq!(live.bound_leases, before.bound_leases + 2);

        let mut fourth =
            anonymous_graft::prepare(with_newer(prior, stack, page.mapping()), allocator, memory)
                .unwrap();
        page.publish(|mapping, _, _| {
            fourth
                .publish(with_newer(prior, stack, mapping), allocator, memory)
                .unwrap();
            publication_result::published
        })
        .unwrap();
        let view = with_newer(prior, stack, page.mapping());
        assert_eq!(fourth.admit_hardware_use(view, allocator, memory), Ok(root));
        assert!(stack.verify_selection(prior, memory).is_err());
        for wrong in [
            owners {
                oldest: None,
                ..view
            },
            owners {
                older: None,
                ..view
            },
            owners {
                oldest: view.older,
                older: view.oldest,
                ..view
            },
            owners {
                oldest: Some((state, prior.anonymous)),
                ..view
            },
        ] {
            assert!(fourth.verify_selection(wrong, memory).is_err());
        }
        assert!(
            owners {
                oldest: view.older,
                ..view
            }
            .verify_leases(allocator)
            .is_err()
        );
        for private in [state_mapping, prior.anonymous, page.mapping()] {
            memory.active = private.root_address().unwrap();
            assert_eq!(
                fourth.verify_selection(view, memory),
                Err(graft_error::active_root)
            );
        }

        for (direction, active) in [
            (copy_direction::to_user, root),
            (copy_direction::from_user, other_root),
        ] {
            memory.active = active;
            let mut copy = |address, length| {
                let origin = if active == root {
                    copy_origin::current_caller
                } else {
                    copy_origin::suspended_under(other_root)
                };
                fourth.preflight_user_copy(view, memory, origin, direction, address, length)
            };
            for (start, mapping, guard) in [
                (window_base, prior.primary_mapping, 0),
                (anonymous_base, state_mapping, 0),
                (6 << 30, prior.anonymous, 4 * page_size),
                (base, page.mapping(), 0),
            ] {
                let range = mapping.data_range(0).unwrap();
                for index in 0..range.length / page_size {
                    let offset = index * page_size;
                    let spans = copy(start + offset, page_size as usize);
                    if offset < guard {
                        assert_eq!(spans.err(), Some(user_copy_error::permission_denied));
                    } else {
                        assert_eq!(
                            spans.unwrap().ranges(),
                            &[physical_range::new(range.base + offset, page_size)]
                        );
                    }
                }
                assert_eq!(
                    copy(start + range.length - 1, 2).err(),
                    Some(user_copy_error::unmapped)
                );
            }
        }

        // Both predecessors still participate in a copy from the newest page.
        for (table, slot) in [
            (guard_table, 0),
            (prior.primary.parent_table_address(), anonymous_slot),
        ] {
            let word = memory.get(table, slot);
            memory.set(table, slot, word ^ writable);
            assert_eq!(
                fourth
                    .preflight_user_copy(
                        view,
                        memory,
                        copy_origin::suspended_under(other_root),
                        copy_direction::from_user,
                        base,
                        8,
                    )
                    .err(),
                Some(user_copy_error::translation_mismatch)
            );
            memory.set(table, slot, word);
        }
        assert_eq!(fourth.verify_selection(view, memory), Ok(root));
        memory.set(data.base, 0, 0xcccc);
        fourth.detach(view, memory).unwrap();
        assert_eq!(
            fourth.verify_selection(view, memory),
            Err(graft_error::invalid_state)
        );
        assert_eq!(allocator.accounting(), live);
        fourth.confirm_invalidation(view, memory).unwrap();
        page.confirm_withdrawal().unwrap();
        page.cleanup(allocator, memory).unwrap();
        assert_eq!(allocator.accounting(), before);
        assert_eq!(memory.get(data.base, 0), 0);
        assert_eq!(stack.verify_selection(prior, memory), Ok(root));
        assert!((0..4).all(|slot| memory.get(guard_table, slot) == 0));
    }
}
