use super::*;
use crate::source_mapping::{source_mapping_request, user_read_only};
use crate::source_mapping_execute::user_read_execute;
use crate::source_read::source_grant;

const creation_sequence: u64 = (1 << 32) | 100;
const execute_sequence: u64 = creation_sequence + 4;
const write_sequence: u64 = creation_sequence + 9;
const mapping_base: u64 = 0x4200_0000;

fn binding() -> source_binding {
    source_binding::new(source_grant, 12 * page_size + 17, 0x9876).unwrap()
}

fn retained_with(
    sequence: u64,
    base: u64,
    length: u64,
    binding: source_binding,
    handle: source_mapping_handle,
) -> source_mapping_retained_context {
    let rounded = (length + page_size - 1) & !(page_size - 1);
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
        creation_sequence,
        mapping_base,
        16 * page_size,
        binding(),
        source_mapping_handle::new((1 << 32) | 7, (1 << 32) | 9).unwrap(),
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
    execute_with(retained(), execute_sequence, 2 * page_size, 3 * page_size)
}

fn words() -> [u64; write_word_count] {
    [
        write_sequence,
        retained().handle().generation(),
        retained().handle().incarnation(),
        binding().grant(),
        binding().length(),
        binding().fnv64(),
        mapping_base + 7 * page_size,
        2 * page_size,
        7 * page_size,
        user_read_write,
        0,
        0,
    ]
}

fn decode(words: [u64; write_word_count]) -> Result<source_mapping_write_request, native_status> {
    source_mapping_write_request::decode(write_sequence, binding(), retained(), execute(), words)
}

#[test]
fn synthetic_geometry_and_full_width_correlations_are_not_linux_policy_or_authority() {
    let request = decode(words()).unwrap();
    assert_eq!(request.words(), words());
    assert_eq!(request.sequence(), write_sequence);
    assert_eq!(request.handle(), retained().handle());
    assert_eq!(request.binding(), binding());
    assert_eq!(request.previous_execute(), execute());
    assert_eq!(request.base(), mapping_base + 7 * page_size);
    assert_eq!(request.byte_length(), 2 * page_size);
    assert_eq!(request.source_offset(), 7 * page_size);
    assert_eq!(request.destination_offset(), 7 * page_size);
    assert_eq!(request.permissions(), user_read_write);
    assert_eq!((request.first_page(), request.page_count()), (7, 2));
    assert_eq!(decode(words()), Ok(request));
    for index in 0..3 {
        let mut narrowed = words();
        narrowed[index] &= u32::MAX as u64;
        assert!(decode(narrowed).is_err(), "field {index}");
    }
}

#[test]
fn complete_private_copy_preserves_every_little_endian_word() {
    let words = core::array::from_fn::<_, write_word_count, _>(|index| {
        0x8070_6050_4030_2010u64.wrapping_add(index as u64)
    });
    let mut bytes = [0; write_byte_count];
    for (word, destination) in words.iter().zip(bytes.chunks_exact_mut(8)) {
        destination.copy_from_slice(&word.to_le_bytes());
    }
    assert_eq!(write_words(bytes), words);
    bytes[95] ^= 0x80;
    assert_ne!(write_words(bytes), words);
}

#[test]
fn native_shape_refuses_stale_sequence_unaligned_extents_rights_and_reserved_fields() {
    for (index, value) in [
        (0, 0),
        (0, creation_sequence),
        (0, execute_sequence),
        (0, write_sequence + 1),
        (6, 0),
        (6, mapping_base - page_size),
        (6, mapping_base + 7 * page_size + 1),
        (6, user_address_limit),
        (6, !(page_size - 1)),
        (7, 0),
        (7, 1),
        (7, 2 * page_size + 1),
        (7, u64::MAX),
        (7, !(page_size - 1)),
        (8, 7 * page_size + 1),
        (8, 11 * page_size),
        (8, 12 * page_size),
        (8, !(page_size - 1)),
        (9, 0),
        (9, 1),
        (9, 2),
        (9, 4),
        (9, 5),
        (9, 7),
        (9, (1 << 32) | user_read_write),
        (9, u64::MAX),
        (10, 1),
        (10, u64::MAX),
        (11, 1),
        (11, u64::MAX),
    ] {
        let mut changed = words();
        changed[index] = value;
        assert_eq!(
            decode(changed),
            Err(native_status::invalid),
            "field {index} value {value}"
        );
    }
    for sequence in [0, creation_sequence, execute_sequence - 1, execute_sequence] {
        let mut changed = words();
        changed[0] = sequence;
        assert_eq!(
            source_mapping_write_request::decode(
                sequence,
                binding(),
                retained(),
                execute(),
                changed
            ),
            Err(native_status::invalid)
        );
    }
}

