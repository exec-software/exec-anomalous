//! The staged FS effect is bound to the sealed reply and the live anonymous TCB.

use super::*;
use anomalous_veil_protocol::request_size;
use zero::words;

pub(super) const event: &str = "kernel.linux_loader_entry_test.tls";
pub(super) const sequence: u64 = 18;
pub(super) const next_sequence: u64 = sequence + 1;
pub(super) const fs_base: u64 = owned_rw::base + 0x1180;
const accessed: u64 = 1 << 5;
const dirty: u64 = 1 << 6;

fn verify_tcb(record: &structured_record, anonymous: &structured_record) -> Result<(), String> {
    for (field, previous) in [
        ("anonymous_base", "base"),
        ("anonymous_candidate_root", "candidate_root"),
        ("caller_root", "caller_root"),
    ] {
        require_number(
            record,
            event,
            field,
            required_number(anonymous, owned_rw::event, previous)?,
        )?;
    }
    let mapping = required_number(anonymous, owned_rw::event, "base")?;
    let offset = fs_base
        .checked_sub(mapping)
        .filter(|&offset| offset >= memory_frame_size && offset + 24 <= owned_rw::byte_length)
        .ok_or("FS TCB escaped its independently owned second page")?;
    let data = required_number(anonymous, owned_rw::event, "data_base")?;
    require_number(
        record,
        event,
        "tcb_physical_address",
        data.checked_add(offset)
            .ok_or("FS TCB physical address overflow")?,
    )?;
    let bytes = words::<3>(record, event, "tcb_hex")?;
    check(
        bytes[0] == fs_base && bytes[2] == fs_base,
        "TCB self-pointers do not name the exact FS base",
    )?;
    let ready = words::<8>(anonymous, owned_rw::event, "ready_paths_hex")?;
    let terminal = words::<8>(anonymous, owned_rw::event, "terminal_paths_hex")?;
    let path = words::<4>(record, event, "path_hex")?;
    for (depth, ((&ready, path), &terminal)) in
        ready[4..].iter().zip(path).zip(&terminal[4..]).enumerate()
    {
        let runtime = accessed | if depth == 3 { dirty } else { 0 };
        check(
            ready & !runtime == path & !runtime
                && path & !runtime == terminal & !runtime
                && ready & runtime & !path == 0
                && path & runtime & !terminal == 0,
            "TCB path escaped the same admitted RW/NX page or lost an A/D witness",
        )?;
    }
    Ok(())
}

pub(super) fn verify(
    record: &structured_record,
    anonymous: &structured_record,
    flow: &flow,
) -> Result<(), String> {
    let numbers = [
        ("sequence", sequence),
        ("next_sequence", next_sequence),
        ("result_bits", 0),
        ("fs_before", 0),
        ("fs_after", fs_base),
        ("fs_observed", fs_base),
        ("retired_fs", fs_base),
        ("stage_attempts", 3),
        ("stage_rejections", 2),
        ("completion_rejections", 2),
    ];
    let flags = [
        "committed",
        "rejection_preserved",
        "peer_zero",
        "kernel_zero",
        "tls_cleared",
        "resources_restored",
    ];
    let fields = numbers
        .into_iter()
        .map(|(field, _)| field)
        .chain(flags)
        .chain([
            "anonymous_base",
            "anonymous_candidate_root",
            "caller_root",
            "tcb_physical_address",
            "tcb_hex",
            "path_hex",
            "anonymous_correlation_hex",
            "correlation_hex",
            "next_correlation_hex",
            "request_hex",
            "service_before_hex",
        ])
        .collect::<Vec<_>>();
    require_control_header(record, event, &fields)?;
    for (field, value) in numbers {
        require_number(record, event, field, value)?;
    }
    for field in flags {
        require_bool(record, event, field, true)?;
    }
    check(
        flow.raw_calls() == next_sequence && flow.replies.len() as u64 == sequence,
        "FS update lacks an exact reply and a subsequent pending invocation",
    )?;
    let boundary = &flow.boundaries[sequence as usize - 1];
    let reply = &flow.replies[sequence as usize - 1];
    let pending = &flow.boundaries[next_sequence as usize - 1];
    let request = boundary_invocation(boundary)?;
    check(
        request.sequence() == sequence
            && request.number() == 158
            && request.arguments()[..2] == [0x1002, fs_base],
        "pending request differs from the pinned ARCH_SET_FS invocation",
    )?;
    require_number(boundary, events[9], "fs_base", 0)?;
    require_number(pending, events[9], "fs_base", fs_base)?;
    require_bool(pending, events[9], "returned_to_caller", false)?;
    check(
        decode_hex(record, event, "request_hex", request_size)? == request.encode(),
        "FS staging packet differs from the actual captured request",
    )?;
    check(
        words::<10>(record, event, "service_before_hex")?
            == [
                u64::from_le_bytes(*b"ANFSPR01"),
                14,
                sequence,
                sequence - 1,
                close::sequence,
                0,
                0,
                0,
                u64::MAX,
                0,
            ],
        "FS staging did not preserve the closed file service state",
    )?;
    let previous = words::<4>(anonymous, owned_rw::event, "correlation_hex")?;
    let current = words::<4>(record, event, "correlation_hex")?;
    let next = words::<4>(record, event, "next_correlation_hex")?;
    check(
        words::<4>(record, event, "anonymous_correlation_hex")? == previous
            && words::<4>(anonymous, owned_rw::event, "next_correlation_hex")? == current
            && words::<4>(reply, events[10], "correlation_hex")? == current
            && close::follows(previous, current)
            && close::follows(current, next),
        "FS reply or pending successor lacks an exact fresh correlation",
    )?;
    verify_tcb(record, anonymous)
}
