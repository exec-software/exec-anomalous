use super::*;
use crate::file_service::{namespace, namespace_entry, publication_result, source_error};
use crate::loader_mapping_policy::proof_base;
use crate::loader_readonly_policy::readonly_mapping_base;
use crate::source_mapping::{source_mapping_request, user_read_only};
use crate::source_mapping_execute::user_read_execute;
use crate::source_mapping_lifetime::source_mapping_handle;
use crate::source_read::{source_binding, source_grant};

#[derive(Debug, Eq, PartialEq)]
struct fixture_source {
    identity: u64,
    length: u64,
}

impl immutable_file_source for fixture_source {
    type read_context = ();

    fn byte_length(&self) -> u64 {
        self.length
    }

    fn read_at(
        &self,
        _context: &mut (),
        offset: u64,
        destination: &mut [u8],
    ) -> Result<usize, source_error> {
        if offset
            .checked_add(destination.len() as u64)
            .is_none_or(|end| end > self.length)
        {
            return Err(source_error::invalid_extent);
        }
        destination.fill(self.identity as u8);
        Ok(destination.len())
    }
}

static source: fixture_source = fixture_source {
    identity: 1,
    length: 2_129_424,
};
static other_source: fixture_source = fixture_source {
    identity: 2,
    length: 2_129_424,
};

fn owner() -> client_identity {
    client_identity::new(7, 1).unwrap()
}

fn binding() -> source_binding {
    source_binding::new(source_grant, source.length, 0x1234).unwrap()
}

fn retained_with(
    sequence: u64,
    base: u64,
    length: u64,
    binding: source_binding,
    handle: source_mapping_handle,
) -> source_mapping_retained_context {
    let rounded = (length + 4095) & !4095;
    let creation = source_mapping_request::decode(
        sequence,
        binding,
        [
            sequence,
            binding.grant(),
            base,
            length,
            binding.length().min(rounded),
            user_read_only,
        ],
    )
    .unwrap();
    source_mapping_retained_context::new(creation, binding, handle).unwrap()
}

fn retained() -> source_mapping_retained_context {
    retained_with(
        11,
        proof_base,
        2_174_352,
        binding(),
        source_mapping_handle::new(17, 19).unwrap(),
    )
}

fn execute_with(
    retained: source_mapping_retained_context,
    sequence: u64,
    base: u64,
    length: u64,
    offset: u64,
) -> source_mapping_execute_request {
    source_mapping_execute_request::decode(
        sequence,
        retained.binding(),
        retained,
        [
            sequence,
            retained.handle().generation(),
            retained.handle().incarnation(),
            retained.binding().grant(),
            retained.binding().length(),
            retained.binding().fnv64(),
            base,
            length,
            offset,
            user_read_execute,
            0,
            0,
        ],
    )
    .unwrap()
}

fn execute() -> source_mapping_execute_request {
    execute_with(retained(), 12, 0x1_0002_8000, 0x189000, 0x28000)
}

fn request() -> invocation {
    invocation::new(14, 9, [0x1_0020_0000, 0x6000, 3, 0x812, 3, 0x1ff000]).unwrap()
}

fn entries() -> [namespace_entry<'static, fixture_source>; 1] {
    let snapshot = file_snapshot::from_source(1, 1, &source).unwrap();
    [namespace_entry::new(b"/lib/libc", snapshot).unwrap()]
}

fn fixture<'a>(
    entries: &'a [namespace_entry<'a, fixture_source>; 1],
) -> (
    file_service<'a, 2, fixture_source>,
    descriptor_handle,
    file_snapshot<'a, fixture_source>,
) {
    let namespace = namespace::new(b"/lib", entries).unwrap();
    let mut service = file_service::<2, fixture_source>::new(owner(), 5, 3).unwrap();
    let handle = service
        .open(owner(), 4, &namespace, b"/lib/libc", true, |_| {
            publication_result::committed
        })
        .unwrap();
    service
        .read_into(
            owner(),
            10,
            handle,
            832,
            832,
            &mut (),
            &mut [0; 832],
            |_| publication_result::committed,
        )
        .unwrap();
    (service, handle, entries[0].file())
}

fn observations(
    service: &file_service<'_, 2, fixture_source>,
    handle: descriptor_handle,
) -> (u64, usize, bool, bool, Option<u64>, Option<bool>) {
    (
        service.last_sequence(),
        service.open_count(),
        service.is_fenced(),
        service.handle_for_fd(owner(), 3).ok() == Some(handle),
        service.offset(owner(), handle).ok(),
        service.close_on_exec(owner(), handle).ok(),
    )
}

fn readonly_request() -> invocation {
    invocation::new(13, 9, [0x1_001b_1000, 0x4f000, 1, 0x812, 3, 0x1b1000]).unwrap()
}

