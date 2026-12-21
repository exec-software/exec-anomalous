//! Independent two-page RW/NX owner published beside the retained libc tree.

use super::*;
use anomalous_veil_protocol::loader_anonymous_policy::{
    anonymous_mapping, anonymous_mapping_permissions, anonymous_mapping_sequence,
};
use anomalous_veil_protocol::request_size;
use zero::{physical_frame, verify_leases, words};

pub(super) const event: &str = "kernel.linux_loader_entry_test.anonymous";
pub(super) const base: u64 = 0x1_4000_0000;
const sequence: u64 = anonymous_mapping_sequence;
const next_sequence: u64 = sequence + 1;
const page: u64 = memory_frame_size;
pub(super) const byte_length: u64 = 2 * page;
const directory_bytes: u64 = 1 << 30;
const table_flags: u64 = 0x207;
const accessed: u64 = 1 << 5;
const dirty: u64 = 1 << 6;
const nx: u64 = 1 << 63;

pub(super) fn verify_intent(
    boundary: &structured_record,
    acknowledged: u64,
) -> Result<invocation, String> {
    let request = boundary_invocation(boundary)?;
    let intent = anonymous_mapping(request, acknowledged)
        .ok_or("pending request differs from the pinned anonymous mmap")?;
    check(
        intent.sequence() == sequence
            && intent.byte_length() == byte_length
            && intent.permissions() == anonymous_mapping_permissions::user_read_write_no_execute,
        "anonymous mmap intent is not two user RW/NX pages",
    )?;
    Ok(request)
}

pub(super) fn verify_extent(
    flow: &flow,
    plan: &[u64; plan_word_count],
    address: u64,
) -> Result<(), String> {
    let original = mapping_boundary(flow)?;
    let original_base = required_number(original, events[9], "result_bits")?;
    let original_pages = required_number(original, events[9], "arg1")?.div_ceil(page);
    let disjoint = |start: u64, pages: u64| {
        pages
            .checked_mul(page)
            .and_then(|length| start.checked_add(length))
            .is_some_and(|end| end <= address || start >= address + directory_bytes)
    };
    check(
        disjoint(original_base, original_pages)
            && plan[16..43]
                .chunks_exact(3)
                .all(|region| disjoint(region[0], region[1])),
        "anonymous directory slot overlaps an initial mapping or the retained reservation",
    )
}

fn verify_backing(
    record: &structured_record,
    closed: &structured_record,
    zero: &structured_record,
    writable: &structured_record,
    readonly_prefix: bool,
) -> Result<(), String> {
    let table = required_number(record, event, "table_base")?;
    let data = required_number(record, event, "data_base")?;
    let caller = required_number(zero, zero::event, "caller_root")?;
    let primary = required_number(zero, zero::event, "candidate_root")?;
    let source_bytes = required_number(zero, zero::event, "verified_source_bytes")?;
    let prior_write = words::<20>(writable, write::event, "paths_ready_hex")?;
    verify_leases(&[
        (caller, page),
        (primary, page),
        (physical_frame(prior_write[0]), page),
        (physical_frame(prior_write[1]), page),
        (physical_frame(prior_write[2]), page),
        (physical_frame(prior_write[10]), page),
        (
            physical_frame(prior_write[3]),
            source_bytes.div_ceil(page) * page,
        ),
        (
            required_number(zero, zero::event, "fresh_physical_base")?,
            required_number(zero, zero::event, "rounded_byte_length")?,
        ),
        (
            required_number(zero, zero::event, "snapshot_physical_base")?,
            6 * page,
        ),
        (table, 4 * page),
        (data, byte_length),
    ])?;
    // The primary's two leaf tables, directory, private PDPT and root occupy
    // a single arena. The private primary PDPT is absent from live path samples.
    verify_leases(&[(primary, 5 * page), (table, 4 * page), (data, byte_length)])?;
    require_number(record, event, "caller_root", caller)?;
    require_number(record, event, "primary_root", primary)?;
    require_number(record, event, "candidate_root", table)?;
    require_number(
        record,
        event,
        "prior_source_fnv64",
        required_number(zero, zero::event, "source_fnv64")?,
    )?;

    let prior_ready = words::<24>(record, event, "prior_paths_hex")?;
    let prior_terminal = words::<24>(zero, zero::event, "paths_terminal_hex")?;
    close::preserved_paths(
        words::<24>(closed, close::event, "paths_before_hex")?,
        prior_ready,
        prior_terminal,
        readonly_prefix,
    )?;
    verify_paths(
        record,
        event,
        byte_length,
        prior_ready[0],
        prior_terminal[0],
    )
}

// Both anonymous owners publish one private directory and one leaf table.
// Verify the first and last leaves against their independently checked leases.
pub(super) fn verify_paths(
    record: &structured_record,
    name: &str,
    length: u64,
    root_ready: u64,
    root_terminal: u64,
) -> Result<(), String> {
    let table = required_number(record, name, "table_base")?;
    let data = required_number(record, name, "data_base")?;
    let installed = (table + 2 * page) | table_flags;
    require_number(record, name, "installed_entry", installed)?;
    let parent_terminal = required_number(record, name, "parent_terminal")?;
    check(
        parent_terminal & !accessed == installed,
        "anonymous parent edge changed beyond hardware Accessed",
    )?;
    let ready = words::<8>(record, name, "ready_paths_hex")?;
    let terminal = words::<8>(record, name, "terminal_paths_hex")?;
    check(
        terminal[2] == terminal[6],
        "anonymous endpoints disagree on their shared leaf table",
    )?;
    for ((ready_path, terminal_path), offset) in ready
        .chunks_exact(4)
        .zip(terminal.chunks_exact(4))
        .zip([0, length - page])
    {
        let directory_entry = (table + 3 * page) | table_flags;
        let leaf = (data + offset) | nx | table_flags;
        check(
            ready_path == [root_ready, installed, directory_entry, leaf]
                && terminal_path[0] == root_terminal
                && terminal_path[1] == parent_terminal
                && terminal_path[2] & !accessed == directory_entry
                && terminal_path[3] & !(accessed | dirty) == leaf,
            "anonymous path did not retain its own exact user RW/NX backing",
        )?;
    }
    Ok(())
}

