use super::*;
use crate::source_mapping::{source_mapping_request, user_read_only};
use crate::source_mapping_execute::user_read_execute;
use crate::source_read::source_grant;

const creation_sequence: u64 = (1 << 32) | 100;
const execute_sequence: u64 = creation_sequence + 4;
const write_sequence: u64 = creation_sequence + 9;
const zero_sequence: u64 = creation_sequence + 17;
const mapping_base: u64 = 0x4200_0000;

#[test]
fn zero_operation_copies_the_complete_canonical_twelve_word_packet() {
    assert_eq!(source_mapping_zero_operation, 34);
    assert_ne!(
        source_mapping_zero_operation,
        crate::source_mapping_write::source_mapping_write_operation,
    );
    assert_eq!(zero_word_count, 12);
    assert_eq!(zero_byte_count, 96);
    let sequence = (1 << 48) | 15;
    let address = user_address_limit - zero_byte_count as u64;
    let arguments = [sequence, address, 96, 0, 0, 0];
    let transport = source_mapping_zero_call::decode(sequence, arguments).unwrap();
    assert_eq!(
        (
            transport.sequence(),
            transport.address(),
            transport.arguments()
        ),
        (sequence, address, arguments)
    );
    for (index, value) in [(0, 15), (1, address + 1), (2, 95), (3, 1)] {
        let mut malformed = arguments;
        malformed[index] = value;
        assert_eq!(
            source_mapping_zero_call::decode(sequence, malformed),
            Err(native_status::invalid)
        );
    }
    let request = words();
    let mut bytes = [0; zero_byte_count];
    for (slot, word) in bytes.chunks_exact_mut(8).zip(request) {
        slot.copy_from_slice(&word.to_le_bytes());
    }
    assert_eq!(zero_words(bytes), request);
}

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

fn write_with(
    retained: source_mapping_retained_context,
    execute: source_mapping_execute_request,
    sequence: u64,
    offset: u64,
    length: u64,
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
            retained.creation().base() + offset,
            length,
            offset,
            user_read_write,
            0,
            0,
        ],
    )
    .unwrap()
}

fn write() -> source_mapping_write_request {
    write_with(
        retained(),
        execute(),
        write_sequence,
        7 * page_size,
        2 * page_size,
    )
}

fn words() -> [u64; zero_word_count] {
    [
        zero_sequence,
        retained().handle().generation(),
        retained().handle().incarnation(),
        binding().grant(),
        binding().length(),
        binding().fnv64(),
        mapping_base + 12 * page_size,
        4 * page_size - 23,
        user_read_write,
        0,
        0,
        0,
    ]
}

fn decode(words: [u64; zero_word_count]) -> Result<source_mapping_zero_request, native_status> {
    source_mapping_zero_request::decode(
        zero_sequence,
        binding(),
        retained(),
        execute(),
        write(),
        words,
    )
}

#[test]
fn synthetic_full_width_history_rounding_and_repeated_decoding_are_inert() {
    let request = decode(words()).unwrap();
    assert_eq!(request.words(), words());
    assert_eq!(request.sequence(), zero_sequence);
    assert_eq!(request.handle(), retained().handle());
    assert_eq!(request.binding(), binding());
    assert_eq!(request.previous_execute(), execute());
    assert_eq!(request.previous_write(), write());
    assert_eq!(request.base(), mapping_base + 12 * page_size);
    assert_eq!(request.byte_length(), 4 * page_size - 23);
    assert_eq!(request.rounded_byte_length(), 4 * page_size);
    assert_eq!(request.first_page(), 12);
    assert_eq!(request.page_count(), 4);
    assert_eq!(request.replaced_page_count(), 1);
    assert_eq!(request.newly_populated_page_count(), 3);
    assert_eq!(decode(words()), Ok(request));
    for index in 0..3 {
        let mut narrowed = words();
        narrowed[index] &= u32::MAX as u64;
        assert!(decode(narrowed).is_err(), "field {index}");
    }
    let mut last_sequence = words();
    last_sequence[0] = u64::MAX;
    assert_eq!(
        source_mapping_zero_request::decode(
            u64::MAX,
            binding(),
            retained(),
            execute(),
            write(),
            last_sequence
        )
        .unwrap()
        .sequence(),
        u64::MAX
    );
}

#[test]
fn existing_readonly_absent_and_mixed_intervals_have_distinct_backing_counts() {
    for (first, length, replaced, populated) in [
        (0, page_size, 1, 0),
        (5, 2 * page_size, 2, 0),
        (9, 3 * page_size, 3, 0),
        (12, 1, 1, 0),
        (12, page_size, 1, 0),
        (12, page_size + 1, 1, 1),
        (12, 4 * page_size, 1, 3),
        (13, 1, 0, 1),
        (13, 3 * page_size, 0, 3),
        (15, page_size, 0, 1),
    ] {
        let mut candidate = words();
        candidate[6] = mapping_base + first * page_size;
        candidate[7] = length;
        let request = decode(candidate).unwrap();
        assert_eq!(request.first_page(), first);
        assert_eq!(request.byte_length(), length);
        assert_eq!(request.page_count(), replaced + populated);
        assert_eq!(request.replaced_page_count(), replaced);
        assert_eq!(request.newly_populated_page_count(), populated);
    }
}