#[test]
fn each_binding_word_and_the_independent_current_binding_must_agree() {
    for index in 1..=5 {
        let mut changed = words();
        changed[index] ^= 1;
        assert_eq!(decode(changed), Err(native_status::denied), "field {index}");
    }
    for changed in [
        source_binding::new(source_grant, binding().length() + 1, binding().fnv64()).unwrap(),
        source_binding::new(source_grant, binding().length(), binding().fnv64() ^ 1).unwrap(),
    ] {
        let mut changed_words = words();
        changed_words[4] = changed.length();
        changed_words[5] = changed.fnv64();
        assert_eq!(
            source_mapping_write_request::decode(
                write_sequence,
                changed,
                retained(),
                execute(),
                changed_words
            ),
            Err(native_status::denied)
        );
    }
}

#[test]
fn full_initialized_pages_and_half_open_rx_nonoverlap_are_required() {
    for (first_page, pages, accepted) in [
        (0, 1, true),
        (1, 1, true),
        (1, 2, false),
        (2, 1, false),
        (4, 1, false),
        (4, 2, false),
        (5, 1, true),
        (5, 7, true),
        (11, 1, true),
        (11, 2, false),
        (12, 1, false),
        (13, 1, false),
        (15, 1, false),
        (16, 1, false),
    ] {
        let mut changed = words();
        changed[6] = mapping_base + first_page * page_size;
        changed[7] = pages * page_size;
        changed[8] = first_page * page_size;
        assert_eq!(
            decode(changed).is_ok(),
            accepted,
            "first {first_page} pages {pages}"
        );
    }
}

#[test]
fn independent_offsets_preserve_wire_words_and_destination_page_identity() {
    // Source may cover RX logical offsets: it is a separate immutable owner.
    // Only the private destination's virtual interval must avoid retained RX.
    for (destination, source) in [(7, 0), (7, 2), (7, 6), (7, 8), (7, 10), (0, 10)] {
        let mut changed = words();
        changed[6] = mapping_base + destination * page_size;
        changed[8] = source * page_size;
        let request = decode(changed).unwrap();
        assert_eq!(request.words(), changed);
        assert_eq!(request.destination_offset(), destination * page_size);
        assert_eq!(request.source_offset(), source * page_size);
        assert_eq!(
            (request.first_page(), request.page_count()),
            (destination, 2)
        );
        assert_eq!(decode(changed), Ok(request));
    }
}

#[test]
fn source_and_destination_extent_checks_cannot_substitute_for_each_other() {
    // The source has twelve complete pages and a seventeen-byte partial page;
    // the virtual reservation extends to sixteen pages. Neither extra region
    // permits a full page in either independent range.
    for (destination, source, pages, accepted) in [
        (10, 0, 2, true),
        (11, 0, 2, false),
        (12, 0, 1, false),
        (15, 0, 1, false),
        (7, 10, 2, true),
        (7, 11, 2, false),
        (7, 12, 1, false),
        (7, 15, 1, false),
        (1, 10, 1, true),
        (1, 10, 2, false),
        (4, 0, 1, false),
        (5, 0, 1, true),
    ] {
        let mut changed = words();
        changed[6] = mapping_base + destination * page_size;
        changed[7] = pages * page_size;
        changed[8] = source * page_size;
        assert_eq!(
            decode(changed).is_ok(),
            accepted,
            "destination {destination} source {source} pages {pages}"
        );
    }
}

#[test]
fn previous_execute_is_canonically_checked_against_the_supplied_creation() {
    // Public source and handle words alone do not establish that the old RX
    // request belongs to this creation's base, extent, or sequence.
    for changed in [
        retained_with(
            creation_sequence,
            mapping_base + page_size,
            16 * page_size,
            binding(),
            retained().handle(),
        ),
        retained_with(
            execute_sequence,
            mapping_base,
            16 * page_size,
            binding(),
            retained().handle(),
        ),
        retained_with(
            creation_sequence,
            mapping_base,
            3 * page_size,
            binding(),
            retained().handle(),
        ),
    ] {
        let mut candidate = words();
        candidate[6] = changed.creation().base();
        candidate[7] = page_size;
        candidate[8] = 0;
        assert!(
            source_mapping_write_request::decode(
                write_sequence,
                binding(),
                changed,
                execute(),
                candidate
            )
            .is_err()
        );
    }
    for foreign in [
        retained_with(
            creation_sequence,
            mapping_base,
            16 * page_size,
            binding(),
            source_mapping_handle::new(8, 9).unwrap(),
        ),
        retained_with(
            creation_sequence,
            mapping_base,
            16 * page_size,
            source_binding::new(source_grant, binding().length(), 0x8765).unwrap(),
            retained().handle(),
        ),
    ] {
        let previous = execute_with(foreign, execute_sequence, 2 * page_size, 3 * page_size);
        assert_eq!(
            source_mapping_write_request::decode(
                write_sequence,
                binding(),
                retained(),
                previous,
                words()
            ),
            Err(native_status::denied)
        );
    }
}