fn history(execute: source_mapping_execute_request) -> writable_mapping_history {
    writable_mapping_history::new(execute, readonly_request(), readonly_mapping_base, 13)
}

fn select(
    request: invocation,
    retained: source_mapping_retained_context,
    execute: source_mapping_execute_request,
    service: &file_service<'_, 2, fixture_source>,
    owner: client_identity,
    handle: descriptor_handle,
    snapshot: file_snapshot<'_, fixture_source>,
) -> Option<source_mapping_write_request> {
    writable_file_mapping(
        request,
        retained,
        history(execute),
        service,
        owner,
        handle,
        snapshot,
    )
}

#[test]
fn exact_writable_request_selects_inert_geometry_and_keeps_every_file_observation() {
    let entries = entries();
    let (service, handle, snapshot) = fixture(&entries);
    let before = observations(&service, handle);
    assert_eq!(before, (10, 1, false, true, Some(832), Some(true)));
    let proposed = select(
        request(),
        retained(),
        execute(),
        &service,
        owner(),
        handle,
        snapshot,
    )
    .unwrap();
    assert_eq!(proposed.sequence(), 14);
    assert_eq!(proposed.base(), writable_mapping_base);
    assert_eq!(proposed.byte_length(), writable_mapping_length);
    assert_eq!(proposed.source_offset(), writable_mapping_offset);
    assert_eq!(proposed.source_offset(), 0x1ff000);
    assert_eq!(proposed.destination_offset(), 0x200000);
    assert_eq!(
        proposed.destination_offset() + proposed.byte_length(),
        0x206000
    );
    assert_eq!(proposed.permissions(), user_read_write);
    assert_eq!(proposed.handle(), retained().handle());
    assert_eq!(proposed.binding(), binding());
    assert_eq!(proposed.previous_execute(), execute());
    assert_eq!((proposed.first_page(), proposed.page_count()), (512, 6));
    assert_eq!(proposed.source_offset() + proposed.byte_length(), 0x205000);
    assert_eq!(observations(&service, handle), before);
    // History and the decoded request can be copied and replayed: neither is
    // live authority or a consumable native permission/completion ticket.
    assert_eq!(
        select(
            request(),
            retained(),
            execute(),
            &service,
            owner(),
            handle,
            snapshot
        ),
        Some(proposed)
    );
    assert_eq!(observations(&service, handle), before);
}

#[test]
fn historical_or_identity_offset_requests_cannot_replace_the_pinned_source_range() {
    let entries = entries();
    let (service, handle, snapshot) = fixture(&entries);
    let before = observations(&service, handle);
    for arguments in [
        [0x1_0020_e000, 0x6000, 3, 0x812, 3, 0x20e000],
        [0x1_0020_0000, 0x6000, 3, 0x812, 3, 0x200000],
        [0x1_001f_f000, 0x6000, 3, 0x812, 3, 0x1ff000],
    ] {
        assert_eq!(
            select(
                invocation::new(14, 9, arguments).unwrap(),
                retained(),
                execute(),
                &service,
                owner(),
                handle,
                snapshot
            ),
            None
        );
        assert_eq!(observations(&service, handle), before);
    }
    // Same-offset metadata is still generically valid; the Linux policy above
    // selects the actual file offset rather than conflating it with the VA.
    let mut identity_words = select(
        request(),
        retained(),
        execute(),
        &service,
        owner(),
        handle,
        snapshot,
    )
    .unwrap()
    .words();
    identity_words[8] = 0x200000;
    assert!(
        source_mapping_write_request::decode(14, binding(), retained(), execute(), identity_words,)
            .is_ok()
    );
    assert_eq!(observations(&service, handle), before);
}

#[test]
fn every_foreign_register_word_is_exact_without_narrowing_or_generic_map_fixed() {
    let entries = entries();
    let (service, handle, snapshot) = fixture(&entries);
    let before = observations(&service, handle);
    for (index, value) in [
        (0, 0),
        (0, 0x1_001f_f000),
        (0, 0x1_0020_0001),
        (1, 0),
        (1, 0x5000),
        (1, 0x6001),
        (1, u64::MAX),
        (2, 0),
        (2, 1),
        (2, 5),
        (2, (1 << 32) | 3),
        (3, 0x802),
        (3, 0x12),
        (3, (1 << 32) | 0x812),
        (4, 0),
        (4, 4),
        (4, (1 << 32) | 3),
        (5, 0),
        (5, 0x1fe000),
        (5, 0x200000),
        (5, u64::MAX),
    ] {
        let mut arguments = request().arguments();
        arguments[index] = value;
        assert_eq!(
            select(
                invocation::new(14, 9, arguments).unwrap(),
                retained(),
                execute(),
                &service,
                owner(),
                handle,
                snapshot
            ),
            None,
            "field {index} value {value}"
        );
        assert_eq!(observations(&service, handle), before);
    }
    for (sequence, number) in [
        (11, 9),
        (12, 9),
        (13, 9),
        (15, 9),
        ((1 << 32) | 14, 9),
        (14, 0),
        (14, (1 << 32) | 9),
    ] {
        assert_eq!(
            select(
                invocation::new(sequence, number, request().arguments()).unwrap(),
                retained(),
                execute(),
                &service,
                owner(),
                handle,
                snapshot
            ),
            None
        );
        assert_eq!(observations(&service, handle), before);
    }
}