#[test]
fn every_shape_field_and_checked_rounding_or_end_must_be_valid() {
    for (index, value) in [
        (0, 0),
        (0, creation_sequence),
        (0, execute_sequence),
        (0, write_sequence),
        (0, zero_sequence + 1),
        (6, 0),
        (6, mapping_base - page_size),
        (6, mapping_base + 12 * page_size + 1),
        (6, user_address_limit),
        (6, !(page_size - 1)),
        (7, 0),
        (7, 4 * page_size + 1),
        (7, u64::MAX),
        (7, !(page_size - 1)),
        (8, 0),
        (8, 1),
        (8, 2),
        (8, 4),
        (8, 5),
        (8, 7),
        (8, (1 << 32) | user_read_write),
        (8, u64::MAX),
        (9, 1),
        (9, u64::MAX),
        (10, 1),
        (10, u64::MAX),
        (11, 1),
        (11, u64::MAX),
    ] {
        let mut candidate = words();
        candidate[index] = value;
        assert_eq!(
            decode(candidate),
            Err(native_status::invalid),
            "field {index} value {value}"
        );
    }
    for sequence in [
        0,
        creation_sequence,
        execute_sequence,
        write_sequence,
        write_sequence - 1,
    ] {
        let mut candidate = words();
        candidate[0] = sequence;
        assert_eq!(
            source_mapping_zero_request::decode(
                sequence,
                binding(),
                retained(),
                execute(),
                write(),
                candidate
            ),
            Err(native_status::invalid)
        );
    }
}

#[test]
fn every_source_handle_word_and_independent_current_binding_must_match() {
    for index in 1..=5 {
        let mut candidate = words();
        candidate[index] ^= 1;
        assert_eq!(
            decode(candidate),
            Err(native_status::denied),
            "field {index}"
        );
    }
    for changed in [
        source_binding::new(source_grant, binding().length() + 1, binding().fnv64()).unwrap(),
        source_binding::new(source_grant, binding().length(), binding().fnv64() ^ 1).unwrap(),
    ] {
        let mut candidate = words();
        candidate[4] = changed.length();
        candidate[5] = changed.fnv64();
        assert_eq!(
            source_mapping_zero_request::decode(
                zero_sequence,
                changed,
                retained(),
                execute(),
                write(),
                candidate
            ),
            Err(native_status::denied)
        );
    }
    let mut malformed = words();
    malformed[1] ^= 1;
    malformed[7] = 0;
    assert_eq!(decode(malformed), Err(native_status::invalid));
}

#[test]
fn rounded_half_open_coverage_preserves_both_rx_and_rw_intervals() {
    for (first, length, accepted) in [
        (1, page_size, true),
        (1, page_size + 1, false),
        (2, 1, false),
        (4, page_size, false),
        (4, page_size + 1, false),
        (5, page_size, true),
        (6, page_size, true),
        (6, page_size + 1, false),
        (7, 1, false),
        (8, page_size, false),
        (8, page_size + 1, false),
        (9, 1, true),
        (15, page_size + 1, false),
        (16, 1, false),
    ] {
        let mut candidate = words();
        candidate[6] = mapping_base + first * page_size;
        candidate[7] = length;
        assert_eq!(
            decode(candidate).is_ok(),
            accepted,
            "first {first} length {length}"
        );
    }
}

