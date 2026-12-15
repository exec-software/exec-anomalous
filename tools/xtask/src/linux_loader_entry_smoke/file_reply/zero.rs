//! Anonymous publication after the pinned writable reply. Physical samples
//! corroborate the owner-verified tree and the retained old data snapshot.
use super::*;

pub(super) const event: &str = "kernel.linux_loader_entry_test.zero";
const mapping_base: u64 = 0x1_0000_0000;
const zero_base: u64 = 0x1_0020_6000;
const byte_length: u64 = 0xcd90;
const page: u64 = 4096;
const rounded_length: u64 = byte_length.div_ceil(page) * page;
const address_mask: u64 = 0x000f_ffff_ffff_f000;
const accessed: u64 = 1 << 5;
const dirty: u64 = 1 << 6;
const nx: u64 = 1 << 63;
const addresses: [u64; 6] = [
    0x1_0002_8000,
    0x1_0020_0000,
    zero_base,
    zero_base + page,
    zero_base + 2 * page,
    zero_base + rounded_length - page,
];

pub(super) fn verify_return(
    boundary: &structured_record,
    creation: &structured_record,
    file: &[u8],
) -> Result<(), String> {
    require_number(boundary, events[9], "sequence", 15)?;
    require_number(boundary, events[9], "number", 9)?;
    require_number(boundary, events[9], "result_bits", zero_base)?;
    require_bool(boundary, events[9], "returned_to_caller", true)?;
    for (index, value) in [zero_base, byte_length, 3, 0x32, 0xffff_ffff, 0]
        .into_iter()
        .enumerate()
    {
        require_number(boundary, events[9], &format!("arg{index}"), value)?;
    }
    require_number(creation, events[9], "result_bits", mapping_base)?;
    let extent = required_number(creation, events[9], "arg1")?;
    let populated = (file.len() as u64).div_ceil(page) * page;
    check(
        zero_base - mapping_base + byte_length == extent
            && populated == zero_base - mapping_base + 2 * page
            && extent.div_ceil(page) * page == zero_base - mapping_base + rounded_length,
        "anonymous request does not replace two populated and eleven reserved pages",
    )
}

pub(super) fn words<const N: usize>(
    record: &structured_record,
    name: &str,
    field: &str,
) -> Result<[u64; N], String> {
    let bytes = decode_hex(record, name, field, N * 8)?;
    Ok(core::array::from_fn(|index| {
        u64::from_le_bytes(bytes[index * 8..index * 8 + 8].try_into().unwrap())
    }))
}

pub(super) fn physical_frame(value: u64) -> u64 {
    value & address_mask
}

pub(super) fn verify_leases(ranges: &[(u64, u64)]) -> Result<(), String> {
    for (index, (base, length)) in ranges.iter().copied().enumerate() {
        check(
            base != 0
                && base.is_multiple_of(page)
                && base
                    .checked_add(length)
                    .is_some_and(|end| end <= memory_address_limit)
                && ranges[..index]
                    .iter()
                    .all(|(other, bytes)| base >= other + bytes || base + length <= *other),
            "anonymous physical lease escaped RAM or aliases retained storage",
        )?;
    }
    Ok(())
}

fn verify_paths(
    record: &structured_record,
    writable: &structured_record,
    fresh: u64,
    snapshot: u64,
    source_bytes: u64,
) -> Result<(), String> {
    check(
        words::<6>(record, event, "addresses_hex")? == addresses,
        "anonymous samples omit original RX/RW or one of the mixed mapping boundaries",
    )?;
    let ready = words::<24>(record, event, "paths_ready_hex")?;
    let terminal = words::<24>(record, event, "paths_terminal_hex")?;
    let displaced = words::<8>(record, event, "displaced_paths_hex")?;
    let prior = words::<20>(writable, write::event, "paths_ready_hex")?;
    let prior_terminal = words::<20>(writable, write::event, "paths_terminal_hex")?;
    let original = physical_frame(prior[3]);
    verify_leases(&[
        (required_number(record, event, "caller_root")?, page),
        (required_number(record, event, "candidate_root")?, page),
        (physical_frame(prior[0]), page),
        (physical_frame(prior[1]), page),
        (physical_frame(prior[2]), page),
        (physical_frame(prior[10]), page),
        (original, source_bytes.div_ceil(page) * page),
        (fresh, rounded_length),
        (snapshot, 6 * page),
    ])?;
    for (index, path) in displaced.chunks_exact(4).enumerate() {
        for level in 0..3 {
            check(
                path[level] & !accessed == prior[16 + level] & !accessed,
                "displaced read-only pages changed their original table ownership",
            )?;
        }
        check(
            path[3] & !accessed
                == (original + zero_base - mapping_base + index as u64 * page) | nx | 0x205,
            "displaced source pages did not retain their original RO/NX backing",
        )?;
    }
    for (index, address) in addresses.into_iter().enumerate() {
        let start = 4 * index;
        // RX uses the first leaf table. All retained RW and zero samples
        // share the second leaf table of the original 531-page reservation.
        let prior_start = if index == 0 { 4 } else { 8 };
        let ready_path = &ready[start..start + 4];
        let terminal_path = &terminal[start..start + 4];
        for level in 0..3 {
            check(
                ready_path[level] & !accessed == prior[prior_start + level] & !accessed
                    && terminal_path[level] & !accessed == ready_path[level] & !accessed
                    && terminal_path[level] & ready_path[level] & accessed
                        == ready_path[level] & accessed,
                "anonymous transaction changed retained table ancestry",
            )?;
        }
        let mutable = index > 0;
        let runtime_bits = accessed | if mutable { dirty } else { 0 };
        if index < 2 {
            check(
                ready_path[3] & !runtime_bits == prior[prior_start + 3] & !runtime_bits
                    && terminal_path == &prior_terminal[prior_start..prior_start + 4],
                "anonymous transaction disturbed earlier RX/RW leaf ownership",
            )?;
        } else {
            let expected = (fresh + address - zero_base) | nx | 0x207;
            check(
                ready_path[3] == expected && terminal_path[3] & !runtime_bits == expected,
                "anonymous leaf did not enter as clean fresh RW/NX",
            )?;
        }
        check(
            terminal_path[3] & ready_path[3] & runtime_bits == ready_path[3] & runtime_bits,
            "admitted anonymous path lost an existing Accessed or Dirty witness",
        )?;
    }
    check(
        prior_terminal[16..20] == terminal[8..12],
        "writable neighbour did not follow the corresponding new anonymous leaf",
    )
}

