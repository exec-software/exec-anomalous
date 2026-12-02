//! Descriptor closure while the published Linux mappings remain owned.

use super::*;
use anomalous_veil_protocol::loader_anonymous_policy::{
    anonymous_mapping, anonymous_mapping_permissions,
};
use anomalous_veil_protocol::{invocation, request_size};
use zero::words;

pub(super) const event: &str = "kernel.linux_loader_entry_test.close";
const sequence: u64 = 16;
const next_sequence: u64 = sequence + 1;
const syscall: u64 = 3;
const descriptor: u64 = 3;

pub(super) fn verify_return(boundary: &structured_record) -> Result<(), String> {
    require_number(boundary, events[9], "sequence", sequence)?;
    require_number(boundary, events[9], "number", syscall)?;
    require_number(boundary, events[9], "arg0", descriptor)?;
    require_number(boundary, events[9], "result_bits", 0)?;
    require_bool(boundary, events[9], "returned_to_caller", true)
}

fn verify_pending_anonymous(boundary: &structured_record, acknowledged: u64) -> Result<(), String> {
    let boundary_event = events[9];
    require_bool(boundary, boundary_event, "returned_to_caller", false)?;
    let mut arguments = [0; 6];
    for (index, argument) in arguments.iter_mut().enumerate() {
        *argument = required_number(boundary, boundary_event, &format!("arg{index}"))?;
    }
    let request = invocation::new(
        required_number(boundary, boundary_event, "sequence")?,
        required_number(boundary, boundary_event, "number")?,
        arguments,
    )
    .map_err(|_| "invalid pending anonymous mapping invocation")?;
    let intent = anonymous_mapping(request, acknowledged)
        .ok_or("pending request differs from the pinned anonymous mmap")?;
    check(
        intent.sequence() == next_sequence
            && intent.byte_length() == 8192
            && intent.permissions() == anonymous_mapping_permissions::user_read_write_no_execute,
        "pending anonymous mmap intent is not two user RW/NX pages",
    )
}

fn follows(previous: [u64; 4], next: [u64; 4]) -> bool {
    previous[..2] == next[..2] && next[2] > previous[3] && next[2].checked_add(1) == Some(next[3])
}

fn preserved_paths(ready: [u64; 24], before: [u64; 24], terminal: [u64; 24]) -> Result<(), String> {
    for (index, ((ready, before), terminal)) in
        ready.into_iter().zip(before).zip(terminal).enumerate()
    {
        // All entries may gain Accessed. Only the five writable leaves may
        // gain Dirty. The first sampled leaf is retained RX.
        let runtime_bits = (1 << 5)
            | if index > 3 && index % 4 == 3 {
                1 << 6
            } else {
                0
            };
        check(
            ready & !runtime_bits == before & !runtime_bits
                && before & !runtime_bits == terminal & !runtime_bits
                && ready & before & runtime_bits == ready & runtime_bits
                && before & terminal & runtime_bits == before & runtime_bits,
            "close disturbed the published paths or lost an Accessed or Dirty witness",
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
        ("completion_rejections", 1),
    ];
    let inherited = [
        ("zero_epoch", "epoch"),
        ("caller_root", "caller_root"),
        ("candidate_root", "candidate_root"),
        ("source_fnv64", "source_fnv64"),
        (
            "terminal_destination_fnv64",
            "terminal_original_destination_fnv64",
        ),
    ];
    let flags = [
        "committed",
        "rejection_preserved",
        "whole_tree_verified",
        "source_bytes_preserved",
        "scratch_cleared",
        "terminal_release",
    ];
    let fields = numbers
        .into_iter()
        .map(|(field, _)| field)
        .chain(inherited.map(|(field, _)| field))
        .chain(flags)
        .chain([
            "destination_before_reply_fnv64",
            "zero_correlation_hex",
            "correlation_hex",
            "next_correlation_hex",
            "request_hex",
            "service_before_hex",
            "paths_before_hex",
            "frame_before_hex",
            "frame_after_hex",
        ])
        .collect::<Vec<_>>();
    require_control_header(record, event, &fields)?;
    for (field, expected) in numbers {
        require_number(record, event, field, expected)?;
    }
    for (field, prior_field) in inherited {
        require_number(
            record,
            event,
            field,
            required_number(anonymous, zero::event, prior_field)?,
        )?;
    }
    for field in flags {
        require_bool(record, event, field, true)?;
    }
    // The caller can change private RW bytes after either successful return.
    required_number(record, event, "destination_before_reply_fnv64")?;
    check(
        flow.raw_calls() == next_sequence && flow.replies.len() == sequence as usize,
        "close lacks an exact reply and one pending request",
    )?;
    let boundary = &flow.boundaries[sequence as usize - 1];
    let reply = &flow.replies[sequence as usize - 1];
    verify_pending_anonymous(
        &flow.boundaries[next_sequence as usize - 1],
        required_number(reply, events[10], "sequence")?,
    )?;
    let request = decode_hex(record, event, "request_hex", request_size)?;
    let request = invocation::decode(&request).map_err(|_| "invalid close request packet")?;
    require_number(boundary, events[9], "sequence", request.sequence())?;
    require_number(boundary, events[9], "number", request.number())?;
    for (index, value) in request.arguments().into_iter().enumerate() {
        require_number(boundary, events[9], &format!("arg{index}"), value)?;
    }
    check(
        words::<10>(record, event, "service_before_hex")?
            == [
                u64::from_le_bytes(*b"ANFSPR01"),
                12,
                sequence,
                sequence - 1,
                10,
                1,
                descriptor,
                1,
                flow.read_length as u64,
                0,
            ],
        "close did not begin with the original live descriptor and file watermark",
    )?;
    let prior = words::<4>(anonymous, zero::event, "correlation_hex")?;
    let current = words::<4>(record, event, "correlation_hex")?;
    let next = words::<4>(record, event, "next_correlation_hex")?;
    check(
        words::<4>(record, event, "zero_correlation_hex")? == prior
            && words::<4>(reply, events[10], "correlation_hex")? == current
            && follows(prior, current)
            && follows(current, next),
        "close or its pending successor lacks a fresh correlation for the same caller",
    )?;
    let before = words::<22>(record, event, "frame_before_hex")?;
    let after = words::<22>(record, event, "frame_after_hex")?;
    check(
        before == reply_frame(reply, "frame_before_hex")?
            && after == reply_frame(reply, "frame_after_hex")?
            && before[1..] == after[1..]
            && after[0] == 0,
        "close evidence differs from the actual RAX-only sealed reply",
    )?;
    preserved_paths(
        words::<24>(anonymous, zero::event, "paths_ready_hex")?,
        words::<24>(record, event, "paths_before_hex")?,
        words::<24>(anonymous, zero::event, "paths_terminal_hex")?,
    )
}
