//! A sealed TID registration in caller-owned storage through supervisor retirement.

use super::*;
use anomalous_veil_protocol::loader_tid_policy::set_tid_address;
use anomalous_veil_protocol::request_size;
use zero::words;

pub(super) const event: &str = "kernel.linux_loader_entry_test.tid";
pub(super) const sequence: u64 = 19;
pub(super) const value: u64 = 1;
pub(super) const address: u64 = tls::fs_base + 0x2d0;
const next_sequence: u64 = sequence + 1;
const word_bytes: u64 = u32::BITS as u64 / 8;

pub(super) fn verify(
    record: &structured_record,
    fs: &structured_record,
    anonymous: &structured_record,
    flow: &flow,
) -> Result<(), String> {
    let numbers = [
        ("sequence", sequence),
        ("next_sequence", next_sequence),
        ("tid", value),
        ("address", address),
        ("fs_base", tls::fs_base),
        ("stage_attempts", 3),
        ("stage_rejections", 2),
        ("completion_rejections", 2),
    ];
    let flags = [
        "committed",
        "request_memory_preserved",
        "rejection_preserved",
        "registration_retired",
        "private_mapping_released",
        "supervised_retirement",
    ];
    let fields = numbers
        .into_iter()
        .map(|(field, _)| field)
        .chain(flags)
        .chain([
            "anonymous_base",
            "anonymous_candidate_root",
            "caller_root",
            "physical_address",
            "word_before",
            "word_at_commit",
            "word_at_retirement",
            "path_hex",
            "retirement_path_hex",
            "fs_correlation_hex",
            "correlation_hex",
            "next_correlation_hex",
            "request_hex",
            "service_before_hex",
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
        flow.raw_calls() == next_sequence && flow.replies.len() as u64 == sequence,
        "TID registration lacks an exact reply and a subsequent pending invocation",
    )?;
    let boundary = &flow.boundaries[sequence as usize - 1];
    let reply = &flow.replies[sequence as usize - 1];
    let pending = &flow.boundaries[next_sequence as usize - 1];
    let request = boundary_invocation(boundary)?;
    let acknowledged = required_number(fs, tls::event, "sequence")?;
    check(
        set_tid_address(request, acknowledged) == Some(address)
            && address.is_multiple_of(word_bytes),
        "pending request differs from the pinned set_tid_address invocation",
    )?;
    require_number(boundary, events[9], "fs_base", tls::fs_base)?;
    require_number(pending, events[9], "fs_base", tls::fs_base)?;
    require_bool(pending, events[9], "returned_to_caller", false)?;
    check(
        decode_hex(record, event, "request_hex", request_size)? == request.encode(),
        "TID staging packet differs from the actual captured request",
    )?;
    check(
        words::<10>(record, event, "service_before_hex")?
            == [
                u64::from_le_bytes(*b"ANFSPR01"),
                15,
                sequence,
                acknowledged,
                close::sequence,
                0,
                0,
                0,
                u64::MAX,
                0,
            ],
        "TID staging did not preserve the closed file service state",
    )?;
    let previous = words::<4>(fs, tls::event, "correlation_hex")?;
    let current = words::<4>(record, event, "correlation_hex")?;
    let next = words::<4>(record, event, "next_correlation_hex")?;
    check(
        words::<4>(record, event, "fs_correlation_hex")? == previous
            && words::<4>(fs, tls::event, "next_correlation_hex")? == current
            && words::<4>(reply, events[10], "correlation_hex")? == current
            && close::follows(previous, current)
            && close::follows(current, next),
        "TID reply or pending successor lacks an exact fresh correlation",
    )?;
    let before = required_number(record, event, "word_before")?;
    let terminal = required_number(record, event, "word_at_retirement")?;
    check(
        u32::try_from(before).is_ok() && u32::try_from(terminal).is_ok(),
        "registered address did not yield a complete 32-bit caller word",
    )?;
    require_number(record, event, "word_at_commit", before)?;
    owned_rw::verify_second_page(
        record,
        event,
        anonymous,
        (address, word_bytes),
        "physical_address",
        &["path_hex", "retirement_path_hex"],
    )
}