#[test]
fn creation_execute_and_complete_source_extent_must_match_retained_observations() {
    let entries = entries();
    let (service, handle, snapshot) = fixture(&entries);
    let before = observations(&service, handle);
    for changed in [
        retained_with(10, proof_base, 2_174_352, binding(), retained().handle()),
        retained_with(12, proof_base, 2_174_352, binding(), retained().handle()),
        retained_with(
            11,
            proof_base - 4096,
            2_174_352,
            binding(),
            retained().handle(),
        ),
        retained_with(11, proof_base, 0x1fe000, binding(), retained().handle()),
        retained_with(11, proof_base, 0x205000, binding(), retained().handle()),
        retained_with(
            11,
            proof_base,
            2_174_352,
            source_binding::new(source_grant, 0x205fff, 0x1234).unwrap(),
            retained().handle(),
        ),
        retained_with(
            11,
            proof_base,
            2_174_352,
            source_binding::new(source_grant, source.length, 0x5678).unwrap(),
            retained().handle(),
        ),
        retained_with(
            11,
            proof_base,
            2_174_352,
            binding(),
            source_mapping_handle::new(18, 19).unwrap(),
        ),
        retained_with(
            11,
            proof_base,
            2_174_352,
            binding(),
            source_mapping_handle::new(17, 20).unwrap(),
        ),
    ] {
        assert_eq!(
            select(
                request(),
                changed,
                execute(),
                &service,
                owner(),
                handle,
                snapshot
            ),
            None
        );
        assert_eq!(observations(&service, handle), before);
    }
    for changed in [
        execute_with(retained(), 13, 0x1_0002_8000, 0x189000, 0x28000),
        execute_with(retained(), 12, 0x1_0002_7000, 0x189000, 0x27000),
        execute_with(retained(), 12, 0x1_0002_8000, 0x188000, 0x28000),
        execute_with(retained(), 12, 0x1_0002_8000, 0x18a000, 0x28000),
    ] {
        assert_eq!(
            select(
                request(),
                retained(),
                changed,
                &service,
                owner(),
                handle,
                snapshot
            ),
            None
        );
        assert_eq!(observations(&service, handle), before);
    }
}

#[test]
fn same_numeric_snapshot_and_wrong_owner_or_descriptor_do_not_select_a_reply() {
    let entries = entries();
    let (service, handle, snapshot) = fixture(&entries);
    let before = observations(&service, handle);
    let changed = file_snapshot::from_source(1, 1, &other_source).unwrap();
    assert_eq!(changed.object(), snapshot.object());
    assert_eq!(changed.version(), snapshot.version());
    assert_eq!(changed.byte_length(), snapshot.byte_length());
    assert_ne!(changed, snapshot);
    assert_eq!(
        select(
            request(),
            retained(),
            execute(),
            &service,
            owner(),
            handle,
            changed
        ),
        None
    );
    assert_eq!(
        select(
            request(),
            retained(),
            execute(),
            &service,
            client_identity::new(7, 2).unwrap(),
            handle,
            snapshot
        ),
        None
    );
    let namespace = namespace::new(b"/lib", &entries).unwrap();
    let mut foreign = file_service::<2, fixture_source>::new(owner(), 6, 3).unwrap();
    let foreign_handle = foreign
        .open(owner(), 4, &namespace, b"/lib/libc", true, |_| {
            publication_result::committed
        })
        .unwrap();
    assert_ne!(foreign_handle, handle);
    assert_eq!(
        select(
            request(),
            retained(),
            execute(),
            &service,
            owner(),
            foreign_handle,
            snapshot
        ),
        None
    );
    assert_eq!(observations(&service, handle), before);
}

