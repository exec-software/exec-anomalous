//! Additional evidence for the ninth lifetime's sealed Linux execute reply.
//! The next boundary remains opaque; an interpreter syscall proves resumption,
//! while an RX syscall additionally needs exact immutable libc instruction bytes.
use super::*;

pub(super) const event: &str = "kernel.linux_loader_entry_test.execute";
const mapping_base: u64 = 0x1_0000_0000;
const execute_base: u64 = mapping_base + 0x28000;
// Observed PT_LOAD length for the retained Ubuntu 2.39-0ubuntu8.9 libc.
const execute_length: u64 = 0x189000;
const execute_end: u64 = execute_base + execute_length;

fn words<const N: usize>(record: &structured_record, field: &str) -> Result<[u64; N], String> {
    let bytes = decode_hex(record, event, field, N * 8)?;
    Ok(core::array::from_fn(|index| {
        u64::from_le_bytes(bytes[index * 8..index * 8 + 8].try_into().unwrap())
    }))
}

pub(super) fn verify_return(boundary: &structured_record) -> Result<(), String> {
    require_number(boundary, events[9], "sequence", 12)?;
    require_number(boundary, events[9], "number", 9)?;
    require_number(boundary, events[9], "result_bits", execute_base)?;
    require_bool(boundary, events[9], "returned_to_caller", true)?;
    for (index, expected) in [execute_base, execute_length, 5, 0x812, 3, 0x28000]
        .into_iter()
        .enumerate()
    {
        require_number(boundary, events[9], &format!("arg{index}"), expected)?;
    }
    Ok(())
}

pub(super) fn verify_boundary(
    record: &structured_record,
    plan: &[u64; plan_word_count],
    source: &[u8],
    file: &[u8],
) -> Result<(), String> {
    let instruction = required_number(record, events[9], "syscall_instruction")?;
    if (plan[72]..plan[73]).contains(&instruction) {
        return verify_boundary_hardware(record, plan, source);
    }
    // This alternative is used only after the execute reply in scenarios 8/9/10.
    // Its execute event and sealed reply are mandatory in the exact transcript.
    let returned = required_number(record, events[9], "instruction_pointer")?;
    let stack = required_number(record, events[9], "stack_pointer")?;
    let flags = required_number(record, events[9], "r11")?;
    check(
        instruction.checked_add(2) == Some(returned)
            && returned == required_number(record, events[9], "rcx")?
            && instruction >= execute_base
            && returned < execute_end
            && (stack_start..stack_end).contains(&stack)
            && flags & 0x202 == 0x202
            && flags & !0x0025_0fd7 == 0,
        "post-execute SYSCALL escaped its initialized committed RX extent or hardware frame",
    )?;
    let offset = usize::try_from(instruction - mapping_base)
        .map_err(|_| "post-execute instruction offset does not fit host")?;
    check(
        file.get(
            offset
                ..offset
                    .checked_add(2)
                    .ok_or("libc instruction extent overflow")?,
        ) == Some(&[0x0f, 0x05]),
        "post-execute instruction is not 0f05 in the immutable libc source",
    )
}

fn physical(address: u64) -> bool {
    address != 0 && address < memory_address_limit && address.is_multiple_of(memory_frame_size)
}

pub(super) fn verify_paths(
    ready: [u64; 12],
    terminal: [u64; 12],
    caller: u64,
    candidate: u64,
) -> Result<(), String> {
    verify_paths_inner(ready, terminal, caller, candidate, false)
}

// Writable replacement republishes the one actual PDPT edge with a canonical
// directory entry. That store may clear Accessed at depth 1. No other old
// hardware observation or permission gains an exception, and no old lifetime
// uses this comparison.
pub(super) fn verify_paths_after_write(
    ready: [u64; 12],
    terminal: [u64; 12],
    caller: u64,
    candidate: u64,
) -> Result<(), String> {
    verify_paths_inner(ready, terminal, caller, candidate, true)
}

