//! The real Linux writable reply follows the preserved creation/RX/RO chain.
//! Five physical samples supplement the owner's complete tree and byte checks;
//! they do not independently sample every leaf in the six-page RW interval.
//! The later RELRO observation checks the full six-page interval.
use super::*;

pub(super) const event: &str = "kernel.linux_loader_entry_test.write";
const mapping_base: u64 = 0x1_0000_0000;
const destination_offset: u64 = 0x200000;
const source_offset: u64 = 0x1ff000;
const write_base: u64 = mapping_base + destination_offset;
const write_length: u64 = 0x6000;
const write_end: u64 = write_base + write_length;

fn words<const N: usize>(record: &structured_record, field: &str) -> Result<[u64; N], String> {
    let bytes = decode_hex(record, event, field, N * 8)?;
    Ok(core::array::from_fn(|index| {
        u64::from_le_bytes(bytes[index * 8..index * 8 + 8].try_into().unwrap())
    }))
}

pub(super) fn verify_return(boundary: &structured_record, file: &[u8]) -> Result<(), String> {
    require_number(boundary, events[9], "sequence", 14)?;
    require_number(boundary, events[9], "number", 9)?;
    require_number(boundary, events[9], "result_bits", write_base)?;
    require_bool(boundary, events[9], "returned_to_caller", true)?;
    for (index, expected) in [write_base, write_length, 3, 0x812, 3, source_offset]
        .into_iter()
        .enumerate()
    {
        require_number(boundary, events[9], &format!("arg{index}"), expected)?;
    }
    check(
        file.len() as u64 > write_end - mapping_base
            && file.len() as u64 >= source_offset + write_length,
        "writable Linux reply lacks the initialized source span, destination span or RO upper neighbour",
    )
}

fn physical(address: u64) -> bool {
    address != 0 && address < memory_address_limit && address.is_multiple_of(memory_frame_size)
}

fn verify_paths(
    record: &structured_record,
    execute_record: &structured_record,
    caller: u64,
    candidate: u64,
    zero_replaced_tail: bool,
    readonly_prefix: bool,
) -> Result<(), String> {
    const accessed: u64 = 1 << 5;
    const dirty: u64 = 1 << 6;
    const nx: u64 = 1 << 63;
    const address_mask: u64 = 0x000f_ffff_ffff_f000;
    let addresses = [
        mapping_base,
        mapping_base + 0x28000,
        write_base,
        write_end - 4096,
        write_end,
    ];
    check(
        words::<5>(record, "addresses_hex")? == addresses,
        "writable samples do not identify the retained RO/RX and exact RW endpoints",
    )?;
    let ready = words::<20>(record, "paths_ready_hex")?;
    let terminal = words::<20>(record, "paths_terminal_hex")?;
    let execute = words::<12>(execute_record, "paths_ready_hex")?;
    let execute_terminal = words::<12>(execute_record, "paths_terminal_hex")?;
    let mut frames = vec![caller, candidate];
    for page in 0..5 {
        for level in 0..4 {
            let index = page * 4 + level;
            let writable_leaf = level == 3 && matches!(page, 2 | 3);
            let expected = (1 << 9)
                | if level < 3 {
                    7
                } else if page == 1 {
                    5
                } else {
                    nx | if writable_leaf { 7 } else { 5 }
                };
            let address = ready[index] & address_mask;
            check(
                physical(address),
                "writable path has an invalid physical frame",
            )?;
            check(
                ready[index] & !address_mask & !accessed == expected,
                "writable ready path has wrong permission, owner or premature Dirty bits",
            )?;
            let allowed = accessed | if writable_leaf { dirty } else { 0 };
            if zero_replaced_tail && page == 4 && level == 3 {
                // The anonymous event binds this leaf to its fresh DATA owner.
                check(
                    physical(terminal[index] & address_mask)
                        && terminal[index] & !address_mask & !(accessed | dirty) == nx | 0x207,
                    "replaced writable terminal neighbour lacks RW/NX backing",
                )?;
            } else {
                // Only the first of the two sampled RW endpoints is in RELRO.
                let reduced = if readonly_prefix && page == 2 && level == 3 {
                    2
                } else {
                    0
                };
                check(
                    terminal[index] & !allowed == ready[index] & !allowed & !reduced
                        && (zero_replaced_tail && level == 1
                            || terminal[index] & ready[index] & accessed
                                == ready[index] & accessed),
                    "writable terminal path changed beyond admitted RW Dirty and Accessed",
                )?;
            }
            if level < 2 || (level == 2 && page < 2) {
                check(
                    ready[index] == ready[level] && terminal[index] == terminal[level],
                    "writable samples disagree on shared lower-source table ancestry",
                )?;
            } else if level == 2 {
                check(
                    ready[index] == ready[10] && terminal[index] == terminal[10],
                    "writable samples disagree on the second source leaf table",
                )?;
            }
            if page == 0 || level == 3 || (page == 2 && level == 2) {
                frames.push(address);
            }
        }
        check(
            (ready[3] & address_mask).checked_add(addresses[page] - mapping_base)
                == Some(ready[page * 4 + 3] & address_mask),
            "writable leaf samples do not preserve the actual source allocation offsets",
        )?;
    }
    // The RX sample is the same actual leaf and ancestry already inspected at
    // sequence 12 and preserved at sequence 13. Republishing the canonical
    // PDPT edge can reset Accessed at depth 1; all other Accessed is monotonic.
    for level in 0..4 {
        check(
            ready[4 + level] & !accessed == execute[4 + level] & !accessed
                && (level == 1
                    || ready[4 + level] & execute[4 + level] & accessed
                        == execute[4 + level] & accessed)
                && terminal[4 + level] & !accessed == execute_terminal[4 + level] & !accessed,
            "writable observation is detached from the retained RX path",
        )?;
    }
    frames.sort_unstable();
    check(
        frames.windows(2).all(|pair| pair[0] != pair[1]),
        "writable roots, tables and sampled data frames alias",
    )
}

