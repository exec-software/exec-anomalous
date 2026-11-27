use super::*;
use crate::file_service::{namespace, namespace_entry, publication_result, source_error};
use crate::loader_mapping_policy::proof_base;
use crate::loader_readonly_policy::readonly_mapping_base;
use crate::loader_writable_policy::writable_mapping_base;
use crate::source_mapping::{source_mapping_request, user_read_only};
use crate::source_mapping_execute::{source_mapping_execute_request, user_read_execute};
use crate::source_mapping_lifetime::source_mapping_handle;
use crate::source_read::{source_binding, source_grant};
use core::cell::Cell;

#[derive(Debug)]
struct fixture_source {
    identity: u64,
    length: u64,
    reads: Cell<u64>,
}

impl PartialEq for fixture_source {
    fn eq(&self, other: &Self) -> bool {
        self.identity == other.identity && self.length == other.length
    }
}

impl Eq for fixture_source {}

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
        self.reads.set(self.reads.get() + 1);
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

fn source(identity: u64) -> fixture_source {
    fixture_source {
        identity,
        length: 2_129_424,
        reads: Cell::new(0),
    }
}

fn owner() -> client_identity {
    client_identity::new(7, 1).unwrap()
}

fn binding() -> source_binding {
    source_binding::new(source_grant, 2_129_424, 0x1234).unwrap()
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
    offset: u64,
    length: u64,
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
            retained.creation().base() + offset,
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
    execute_with(retained(), 12, 0x28000, 0x189000)
}

fn write_with(
    retained: source_mapping_retained_context,
    execute: source_mapping_execute_request,
    sequence: u64,
    destination_offset: u64,
    length: u64,
    source_offset: u64,
) -> source_mapping_write_request {
    source_mapping_write_request::decode(
        sequence,
        retained.binding(),
        retained,
        execute,
        [
            sequence,
            retained.handle().generation(),
            retained.handle().incarnation(),
            retained.binding().grant(),
            retained.binding().length(),
            retained.binding().fnv64(),
            retained.creation().base() + destination_offset,
            length,
            source_offset,
            user_read_write,
            0,
            0,
        ],
    )
    .unwrap()
}

fn write() -> source_mapping_write_request {
    write_with(retained(), execute(), 14, 0x200000, 0x6000, 0x1ff000)
}

fn readonly() -> invocation {
    invocation::new(13, 9, [0x1_001b_1000, 0x4f000, 1, 0x812, 3, 0x1b1000]).unwrap()
}

fn writable() -> invocation {
    invocation::new(14, 9, [0x1_0020_0000, 0x6000, 3, 0x812, 3, 0x1ff000]).unwrap()
}

fn request() -> invocation {
    invocation::new(
        15,
        9,
        [0x1_0020_6000, 0xcd90, 3, 0x32, 0x0000_0000_ffff_ffff, 0],
    )
    .unwrap()
}

fn writable_history() -> writable_mapping_history {
    writable_mapping_history::new(execute(), readonly(), readonly_mapping_base, 13)
}

fn history() -> zero_mapping_history {
    zero_mapping_history::new(
        writable_history(),
        writable(),
        write(),
        writable_mapping_base,
        14,
    )
}

fn entries(source: &fixture_source) -> [namespace_entry<'_, fixture_source>; 1] {
    [namespace_entry::new(
        b"/lib/libc",
        file_snapshot::from_source(1, 1, source).unwrap(),
    )
    .unwrap()]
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

#[derive(Debug, Eq, PartialEq)]
struct observations<'a> {
    sequence: u64,
    open_count: usize,
    fenced: bool,
    descriptor: Option<descriptor_handle>,
    snapshot: Option<file_snapshot<'a, fixture_source>>,
    offset: Option<u64>,
    close_on_exec: Option<bool>,
    source_reads: u64,
}

fn observe<'a>(
    service: &file_service<'a, 2, fixture_source>,
    handle: descriptor_handle,
    source: &fixture_source,
) -> observations<'a> {
    observations {
        sequence: service.last_sequence(),
        open_count: service.open_count(),
        fenced: service.is_fenced(),
        descriptor: service.handle_for_fd(owner(), 3).ok(),
        snapshot: service.file(owner(), handle).ok(),
        offset: service.offset(owner(), handle).ok(),
        close_on_exec: service.close_on_exec(owner(), handle).ok(),
        source_reads: source.reads.get(),
    }
}