pub(super) fn verify_second_page(
    record: &structured_record,
    name: &str,
    anonymous: &structured_record,
    span: (u64, u64),
    physical_field: &str,
    path_fields: &[&str],
) -> Result<(), String> {
    for (field, previous) in [
        ("anonymous_base", "base"),
        ("anonymous_candidate_root", "candidate_root"),
        ("caller_root", "caller_root"),
    ] {
        require_number(
            record,
            name,
            field,
            required_number(anonymous, event, previous)?,
        )?;
    }
    let mapping = required_number(anonymous, event, "base")?;
    let offset = span
        .0
        .checked_sub(mapping)
        .filter(|&offset| {
            offset >= page
                && offset
                    .checked_add(span.1)
                    .is_some_and(|end| end <= byte_length)
        })
        .ok_or("thread data escaped its independently owned second page")?;
    let data = required_number(anonymous, event, "data_base")?;
    require_number(
        record,
        name,
        physical_field,
        data.checked_add(offset)
            .ok_or("thread data physical address overflow")?,
    )?;
    let ready = words::<8>(anonymous, event, "ready_paths_hex")?;
    let terminal = words::<8>(anonymous, event, "terminal_paths_hex")?;
    let mut previous: [u64; 4] = ready[4..].try_into().unwrap();
    for path in path_fields
        .iter()
        .map(|field| words::<4>(record, name, field))
        .chain([Ok(terminal[4..].try_into().unwrap())])
    {
        let path = path?;
        for (depth, (earlier, later)) in previous.into_iter().zip(path).enumerate() {
            let runtime = accessed | if depth == 3 { dirty } else { 0 };
            check(
                earlier & !runtime == later & !runtime && earlier & runtime & !later == 0,
                "thread data escaped the admitted RW/NX page or lost an A/D witness",
            )?;
        }
        previous = path;
    }
    Ok(())
}

pub(super) fn verify(
    record: &structured_record,
    closed: &structured_record,
    zero: &structured_record,
    writable: &structured_record,
    flow: &flow,
    plan: &[u64; plan_word_count],
    scenario: u64,
) -> Result<(), String> {
    let initial_hash = linux_loader_entry_artifact::fnv64(&[0; byte_length as usize]);
    let numbers = [
        ("sequence", sequence),
        ("next_sequence", next_sequence),
        ("result_bits", base),
        ("base", base),
        ("byte_length", byte_length),
        ("stage_attempts", 2),
        ("stage_rejections", 1),
        ("completion_rejections", 2),
        ("verified_zero_bytes", byte_length),
        ("initial_fnv64", initial_hash),
        ("added_data_frames", 2),
        ("added_table_frames", 4),
        ("added_active_leases", 2),
        ("added_bound_leases", 2),
        ("parent_slot", 5),
        ("entry_before", 0),
        ("entry_after_detach", 0),
    ];
    let flags = [
        "committed",
        "rejection_preserved",
        "whole_tree_verified",
        "source_bytes_preserved",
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
            "prior_source_fnv64",
            "prior_paths_hex",
            "ready_paths_hex",
            "terminal_paths_hex",
            "seam_hex",
            "close_correlation_hex",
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
        "anonymous mapping lacks an exact reply or the subsequent invocation",
    )?;
    let boundary = &flow.boundaries[sequence as usize - 1];
    let reply = &flow.replies[sequence as usize - 1];
    let acknowledgement = required_number(closed, close::event, "sequence")?;
    let request = verify_intent(boundary, acknowledgement)?;
    check(
        decode_hex(record, event, "request_hex", request_size)? == request.encode(),
        "anonymous staging packet differs from the actual caller invocation",
    )?;
    check(
        words::<10>(record, event, "service_before_hex")?
            == [
                u64::from_le_bytes(*b"ANFSPR01"),
                scenario,
                sequence,
                acknowledgement,
                acknowledgement,
                0,
                0,
                0,
                u64::MAX,
                0,
            ],
        "anonymous placement did not preserve the closed file service state",
    )?;
    let prior = words::<4>(closed, close::event, "correlation_hex")?;
    let current = words::<4>(record, event, "correlation_hex")?;
    let next = words::<4>(record, event, "next_correlation_hex")?;
    check(
        words::<4>(record, event, "close_correlation_hex")? == prior
            && words::<4>(closed, close::event, "next_correlation_hex")? == current
            && words::<4>(reply, events[10], "correlation_hex")? == current
            && close::follows(prior, current)
            && close::follows(current, next),
        "anonymous reply or pending successor lacks an exact fresh correlation",
    )?;
    let count = required_number(record, event, "terminal_nonzero_bytes")?;
    let digest = required_number(record, event, "terminal_fnv64")?;
    let seam = decode_hex(record, event, "seam_hex", 8)?;
    check(
        count <= byte_length
            && count >= seam.iter().filter(|byte| **byte != 0).count() as u64
            && (count != 0 || digest == initial_hash),
        "terminal anonymous byte witness is inconsistent with its lease",
    )?;
    verify_extent(flow, plan, base)?;
    verify_backing(
        record,
        closed,
        zero,
        writable,
        flow.raw_calls() > relro::sequence,
    )
}