fn verify_paths_inner(
    ready: [u64; 12],
    terminal: [u64; 12],
    caller: u64,
    candidate: u64,
    republished_parent: bool,
) -> Result<(), String> {
    const accessed: u64 = 1 << 5;
    const nx: u64 = 1 << 63;
    const address_mask: u64 = 0x000f_ffff_ffff_f000;
    let mut frames = vec![caller, candidate];
    for page in 0..3 {
        for level in 0..4 {
            let index = page * 4 + level;
            let expected = (1 << 9)
                | if level < 3 {
                    7
                } else {
                    5 | if page == 1 { 0 } else { nx }
                };
            let address = ready[index] & address_mask;
            check(
                physical(address),
                "execute path has an invalid physical frame",
            )?;
            check(
                ready[index] & !address_mask & !accessed == expected,
                "execute path has incorrect permissions or owner flags",
            )?;
            check(
                terminal[index] & !accessed == ready[index] & !accessed
                    && ((republished_parent && level == 1)
                        || terminal[index] & ready[index] & accessed == ready[index] & accessed),
                "execute path changed beyond monotonic hardware Accessed",
            )?;
            if level < 3 {
                check(
                    ready[index] == ready[level] && terminal[index] == terminal[level],
                    "execute witnesses do not share the expected table ancestry",
                )?;
            }
            if page == 0 || level == 3 {
                frames.push(address);
            }
        }
    }
    check(
        (ready[7] & address_mask) == (ready[3] & address_mask) + 4096
            && (ready[11] & address_mask) == (ready[7] & address_mask) + execute_length,
        "execute neighbours do not bound the contiguous RX source pages",
    )?;
    frames.sort_unstable();
    check(
        frames.windows(2).all(|pair| pair[0] != pair[1]),
        "execute roots, tables and sampled leaf frames alias",
    )
}

pub(super) fn verify(record: &structured_record, flow: &flow, file: &[u8]) -> Result<(), String> {
    let numbers = [
        ("creation_sequence", 11),
        ("sequence", 12),
        ("base", execute_base),
        ("byte_length", execute_length),
        ("source_offset", 0x28000),
        ("confirmed_pages", execute_length / memory_frame_size),
        ("invalidations", 2),
        ("attempts", 7),
        ("rejections", 6),
        ("resume_rejections", 1),
    ];
    let flags = [
        "committed",
        "whole_tree_verified",
        "source_bytes_preserved",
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
            "creation_correlation_hex",
            "correlation_hex",
            "addresses_hex",
            "paths_ready_hex",
            "paths_terminal_hex",
            "creation_frame_hex",
            "frame_before_hex",
            "frame_after_hex",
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
        required_number(record, event, "epoch")? != 0,
        "execute epoch is empty",
    )?;
    check(
        matches!(
            (flow.raw_calls(), flow.replies.len()),
            (13, 12) | (14, 13) | (15, 14) | (16, 15) | (17, 16) | (18, 17) | (19, 18) | (20, 19)
        ),
        "execute lifetime lacks its sealed reply and later unreplied boundary",
    )?;
    verify_mapping_return(mapping_boundary(flow)?)?;
    verify_return(&flow.boundaries[11])?;
    let creation = &flow.replies[10];
    let reply = &flow.replies[11];
    check(
        words::<22>(record, "creation_frame_hex")? == reply_frame(creation, "frame_before_hex")?
            && words::<22>(record, "frame_before_hex")? == reply_frame(reply, "frame_before_hex")?
            && words::<22>(record, "frame_after_hex")? == reply_frame(reply, "frame_after_hex")?,
        "execute owner evidence differs from the complete sealed reply frames",
    )?;
    let original = words::<4>(record, "creation_correlation_hex")?;
    let current = words::<4>(record, "correlation_hex")?;
    check(
        original == words::<4>(creation, "correlation_hex")?
            && current == words::<4>(reply, "correlation_hex")?
            && original[0] != 0
            && original[0] == current[0]
            && original[1] == 0
            && current[1] == 0
            && original[2].checked_add(1) == Some(original[3])
            && current[2].checked_add(1) == Some(current[3])
            && current[2] > original[3],
        "execute correlation is forged, stale or detached from its sealed replies",
    )?;
    let creation_length = required_number(mapping_boundary(flow)?, events[9], "arg1")?;
    let source_bytes = (file.len() as u64).min((creation_length + 4095) & !4095);
    check(
        source_bytes > execute_end - mapping_base,
        "execute mapping lacks initialized RX bytes and a present upper neighbour",
    )?;
    let hash = linux_loader_entry_artifact::fnv64(&file[..source_bytes as usize]);
    for (field, expected) in [
        ("verified_bytes", source_bytes),
        ("source_fnv64", hash),
        ("destination_fnv64", hash),
    ] {
        require_number(record, event, field, expected)?;
    }
    let caller = required_number(record, event, "caller_root")?;
    let candidate = required_number(record, event, "candidate_root")?;
    check(
        physical(caller) && physical(candidate) && caller != candidate,
        "execute roots do not identify separate retained physical owners",
    )?;
    check(
        words::<3>(record, "addresses_hex")? == [execute_base - 4096, execute_base, execute_end],
        "execute witnesses identify the wrong RX boundary pages",
    )?;
    let verify_terminal = if flow.raw_calls() >= 15 {
        verify_paths_after_write
    } else {
        verify_paths
    };
    verify_terminal(
        words::<12>(record, "paths_ready_hex")?,
        words::<12>(record, "paths_terminal_hex")?,
        caller,
        candidate,
    )
}