#[test]
fn watermark_offset_and_open_file_lifetime_are_checked_without_effects() {
    let entries = entries();
    let namespace = namespace::new(b"/lib", &entries).unwrap();
    for (read_sequence, length, close_on_exec) in [
        (9, 832, true),
        (10, 831, true),
        (10, 833, true),
        (10, 832, false),
    ] {
        let mut service = file_service::<2, fixture_source>::new(owner(), 5, 3).unwrap();
        let handle = service
            .open(owner(), 4, &namespace, b"/lib/libc", close_on_exec, |_| {
                publication_result::committed
            })
            .unwrap();
        service
            .read_into(
                owner(),
                read_sequence,
                handle,
                length,
                833,
                &mut (),
                &mut [0; 833],
                |_| publication_result::committed,
            )
            .unwrap();
        let before = observations(&service, handle);
        assert_eq!(
            select(
                request(),
                retained(),
                execute(),
                &service,
                owner(),
                handle,
                entries[0].file()
            ),
            None
        );
        assert_eq!(observations(&service, handle), before);
    }
    let (mut service, handle, snapshot) = fixture(&entries);
    service
        .metadata(owner(), 12, handle, |_| publication_result::committed)
        .unwrap();
    let before = observations(&service, handle);
    assert_eq!(
        select(
            request(),
            retained(),
            execute(),
            &service,
            owner(),
            handle,
            snapshot
        ),
        None
    );
    assert_eq!(observations(&service, handle), before);
    service.retire(owner()).unwrap();
    let before = observations(&service, handle);
    assert_eq!(
        select(
            request(),
            retained(),
            execute(),
            &service,
            owner(),
            handle,
            snapshot
        ),
        None
    );
    assert_eq!(observations(&service, handle), before);
}

#[test]
fn closed_reused_and_extra_descriptors_cannot_substitute_for_the_retained_file() {
    let entries = entries();
    let namespace = namespace::new(b"/lib", &entries).unwrap();
    let mut service = file_service::<2, fixture_source>::new(owner(), 5, 3).unwrap();
    let stale = service
        .open(owner(), 4, &namespace, b"/lib/libc", true, |_| {
            publication_result::committed
        })
        .unwrap();
    service
        .close(owner(), 5, stale, |_| publication_result::committed)
        .unwrap();
    let live = service
        .open(owner(), 6, &namespace, b"/lib/libc", true, |_| {
            publication_result::committed
        })
        .unwrap();
    service
        .read_into(owner(), 10, live, 832, 832, &mut (), &mut [0; 832], |_| {
            publication_result::committed
        })
        .unwrap();
    assert_eq!(stale.fd(), live.fd());
    assert_ne!(stale.generation(), live.generation());
    let before = observations(&service, live);
    assert_eq!(
        select(
            request(),
            retained(),
            execute(),
            &service,
            owner(),
            stale,
            entries[0].file()
        ),
        None
    );
    assert_eq!(observations(&service, live), before);

    let mut service = file_service::<2, fixture_source>::new(owner(), 5, 3).unwrap();
    let handle = service
        .open(owner(), 4, &namespace, b"/lib/libc", true, |_| {
            publication_result::committed
        })
        .unwrap();
    service
        .open(owner(), 5, &namespace, b"/lib/libc", true, |_| {
            publication_result::committed
        })
        .unwrap();
    service
        .read_into(
            owner(),
            10,
            handle,
            832,
            832,
            &mut (),
            &mut [0; 832],
            |_| publication_result::committed,
        )
        .unwrap();
    let before = observations(&service, handle);
    assert_eq!(
        select(
            request(),
            retained(),
            execute(),
            &service,
            owner(),
            handle,
            entries[0].file()
        ),
        None
    );
    assert_eq!(observations(&service, handle), before);
}

#[test]
fn preceding_readonly_request_result_and_acknowledgement_are_all_required() {
    let entries = entries();
    let (service, handle, snapshot) = fixture(&entries);
    let before = observations(&service, handle);
    let check = |changed| {
        assert_eq!(
            writable_file_mapping(
                request(),
                retained(),
                changed,
                &service,
                owner(),
                handle,
                snapshot
            ),
            None
        );
        assert_eq!(observations(&service, handle), before);
    };
    for index in 0..6 {
        let mut arguments = readonly_request().arguments();
        arguments[index] ^= 1;
        check(writable_mapping_history::new(
            execute(),
            invocation::new(13, 9, arguments).unwrap(),
            readonly_mapping_base,
            13,
        ));
    }
    for (sequence, number) in [
        (12, 9),
        (14, 9),
        ((1 << 32) | 13, 9),
        (13, 0),
        (13, (1 << 32) | 9),
    ] {
        check(writable_mapping_history::new(
            execute(),
            invocation::new(sequence, number, readonly_request().arguments()).unwrap(),
            readonly_mapping_base,
            13,
        ));
    }
    for result in [
        0,
        readonly_mapping_base + 4096,
        writable_mapping_base,
        u64::MAX,
    ] {
        check(writable_mapping_history::new(
            execute(),
            readonly_request(),
            result,
            13,
        ));
    }
    for acknowledged in [0, 11, 12, 14, (1 << 32) | 13, u64::MAX] {
        check(writable_mapping_history::new(
            execute(),
            readonly_request(),
            readonly_mapping_base,
            acknowledged,
        ));
    }
}