pub(super) fn verify(
    record: &structured_record,
    execute_record: &structured_record,
    readonly_record: &structured_record,
    flow: &flow,
    file: &[u8],
) -> Result<(), String> {
    let zero_replaced_tail = flow.raw_calls() >= 16;
    let numbers = [
        ("creation_sequence", 11),
        ("execute_sequence", 12),
        ("readonly_sequence", 13),
        ("sequence", 14),
        ("next_sequence", 15),
        ("base", write_base),
        ("byte_length", write_length),
        ("source_offset", source_offset),
        ("destination_offset", destination_offset),
        ("initialized_bytes", write_length),
        ("confirmed_pages", 6),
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
        "zero_slack_preserved",
        "source_independent",
        "scratch_cleared",
        "terminal_release",
    ];
    let fields = numbers
        .iter()
        .map(|(name, _)| *name)
        .chain([
            "execute_epoch",
            "epoch",
            "caller_root",
            "candidate_root",
            "verified_bytes",
            "ready_immutable_bytes",
            "ready_mutable_bytes",
            "immutable_bytes",
            "mutable_bytes",
            "source_fnv64",
            "destination_fnv64",
            "initialized_source_fnv64",
            "initialized_destination_fnv64",
            "terminal_destination_fnv64",
            "creation_correlation_hex",
            "execute_correlation_hex",
            "readonly_correlation_hex",
            "correlation_hex",
            "addresses_hex",
            "paths_ready_hex",
            "paths_terminal_hex",
            "frame_before_hex",
            "frame_after_hex",
        ])
        .chain(flags)
        .collect::<Vec<_>>();
    require_control_header(record, event, &fields)?;
    for (field, expected) in numbers {
        require_number(record, event, field, expected)?;
    }
    for field in flags {
        require_bool(record, event, field, true)?;
    }
    check(
        flow.pending_after(14),
        "writable lifetime lacks actual replies followed by an opaque unreplied boundary",
    )?;
    verify_mapping_return(mapping_boundary(flow)?)?;
    execute::verify_return(&flow.boundaries[11])?;
    retained_reply::verify_return(&flow.boundaries[12], file)?;
    verify_return(&flow.boundaries[13], file)?;
    let reply = &flow.replies[13];
    let before = words::<22>(record, "frame_before_hex")?;
    let after = words::<22>(record, "frame_after_hex")?;
    verify_frame_boundary(&before, &flow.boundaries[13])?;
    check(
        before == reply_frame(reply, "frame_before_hex")?
            && after == reply_frame(reply, "frame_after_hex")?
            && after[0] == write_base
            && before[1..] == after[1..],
        "writable owner evidence differs from the complete RAX-only sealed caller reply",
    )?;
    let creation = words::<4>(record, "creation_correlation_hex")?;
    let execute = words::<4>(record, "execute_correlation_hex")?;
    let readonly = words::<4>(record, "readonly_correlation_hex")?;
    let current = words::<4>(record, "correlation_hex")?;
    check(
        creation == words::<4>(execute_record, "creation_correlation_hex")?
            && execute == words::<4>(execute_record, "correlation_hex")?
            && readonly == words::<4>(readonly_record, "correlation_hex")?
            && current == words::<4>(reply, "correlation_hex")?
            && [creation, execute, readonly, current]
                .iter()
                .zip(&flow.replies[10..14])
                .all(|(correlation, reply)| {
                    words::<4>(reply, "correlation_hex").ok() == Some(*correlation)
                }),
        "writable correlation chain differs from actual creation, RX, RO or sealed write reply",
    )?;
    let mut previous_end = 0;
    for correlation in [creation, execute, readonly, current] {
        check(
            correlation[0] != 0
                && correlation[0] == creation[0]
                && correlation[1] == 0
                && correlation[2] > previous_end
                && correlation[2].checked_add(1) == Some(correlation[3]),
            "writable correlation is stale, forged, wrapped or from another caller",
        )?;
        previous_end = correlation[3];
    }
    let execute_epoch = required_number(execute_record, execute::event, "epoch")?;
    require_number(record, event, "execute_epoch", execute_epoch)?;
    require_number(
        readonly_record,
        retained_reply::event,
        "epoch",
        execute_epoch,
    )?;
    check(
        execute_epoch != 0 && required_number(record, event, "epoch")? > execute_epoch,
        "writable mutation epoch is not newer than the retained RX and RO history",
    )?;
    let source_bytes = file.len() as u64;
    let hash = linux_loader_entry_artifact::fnv64(file);
    let source_span = &file[source_offset as usize..(source_offset + write_length) as usize];
    let initialized_hash = linux_loader_entry_artifact::fnv64(source_span);
    // Derive the complete pre-publication composition from immutable file bytes.
    // Copy from the independent source slice: the source and destination spans
    // overlap, so a forward copy from the changing destination would be wrong.
    let mut ready_destination = file.to_vec();
    ready_destination[destination_offset as usize..(destination_offset + write_length) as usize]
        .copy_from_slice(source_span);
    let ready_hash = linux_loader_entry_artifact::fnv64(&ready_destination);
    for (field, expected) in [
        ("verified_bytes", source_bytes),
        ("ready_immutable_bytes", source_bytes),
        ("ready_mutable_bytes", 0),
        ("immutable_bytes", source_bytes - write_length),
        ("mutable_bytes", write_length),
        ("source_fnv64", hash),
        ("destination_fnv64", ready_hash),
        ("initialized_source_fnv64", initialized_hash),
        ("initialized_destination_fnv64", initialized_hash),
    ] {
        require_number(record, event, field, expected)?;
    }
    // The admitted private interval may or may not have been stored into before
    // actual boundary 15. Its final hash is observed, never predicted or required
    // to differ. The source and every byte outside RW remain exact above.
    let terminal_hash = required_number(record, event, "terminal_destination_fnv64")?;
    for (prior, prior_event) in [
        (execute_record, execute::event),
        (readonly_record, retained_reply::event),
    ] {
        require_number(
            prior,
            prior_event,
            "terminal_destination_fnv64",
            terminal_hash,
        )?;
        require_number(prior, prior_event, "source_fnv64", hash)?;
        require_number(prior, prior_event, "verified_bytes", source_bytes)?;
    }
    let caller = required_number(record, event, "caller_root")?;
    let candidate = required_number(record, event, "candidate_root")?;
    check(
        physical(caller) && physical(candidate) && caller != candidate,
        "writable roots do not identify separate retained owners",
    )?;
    for (prior, prior_event) in [
        (execute_record, execute::event),
        (readonly_record, retained_reply::event),
    ] {
        require_number(prior, prior_event, "caller_root", caller)?;
        require_number(prior, prior_event, "candidate_root", candidate)?;
    }
    verify_paths(
        record,
        execute_record,
        caller,
        candidate,
        zero_replaced_tail,
        flow.raw_calls() > relro::sequence,
    )
}
