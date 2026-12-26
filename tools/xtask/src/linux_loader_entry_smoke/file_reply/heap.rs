//! The libc allocator's fallback owns a new 1 MiB extent alongside libc
//! and the two anonymous thread pages. Its reply must name this exact owner.

use super::*;
use anomalous_veil_protocol::{loader_anonymous_policy::fallback_heap_mapping, request_size};
use zero::{physical_frame, words};

pub(super) const event: &str = "kernel.linux_loader_entry_test.heap";
const seq: u64 = libc_startup::heap;
pub(super) const length: u64 = 1 << 20;
const page: u64 = memory_frame_size;

fn verify_request(record: &structured_record, flow: &flow, scenario: u64) -> Result<(), String> {
    check(
        flow.pending_after(seq),
        "heap lacks a committed reply followed by a held request",
    )?;
    let request = boundary_invocation(&flow.boundaries[seq as usize - 1])?;
    let previous = &flow.replies[seq as usize - 2];
    let reply = &flow.replies[seq as usize - 1];
    let acknowledged = required_number(previous, events[10], "sequence")?;
    check(
        fallback_heap_mapping(request, acknowledged) == Some(libc_startup::heap_base)
            && decode_hex(record, event, "request_hex", request_size)? == request.encode(),
        "heap differs from the acknowledged mmap request",
    )?;
    check(
        words::<10>(record, event, "service_before_hex")?
            == [
                u64::from_le_bytes(*b"ANFSPR01"),
                scenario,
                seq,
                acknowledged,
                close::sequence,
                0,
                0,
                0,
                u64::MAX,
                0,
            ],
        "heap did not preserve the closed file service state",
    )?;
    // The command chain checks every returned reply against its scheduler
    // generation. Pin the next pair here even if fstat is still pending.
    check(
        words::<4>(record, event, "prior_correlation_hex")?
            == words::<4>(previous, events[10], "correlation_hex")?
            && words::<4>(record, event, "correlation_hex")?
                == words::<4>(reply, events[10], "correlation_hex")?
            && words::<4>(record, event, "next_correlation_hex")?
                == [flow.generation, 0, seq * 2 + 1, seq * 2 + 2],
        "heap lost the growth refusal, mmap or successor correlation",
    )
}

fn verify_backing(
    record: &structured_record,
    history: &executable_relro::history<'_>,
    executable: &structured_record,
    interpreter: &structured_record,
) -> Result<(), String> {
    let table = required_number(record, event, "table_base")?;
    let data = required_number(record, event, "data_base")?;
    let caller = required_number(history.anonymous, owned_rw::event, "caller_root")?;
    let primary = required_number(history.anonymous, owned_rw::event, "primary_root")?;
    require_number(record, event, "caller_root", caller)?;
    require_number(record, event, "primary_root", primary)?;
    require_number(record, event, "candidate_root", table)?;
    let main = words::<8>(executable, executable_relro::event, "paths_after_hex")?;
    let prior = words::<16>(interpreter, interpreter_relro::event, "paths_after_hex")?;
    let terminal = words::<16>(interpreter, interpreter_relro::event, "paths_terminal_hex")?;
    history.verify_backing(
        caller,
        physical_frame(main[3]),
        Some(physical_frame(prior[3])),
        &[(table, 4 * page), (data, length)],
    )?;
    // The first entry is shared with the interpreter. Hardware may have
    // set Accessed between its protection change and the heap publication.
    let ready = words::<8>(record, event, "ready_paths_hex")?;
    check(
        ready[0] & prior[0] == prior[0] && ready[0] & terminal[0] == ready[0],
        "heap lost the caller's shared table ancestry",
    )?;
    let paths = words::<8>(record, event, "terminal_paths_hex")?;
    check(
        paths[3] & 0x60 == 0x60,
        "caller reached stdout fstat without accessing and writing its first heap page",
    )?;
    owned_rw::verify_paths(record, event, length, ready[0], terminal[0])
}

pub(super) fn verify(
    record: &structured_record,
    history: &executable_relro::history<'_>,
    executable: &structured_record,
    interpreter: &structured_record,
    flow: &flow,
    plan: &[u64; plan_word_count],
    scenario: u64,
) -> Result<(), String> {
    let mut image = vec![0; length as usize];
    let initial = linux_loader_entry_artifact::fnv64(&image);
    let numbers = [
        ("sequence", seq),
        ("next_sequence", seq + 1),
        ("result_bits", libc_startup::heap_base),
        ("base", libc_startup::heap_base),
        ("byte_length", length),
        ("verified_zero_bytes", length),
        ("initial_fnv64", initial),
        ("added_data_frames", length / page),
        ("added_table_frames", 4),
        ("added_active_leases", 2),
        ("added_bound_leases", 2),
        ("parent_slot", libc_startup::heap_base >> 30),
        ("entry_before", 0),
        ("entry_after_detach", 0),
    ];
    let flags = [
        "committed",
        "whole_tree_verified",
        "translations_invalidated",
        "terminal_release",
        "guard_copy_rejected",
    ];
    let fields = numbers
        .into_iter()
        .map(|(field, _)| field)
        .chain(flags)
        .chain([
            "caller_root",
            "primary_root",
            "candidate_root",
            "table_base",
            "data_base",
            "installed_entry",
            "parent_terminal",
            "terminal_fnv64",
            "terminal_nonzero_bytes",
            "ready_paths_hex",
            "terminal_paths_hex",
            "seam_hex",
            "prior_correlation_hex",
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
    verify_request(record, flow, scenario)?;
    let count = required_number(record, event, "terminal_nonzero_bytes")?;
    let digest = required_number(record, event, "terminal_fnv64")?;
    let seam = decode_hex(record, event, "seam_hex", 8)?;
    let nonzero = seam.iter().filter(|byte| **byte != 0).count() as u64;
    check(
        count != 0 && digest != initial && (nonzero..=length - 8 + nonzero).contains(&count),
        "heap terminal byte evidence contradicts its sampled seam or extent",
    )?;
    // If all nonzero bytes lie at the sampled first page boundary,
    // the terminal digest is fully reproducible from this transcript.
    if count == nonzero {
        image[page as usize - 4..page as usize + 4].copy_from_slice(&seam);
        require_number(
            record,
            event,
            "terminal_fnv64",
            linux_loader_entry_artifact::fnv64(&image),
        )?;
    }
    owned_rw::verify_extent(flow, plan, libc_startup::heap_base)?;
    verify_backing(record, history, executable, interpreter)
}