fn select(
    request: invocation,
    history: zero_mapping_history,
    service: &file_service<'_, 2, fixture_source>,
    handle: descriptor_handle,
    snapshot: file_snapshot<'_, fixture_source>,
) -> Option<source_mapping_zero_request> {
    zero_backed_mapping(
        request,
        retained(),
        history,
        service,
        owner(),
        handle,
        snapshot,
    )
}

#[test]
fn exact_anonymous_request_proposes_thirteen_zero_pages_without_file_effects() {
    let source = source(1);
    let entries = entries(&source);
    let (service, handle, snapshot) = fixture(&entries);
    let before = observe(&service, handle, &source);
    assert_eq!(
        (
            before.sequence,
            before.open_count,
            before.offset,
            before.source_reads
        ),
        (10, 1, Some(832), 1)
    );
    let proposed = select(request(), history(), &service, handle, snapshot).unwrap();
    assert_eq!(proposed.sequence(), 15);
    assert_eq!(proposed.base(), zero_mapping_base);
    assert_eq!(proposed.byte_length(), zero_mapping_length);
    assert_eq!(proposed.rounded_byte_length(), 0xd000);
    assert_eq!(proposed.handle(), retained().handle());
    assert_eq!(proposed.binding(), binding());
    assert_eq!(proposed.previous_execute(), execute());
    assert_eq!(proposed.previous_write(), write());
    assert_eq!(proposed.previous_write().source_offset(), 0x1ff000);
    assert_eq!(proposed.previous_write().destination_offset(), 0x200000);
    assert_eq!((proposed.first_page(), proposed.page_count()), (518, 13));
    assert_eq!(
        (
            proposed.replaced_page_count(),
            proposed.newly_populated_page_count()
        ),
        (2, 11)
    );
    assert_eq!(proposed.words()[8..], [user_read_write, 0, 0, 0]);
    assert_eq!(observe(&service, handle, &source), before);
    assert_eq!(
        select(request(), history(), &service, handle, snapshot),
        Some(proposed)
    );
    assert_eq!(observe(&service, handle, &source), before);
}

#[test]
fn all_foreign_words_are_exact_including_zero_extended_anonymous_fd() {
    let source = source(1);
    let entries = entries(&source);
    let (service, handle, snapshot) = fixture(&entries);
    let before = observe(&service, handle, &source);
    for (index, value) in [
        (0, 0),
        (0, zero_mapping_base - 4096),
        (0, zero_mapping_base + 1),
        (0, 0x1_0021_4000),
        (1, 0),
        (1, 0xcd8f),
        (1, 0xcd91),
        (1, 0xd000),
        (1, u64::MAX),
        (2, 0),
        (2, 1),
        (2, 5),
        (2, (1 << 32) | 3),
        (3, 0x12),
        (3, 0x22),
        (3, 0x812),
        (3, (1 << 32) | 0x32),
        (4, 0),
        (4, 3),
        (4, 0xffff_fffe),
        (4, 0x1_ffff_ffff),
        (4, u64::MAX),
        (5, 1),
        (5, 0x214000),
        (5, u64::MAX),
    ] {
        let mut arguments = request().arguments();
        arguments[index] = value;
        assert_eq!(
            select(
                invocation::new(15, 9, arguments).unwrap(),
                history(),
                &service,
                handle,
                snapshot
            ),
            None,
            "field {index} value {value}"
        );
        assert_eq!(observe(&service, handle, &source), before);
    }
    for (sequence, number) in [
        (14, 9),
        (16, 9),
        ((1 << 32) | 15, 9),
        (15, 0),
        (15, (1 << 32) | 9),
    ] {
        assert_eq!(
            select(
                invocation::new(sequence, number, request().arguments()).unwrap(),
                history(),
                &service,
                handle,
                snapshot
            ),
            None
        );
        assert_eq!(observe(&service, handle, &source), before);
    }
}

