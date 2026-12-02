//! The staged FS effect is bound to the sealed reply and the live anonymous TCB.

use super::*;
use anomalous_veil_protocol::request_size;
use zero::words;

pub(super) const event: &str = "kernel.linux_loader_entry_test.tls";
pub(super) const sequence: u64 = 18;
pub(super) const next_sequence: u64 = sequence + 1;
pub(super) const fs_base: u64 = owned_rw::base + 0x1180;

fn verify_tcb(record: &structured_record, anonymous: &structured_record) -> Result<(), String> {
    owned_rw::verify_second_page(
        record,
        event,
        anonymous,
        (fs_base, 24),
        "tcb_physical_address",
        &["path_hex"],
    )?;
    let bytes = words::<3>(record, event, "tcb_hex")?;
    check(
        bytes[0] == fs_base && bytes[2] == fs_base,
        "TCB self-pointers do not name the exact FS base",
    )
}

pub(super) fn verify(
    record: &structured_record,
    anonymous: &structured_record,
    flow: &flow,
    scenario: u64,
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
    let raw = 12 + mapping_extensions(scenario);
    check(
        flow.raw_calls() == raw && flow.replies.len() as u64 == raw - 1,
        "FS update lacks an exact reply or subsequent invocation",
    )?;
    let boundary = &flow.boundaries[sequence as usize - 1];
    let reply = &flow.replies[sequence as usize - 1];
    let resumed = &flow.boundaries[next_sequence as usize - 1];
    let request = boundary_invocation(boundary)?;
    check(
        request.sequence() == sequence
            && request.number() == 158
            && request.arguments()[..2] == [0x1002, fs_base],
        "pending request differs from the pinned ARCH_SET_FS invocation",
    )?;
    require_number(boundary, events[9], "fs_base", 0)?;
    require_number(resumed, events[9], "fs_base", fs_base)?;
    require_bool(resumed, events[9], "returned_to_caller", scenario == 15)?;
    check(
        decode_hex(record, event, "request_hex", request_size)? == request.encode(),
        "FS staging packet differs from the actual captured request",
    )?;
    check(
        words::<10>(record, event, "service_before_hex")?
            == [
                u64::from_le_bytes(*b"ANFSPR01"),
                scenario,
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