pub(super) fn verify(
    record: &structured_record,
    writable: &structured_record,
    flow: &flow,
    file: &[u8],
) -> Result<(), String> {
    let numbers = [
        ("sequence", 15),
        ("next_sequence", 16),
        ("base", zero_base),
        ("byte_length", byte_length),
        ("rounded_byte_length", rounded_length),
        ("confirmed_pages", 13),
        ("replaced_pages", 2),
        ("newly_populated_pages", 11),
        ("verified_zero_bytes", rounded_length),
        ("verified_snapshot_bytes", 6 * page),
        ("verified_source_bytes", file.len() as u64),
        ("source_fnv64", linux_loader_entry_artifact::fnv64(file)),
        ("invalidations", 2),
        ("attempts", 7),
        ("rejections", 6),
        ("completion_rejections", 3),
    ];
    let flags = [
        "committed",
        "whole_tree_verified",
        "source_bytes_preserved",
        "immutable_bytes_preserved",
        "snapshot_preserved",
        "scratch_cleared",
        "terminal_release",
    ];
    let fields = numbers
        .iter()
        .map(|(field, _)| *field)
        .chain(flags)
        .chain([
            "write_epoch",
            "epoch",
            "caller_root",
            "candidate_root",
            "fresh_physical_base",
            "snapshot_physical_base",
            "original_before_fnv64",
            "original_destination_fnv64",
            "terminal_original_destination_fnv64",
            "write_correlation_hex",
            "correlation_hex",
            "addresses_hex",
            "displaced_paths_hex",
            "paths_ready_hex",
            "paths_terminal_hex",
            "frame_before_hex",
            "frame_after_hex",
        ])
        .collect::<Vec<_>>();
    require_control_header(record, event, &fields)?;
    for (field, expected) in numbers {
        require_number(record, event, field, expected)?;
    }
    for field in flags {
        require_bool(record, event, field, true)?;
    }
    check(
        matches!(
            (flow.raw_calls(), flow.replies.len()),
            (16, 15) | (17, 16) | (18, 17) | (19, 18) | (20, 19)
        ),
        "anonymous lifetime lacks the unanswered post-return request",
    )?;
    verify_return(&flow.boundaries[14], mapping_boundary(flow)?, file)?;
    for field in ["caller_root", "candidate_root", "source_fnv64"] {
        require_number(
            record,
            event,
            field,
            required_number(writable, write::event, field)?,
        )?;
    }
    let write_epoch = required_number(writable, write::event, "epoch")?;
    require_number(record, event, "write_epoch", write_epoch)?;
    check(
        required_number(record, event, "epoch")? > write_epoch,
        "anonymous epoch is not newer than the retained writable mutation",
    )?;
    require_number(
        record,
        event,
        "original_destination_fnv64",
        required_number(record, event, "original_before_fnv64")?,
    )?;
    require_number(
        record,
        event,
        "terminal_original_destination_fnv64",
        required_number(writable, write::event, "terminal_destination_fnv64")?,
    )?;
    let prior = words::<4>(writable, write::event, "correlation_hex")?;
    let current = words::<4>(record, event, "correlation_hex")?;
    let reply = &flow.replies[14];
    check(
        words::<4>(record, event, "write_correlation_hex")? == prior
            && words::<4>(reply, events[10], "correlation_hex")? == current
            && current[..2] == prior[..2]
            && current[2] > prior[3]
            && current[2].checked_add(1) == Some(current[3]),
        "anonymous reply correlation is forged, stale or unrelated to the actual reply",
    )?;
    let before = words::<22>(record, event, "frame_before_hex")?;
    let after = words::<22>(record, event, "frame_after_hex")?;
    check(
        before == reply_frame(reply, "frame_before_hex")?
            && after == reply_frame(reply, "frame_after_hex")?
            && before[1..] == after[1..]
            && after[0] == zero_base,
        "anonymous owner evidence differs from the actual RAX-only sealed reply",
    )?;
    verify_paths(
        record,
        writable,
        required_number(record, event, "fresh_physical_base")?,
        required_number(record, event, "snapshot_physical_base")?,
        file.len() as u64,
    )
}