#[test]
fn writable_request_result_and_acknowledgement_must_all_be_exact() {
    let source = source(1);
    let entries = entries(&source);
    let (service, handle, snapshot) = fixture(&entries);
    let before = observe(&service, handle, &source);
    let check = |changed| {
        assert_eq!(select(request(), changed, &service, handle, snapshot), None);
        assert_eq!(observe(&service, handle, &source), before);
    };
    for index in 0..6 {
        let mut arguments = writable().arguments();
        arguments[index] ^= 1;
        check(zero_mapping_history::new(
            writable_history(),
            invocation::new(14, 9, arguments).unwrap(),
            write(),
            writable_mapping_base,
            14,
        ));
    }
    for (sequence, number) in [
        (13, 9),
        (15, 9),
        ((1 << 32) | 14, 9),
        (14, 0),
        (14, (1 << 32) | 9),
    ] {
        check(zero_mapping_history::new(
            writable_history(),
            invocation::new(sequence, number, writable().arguments()).unwrap(),
            write(),
            writable_mapping_base,
            14,
        ));
    }
    for result in [0, writable_mapping_base + 4096, zero_mapping_base, u64::MAX] {
        check(zero_mapping_history::new(
            writable_history(),
            writable(),
            write(),
            result,
            14,
        ));
    }
    for acknowledged in [0, 12, 13, 15, (1 << 32) | 14, u64::MAX] {
        check(zero_mapping_history::new(
            writable_history(),
            writable(),
            write(),
            writable_mapping_base,
            acknowledged,
        ));
    }
}

#[test]
fn predecessor_native_write_and_its_embedded_rx_cannot_be_substituted() {
    let source = source(1);
    let entries = entries(&source);
    let (service, handle, snapshot) = fixture(&entries);
    let before = observe(&service, handle, &source);
    let other_execute = execute_with(retained(), 12, 0x28000, 0x188000);
    for changed in [
        write_with(retained(), execute(), 15, 0x200000, 0x6000, 0x1ff000),
        write_with(retained(), execute(), 14, 0x1ff000, 0x6000, 0x1ff000),
        write_with(retained(), execute(), 14, 0x200000, 0x5000, 0x1ff000),
        write_with(retained(), execute(), 14, 0x200000, 0x6000, 0x200000),
        write_with(retained(), other_execute, 14, 0x200000, 0x6000, 0x1ff000),
    ] {
        assert_eq!(
            select(
                request(),
                zero_mapping_history::new(
                    writable_history(),
                    writable(),
                    changed,
                    changed.base(),
                    14
                ),
                &service,
                handle,
                snapshot
            ),
            None
        );
        assert_eq!(observe(&service, handle, &source), before);
    }
    let foreign = retained_with(
        11,
        proof_base,
        2_174_352,
        binding(),
        source_mapping_handle::new(18, 19).unwrap(),
    );
    let foreign_execute = execute_with(foreign, 12, 0x28000, 0x189000);
    let foreign_write = write_with(foreign, foreign_execute, 14, 0x200000, 0x6000, 0x1ff000);
    assert_eq!(
        select(
            request(),
            zero_mapping_history::new(
                writable_history(),
                writable(),
                foreign_write,
                foreign_write.base(),
                14
            ),
            &service,
            handle,
            snapshot
        ),
        None
    );
    assert_eq!(observe(&service, handle, &source), before);
}

#[test]
fn preceding_readonly_and_execute_observations_are_recognized_again() {
    let source = source(1);
    let entries = entries(&source);
    let (service, handle, snapshot) = fixture(&entries);
    let before = observe(&service, handle, &source);
    let check = |previous| {
        let changed =
            zero_mapping_history::new(previous, writable(), write(), writable_mapping_base, 14);
        assert_eq!(select(request(), changed, &service, handle, snapshot), None);
        assert_eq!(observe(&service, handle, &source), before);
    };
    for index in 0..6 {
        let mut arguments = readonly().arguments();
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
            invocation::new(sequence, number, readonly().arguments()).unwrap(),
            readonly_mapping_base,
            13,
        ));
    }
    for result in [0, readonly_mapping_base + 4096, u64::MAX] {
        check(writable_mapping_history::new(
            execute(),
            readonly(),
            result,
            13,
        ));
    }
    for acknowledged in [0, 12, 14, (1 << 32) | 13, u64::MAX] {
        check(writable_mapping_history::new(
            execute(),
            readonly(),
            readonly_mapping_base,
            acknowledged,
        ));
    }
    check(writable_mapping_history::new(
        execute_with(retained(), 12, 0x28000, 0x188000),
        readonly(),
        readonly_mapping_base,
        13,
    ));
}