#[test]
fn large_source_never_expands_the_retained_virtual_extent() {
    let source = source_binding::new(source_grant, 8 * page_size, 0).unwrap();
    let retained = retained_with(
        1,
        user_address_limit - 4 * page_size,
        4 * page_size,
        source,
        source_mapping_handle::new(1, 1).unwrap(),
    );
    let execute = execute_with(retained, 2, 0, page_size);
    let mut words = [
        3,
        1,
        1,
        source_grant,
        source.length(),
        0,
        retained.creation().base() + page_size,
        3 * page_size,
        page_size,
        user_read_write,
        0,
        0,
    ];
    assert!(source_mapping_write_request::decode(3, source, retained, execute, words).is_ok());
    words[7] = 4 * page_size;
    assert_eq!(
        source_mapping_write_request::decode(3, source, retained, execute, words),
        Err(native_status::invalid)
    );
}

#[test]
fn historical_same_offset_six_page_extent_remains_valid_native_geometry() {
    let source = source_binding::new(source_grant, 2_190_608, 0x1234).unwrap();
    let retained = retained_with(
        11,
        0x1_0000_0000,
        2_231_696,
        source,
        source_mapping_handle::new(7, 9).unwrap(),
    );
    let execute = execute_with(retained, 12, 0x28000, 0x198000);
    let words = [
        14,
        7,
        9,
        source_grant,
        source.length(),
        source.fnv64(),
        0x1_0020_e000,
        0x6000,
        0x20e000,
        user_read_write,
        0,
        0,
    ];
    let request =
        source_mapping_write_request::decode(14, source, retained, execute, words).unwrap();
    assert_eq!((request.first_page(), request.page_count()), (526, 6));
    assert_eq!(request.destination_offset(), request.source_offset());
    assert_eq!(request.source_offset() + request.byte_length(), 0x214000);
    assert_eq!(request.words(), words);
    assert_eq!(retained.creation().data_pages(), 535);
    assert_eq!(retained.creation().virtual_pages(), 545);
}

#[test]
fn pinned_six_page_replacement_has_independent_source_and_destination_ranges() {
    let source = source_binding::new(source_grant, 2_129_424, 0x1234).unwrap();
    let retained = retained_with(
        11,
        0x1_0000_0000,
        2_174_352,
        source,
        source_mapping_handle::new(7, 9).unwrap(),
    );
    let execute = execute_with(retained, 12, 0x28000, 0x189000);
    let words = [
        14,
        7,
        9,
        source_grant,
        source.length(),
        source.fnv64(),
        0x1_0020_0000,
        0x6000,
        0x1ff000,
        user_read_write,
        0,
        0,
    ];
    let request =
        source_mapping_write_request::decode(14, source, retained, execute, words).unwrap();
    assert_eq!((request.first_page(), request.page_count()), (512, 6));
    assert_eq!(request.source_offset() / page_size, 511);
    assert_eq!(request.destination_offset(), 0x200000);
    assert_eq!(request.source_offset() + request.byte_length(), 0x205000);
    assert_eq!(
        request.destination_offset() + request.byte_length(),
        0x206000
    );
    assert_eq!(request.words(), words);
    assert_eq!(retained.creation().data_pages(), 520);
    assert_eq!(retained.creation().virtual_pages(), 531);
}

#[test]
fn transport_requires_exact_complete_copy_and_full_width_current_sequence() {
    let sequence = (1u64 << 48) + 14;
    let arguments = [sequence, 0x1000, write_byte_count as u64, 0, 0, 0];
    let call = source_mapping_write_call::decode(sequence, arguments).unwrap();
    assert_eq!(call.sequence(), sequence);
    assert_eq!(call.address(), 0x1000);
    assert_eq!(call.arguments(), arguments);
    for (index, value) in [
        (0, 14),
        (0, sequence + 1),
        (1, 0),
        (1, u64::MAX - 8),
        (1, user_address_limit - write_byte_count as u64 + 1),
        (2, 95),
        (2, 97),
        (2, (1u64 << 32) + 96),
        (3, 1),
        (4, 1),
        (5, 1),
    ] {
        let mut invalid = arguments;
        invalid[index] = value;
        assert_eq!(
            source_mapping_write_call::decode(sequence, invalid),
            Err(native_status::invalid)
        );
    }
    assert_eq!(
        source_mapping_write_call::decode(0, [0, 0x1000, 96, 0, 0, 0]),
        Err(native_status::invalid)
    );
    let last = source_mapping_write_call::decode(
        sequence,
        [sequence, user_address_limit - 96, 96, 0, 0, 0],
    )
    .unwrap();
    assert_eq!(last.address() + 96, user_address_limit);
}
