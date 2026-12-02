//! A fresh generic native completion preserves an already committed mapping.
//! Linux range policy is derived independently from boundary 13 here; no field
//! in the native owner evidence claims interpretation of mmap or its subrange.
use super::*;

pub(super) const event: &str = "kernel.linux_loader_entry_test.retained_reply";
const readonly_base: u64 = 0x1_001b_1000;
const readonly_offset: u64 = 0x1b1000;
const readonly_length: u64 = 0x4f000;

fn words<const N: usize>(record: &structured_record, field: &str) -> Result<[u64; N], String> {
    let bytes = decode_hex(record, event, field, N * 8)?;
    Ok(core::array::from_fn(|index| {
        u64::from_le_bytes(bytes[index * 8..index * 8 + 8].try_into().unwrap())
    }))
}

pub(super) fn verify_return(boundary: &structured_record, file: &[u8]) -> Result<(), String> {
    require_number(boundary, events[9], "sequence", 13)?;
    require_number(boundary, events[9], "number", 9)?;
    require_number(boundary, events[9], "result_bits", readonly_base)?;
    require_bool(boundary, events[9], "returned_to_caller", true)?;
    for (index, expected) in [readonly_base, readonly_length, 1, 0x812, 3, readonly_offset]
        .into_iter()
        .enumerate()
    {
        require_number(boundary, events[9], &format!("arg{index}"), expected)?;
    }
    check(
        file.len() as u64 >= readonly_offset + readonly_length,
        "read-only Linux policy exceeds the initialized retained source",
    )
}

pub(super) fn verify(
    record: &structured_record,
    execute_record: &structured_record,
    flow: &flow,
    file: &[u8],
) -> Result<(), String> {
    let numbers = [
        ("creation_sequence", 11),
        ("execute_sequence", 12),
        ("sequence", 13),
        ("result_bits", readonly_base),
        ("completion_rejections", 5),
        ("table_writes", 0),
        ("invalidations", 0),
    ];
    let flags = [
        "committed",
        "whole_tree_verified",
        "source_bytes_preserved",
        "permissions_unchanged",
        "scratch_cleared",
        "terminal_release",
    ];
    let mut fields = numbers
        .iter()
        .map(|(name, _)| *name)
        .chain([
            "epoch",
            "caller_root",
            "candidate_root",
            "verified_bytes",
            "source_fnv64",
            "destination_fnv64",
            "correlation_hex",
            "frame_before_hex",
            "frame_after_hex",
            "addresses_hex",
            "paths_before_hex",
            "paths_after_hex",
            "paths_terminal_hex",
        ])
        .chain(flags)
        .collect::<Vec<_>>();
    if flow.raw_calls() >= 15 {
        fields.push("terminal_destination_fnv64");
        required_number(record, event, "terminal_destination_fnv64")?;
    }
    require_control_header(record, event, &fields)?;
    for (field, expected) in numbers {
        require_number(record, event, field, expected)?;
    }
    for flag in flags {
        require_bool(record, event, flag, true)?;
    }
    check(
        matches!(
            (flow.raw_calls(), flow.replies.len()),
            (14, 13) | (15, 14) | (16, 15) | (17, 16) | (18, 17) | (19, 18) | (20, 19)
        ),
        "retained-reply lifetime lacks its sealed reply and one unreplied boundary",
    )?;
    verify_return(&flow.boundaries[12], file)?;
    let reply = &flow.replies[12];
    let before = words::<22>(record, "frame_before_hex")?;
    let after = words::<22>(record, "frame_after_hex")?;
    check(
        before == reply_frame(reply, "frame_before_hex")?
            && after == reply_frame(reply, "frame_after_hex")?
            && after[0] == readonly_base
            && before[1..] == after[1..],
        "retained owner evidence differs from the RAX-only sealed reply frames",
    )?;
    let previous = words::<4>(execute_record, "correlation_hex")?;
    let current = words::<4>(record, "correlation_hex")?;
    check(
        current == words::<4>(reply, "correlation_hex")?
            && current[0] != 0
            && current[0] == previous[0]
            && current[1] == 0
            && current[2].checked_add(1) == Some(current[3])
            && current[2] > previous[3],
        "retained reply correlation is forged, stale or detached from its sealed reply",
    )?;
    // The execute event is independently verified first. Link the complete
    // immutable source, retained owners and unchanged mutation epoch to it.
    for field in [
        "epoch",
        "caller_root",
        "candidate_root",
        "verified_bytes",
        "source_fnv64",
        "destination_fnv64",
    ] {
        require_number(
            record,
            event,
            field,
            required_number(execute_record, execute::event, field)?,
        )?;
    }
    check(
        words::<3>(record, "addresses_hex")? == words::<3>(execute_record, "addresses_hex")?,
        "retained reply witnesses differ from the committed execute mapping",
    )?;
    let caller = required_number(record, event, "caller_root")?;
    let candidate = required_number(record, event, "candidate_root")?;
    let ready = words::<12>(execute_record, "paths_ready_hex")?;
    let before = words::<12>(record, "paths_before_hex")?;
    let after = words::<12>(record, "paths_after_hex")?;
    let terminal = words::<12>(record, "paths_terminal_hex")?;
    execute::verify_paths(ready, before, caller, candidate)?;
    execute::verify_paths(before, after, caller, candidate)?;
    if flow.raw_calls() >= 15 {
        execute::verify_paths_after_write(after, terminal, caller, candidate)?;
    } else {
        execute::verify_paths(after, terminal, caller, candidate)?;
    }
    let execute_terminal = words::<12>(execute_record, "paths_terminal_hex")?;
    check(
        terminal
            .iter()
            .zip(execute_terminal)
            .all(|(left, right)| left & !(1 << 5) == right & !(1 << 5)),
        "retained terminal paths disagree with execute retirement evidence",
    )
}