#[test]
fn changed_retained_geometry_handle_or_source_cannot_reuse_history() {
    let source = source(1);
    let entries = entries(&source);
    let (service, handle, snapshot) = fixture(&entries);
    let before = observe(&service, handle, &source);
    for changed in [
        retained_with(10, proof_base, 2_174_352, binding(), retained().handle()),
        retained_with(
            11,
            proof_base - 4096,
            2_174_352,
            binding(),
            retained().handle(),
        ),
        retained_with(11, proof_base, 0x212000, binding(), retained().handle()),
        retained_with(11, proof_base, 0x214000, binding(), retained().handle()),
        retained_with(
            11,
            proof_base,
            2_174_352,
            source_binding::new(source_grant, 0x207fff, 0x1234).unwrap(),
            retained().handle(),
        ),
        retained_with(
            11,
            proof_base,
            2_174_352,
            source_binding::new(source_grant, binding().length(), 0x5678).unwrap(),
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
            zero_backed_mapping(
                request(),
                changed,
                history(),
                &service,
                owner(),
                handle,
                snapshot
            ),
            None
        );
        assert_eq!(observe(&service, handle, &source), before);
    }
}

#[test]
fn wrong_owner_source_or_descriptor_retains_every_service_observation() {
    let other_source = source(2);
    let source = source(1);
    let entries = entries(&source);
    let (service, handle, snapshot) = fixture(&entries);
    let before = observe(&service, handle, &source);
    let changed = file_snapshot::from_source(1, 1, &other_source).unwrap();
    assert_eq!(
        (changed.object(), changed.version(), changed.byte_length()),
        (
            snapshot.object(),
            snapshot.version(),
            snapshot.byte_length()
        )
    );
    assert_ne!(changed, snapshot);
    assert_eq!(
        select(request(), history(), &service, handle, changed),
        None
    );
    assert_eq!(
        zero_backed_mapping(
            request(),
            retained(),
            history(),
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
        select(request(), history(), &service, foreign_handle, snapshot),
        None
    );
    assert_eq!(observe(&service, handle, &source), before);
    assert_eq!(other_source.reads.get(), 0);
}

#[test]
fn watermark_offset_close_flag_and_fencing_are_preserved_on_refusal() {
    let source = source(1);
    let entries = entries(&source);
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
        let before = observe(&service, handle, &source);
        assert_eq!(
            select(request(), history(), &service, handle, entries[0].file()),
            None
        );
        assert_eq!(observe(&service, handle, &source), before);
    }
    let (mut service, handle, snapshot) = fixture(&entries);
    service
        .metadata(owner(), 12, handle, |_| publication_result::committed)
        .unwrap();
    let before = observe(&service, handle, &source);
    assert_eq!(
        select(request(), history(), &service, handle, snapshot),
        None
    );
    assert_eq!(observe(&service, handle, &source), before);
    service.retire(owner()).unwrap();
    let before = observe(&service, handle, &source);
    assert_eq!(
        select(request(), history(), &service, handle, snapshot),
        None
    );
    assert_eq!(observe(&service, handle, &source), before);
}

#[test]
fn reused_and_extra_descriptors_do_not_satisfy_retained_file_history() {
    let source = source(1);
    let entries = entries(&source);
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
    let before = observe(&service, stale, &source);
    assert_eq!(
        select(request(), history(), &service, stale, entries[0].file()),
        None
    );
    assert_eq!(observe(&service, stale, &source), before);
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
    let before = observe(&service, live, &source);
    assert_eq!(
        select(request(), history(), &service, stale, entries[0].file()),
        None
    );
    assert_eq!(observe(&service, live, &source), before);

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
    let before = observe(&service, handle, &source);
    assert_eq!(
        select(request(), history(), &service, handle, entries[0].file()),
        None
    );
    assert_eq!(observe(&service, handle, &source), before);
}