#[test]
fn prior_rx_and_rw_are_revalidated_against_this_context_and_each_other() {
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
        assert!(
            source_mapping_zero_request::decode(
                zero_sequence,
                binding(),
                changed,
                execute(),
                write(),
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
        let foreign_execute = execute_with(foreign, execute_sequence, 2 * page_size, 3 * page_size);
        let foreign_write = write_with(
            foreign,
            foreign_execute,
            write_sequence,
            7 * page_size,
            2 * page_size,
        );
        assert_eq!(
            source_mapping_zero_request::decode(
                zero_sequence,
                binding(),
                retained(),
                foreign_execute,
                foreign_write,
                words()
            ),
            Err(native_status::denied)
        );
        assert_eq!(
            source_mapping_zero_request::decode(
                zero_sequence,
                binding(),
                retained(),
                execute(),
                foreign_write,
                words()
            ),
            Err(native_status::denied)
        );
    }
    let other_execute = execute_with(retained(), execute_sequence, page_size, page_size);
    let other_write = write_with(
        retained(),
        other_execute,
        write_sequence,
        7 * page_size,
        2 * page_size,
    );
    assert_eq!(other_write.words(), write().words());
    assert_ne!(other_write.previous_execute(), execute());
    assert_eq!(
        source_mapping_zero_request::decode(
            zero_sequence,
            binding(),
            retained(),
            execute(),
            other_write,
            words()
        ),
        Err(native_status::denied)
    );
}

#[test]
fn canonical_end_is_allowed_but_source_length_never_expands_the_reservation() {
    let source = source_binding::new(source_grant, 32 * page_size, 0).unwrap();
    let retained = retained_with(
        1,
        user_address_limit - 16 * page_size,
        16 * page_size,
        source,
        source_mapping_handle::new(1, 1).unwrap(),
    );
    let execute = execute_with(retained, 2, 2 * page_size, 3 * page_size);
    let write = write_with(retained, execute, 3, 7 * page_size, 2 * page_size);
    let mut candidate = [
        4,
        1,
        1,
        source.grant(),
        source.length(),
        source.fnv64(),
        retained.creation().base() + 9 * page_size,
        7 * page_size,
        user_read_write,
        0,
        0,
        0,
    ];
    let request =
        source_mapping_zero_request::decode(4, source, retained, execute, write, candidate)
            .unwrap();
    assert_eq!(
        request.base() + request.rounded_byte_length(),
        user_address_limit
    );
    assert_eq!(
        (
            request.replaced_page_count(),
            request.newly_populated_page_count()
        ),
        (7, 0)
    );
    candidate[7] += 1;
    assert_eq!(
        source_mapping_zero_request::decode(4, source, retained, execute, write, candidate),
        Err(native_status::invalid)
    );
}

#[test]
fn equal_and_shifted_write_history_leave_distinct_zero_tail_counts() {
    let source = source_binding::new(source_grant, 2_190_608, 0x1234).unwrap();
    let retained = retained_with(
        11,
        0x1_0000_0000,
        2_231_696,
        source,
        source_mapping_handle::new(7, 9).unwrap(),
    );
    let execute = execute_with(retained, 12, 0x28000, 0x198000);
    let write = write_with(retained, execute, 14, 0x20e000, 0x6000);
    let words = [
        15,
        7,
        9,
        source.grant(),
        source.length(),
        source.fnv64(),
        0x1_0021_4000,
        0xcd90,
        user_read_write,
        0,
        0,
        0,
    ];
    let request =
        source_mapping_zero_request::decode(15, source, retained, execute, write, words).unwrap();
    assert_eq!(request.words(), words);
    assert_eq!(
        (request.byte_length(), request.rounded_byte_length()),
        (52_624, 53_248)
    );
    assert_eq!((request.first_page(), request.page_count()), (532, 13));
    assert_eq!(
        (
            request.replaced_page_count(),
            request.newly_populated_page_count()
        ),
        (3, 10)
    );
    assert_eq!(request.rounded_byte_length() - request.byte_length(), 624);
    assert_eq!(retained.creation().data_pages(), 535);
    assert_eq!(
        request.first_page() + request.page_count(),
        retained.creation().virtual_pages()
    );
    assert_eq!(retained.creation().virtual_pages(), 545);

    // Current libc has shifted source bytes in its adjacent writable interval.
    // The zero request's backed/absent split still follows the destination plan.
    let source = source_binding::new(source_grant, 2_129_424, 0x1234).unwrap();
    let retained = retained_with(
        11,
        0x1_0000_0000,
        2_174_352,
        source,
        source_mapping_handle::new(7, 9).unwrap(),
    );
    let execute = execute_with(retained, 12, 0x28000, 0x189000);
    let mut write_words = write_with(retained, execute, 14, 0x200000, 0x6000).words();
    write_words[8] = 0x1ff000;
    let write =
        source_mapping_write_request::decode(14, source, retained, execute, write_words).unwrap();
    let mut current_words = words;
    current_words[4] = source.length();
    current_words[6] = 0x1_0020_6000;
    let request =
        source_mapping_zero_request::decode(15, source, retained, execute, write, current_words)
            .unwrap();
    assert_eq!(request.words(), current_words);
    assert_eq!(request.previous_write(), write);
    assert_eq!(write.first_page(), 512);
    assert_eq!(write.source_offset(), 0x1ff000);
    assert_eq!((request.first_page(), request.page_count()), (518, 13));
    assert_eq!(request.replaced_page_count(), 2);
    assert_eq!(request.newly_populated_page_count(), 11);
    assert_eq!(retained.creation().data_pages(), 520);
    assert_eq!(retained.creation().virtual_pages(), 531);
    assert_eq!(request.first_page() + request.page_count(), 531);

    // The last admitted writable destination page sits beyond the end of its
    // shifted source interval. It must still be protected from replacement.
    current_words[6] = 0x1_0020_5000;
    current_words[7] = 1;
    assert_eq!(
        source_mapping_zero_request::decode(15, source, retained, execute, write, current_words),
        Err(native_status::invalid)
    );
}

#[test]
fn initialized_source_write_contract_still_refuses_padding_and_absent_pages() {
    for (offset, length) in [
        (12 * page_size, page_size),
        (13 * page_size, page_size),
        (12 * page_size, 4 * page_size),
    ] {
        let mut candidate = write().words();
        candidate[6] = mapping_base + offset;
        candidate[7] = length;
        candidate[8] = offset;
        assert_eq!(
            source_mapping_write_request::decode(
                write_sequence,
                binding(),
                retained(),
                execute(),
                candidate
            ),
            Err(native_status::invalid)
        );
    }
}
