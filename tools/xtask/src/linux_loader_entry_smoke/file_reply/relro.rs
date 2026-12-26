//! The loader seals the first four of six relocated private libc pages.
//! Retain the exact physical frames and all prior Accessed/Dirty evidence.

use super::*;
use anomalous_veil_protocol::{
    loader_relro_policy::{
        protect_cat_executable, protect_echo_executable, protect_executable, protect_interpreter,
        protect_readonly,
    },
    request_size,
};
use zero::{physical_frame, words};

pub(super) const event: &str = "kernel.linux_loader_entry_test.relro";
pub(super) const sequence: u64 = rseq::next_sequence;
pub(super) const next_sequence: u64 = sequence + 1;
const base: u64 = 0x1_0020_0000;
const protected_pages: usize = 4;
const pages: usize = 6;
const writable: u64 = 1 << 1;
const accessed: u64 = 1 << 5;
const dirty: u64 = 1 << 6;

fn verify_paths(
    record: &structured_record,
    original: &structured_record,
    anonymous: &structured_record,
) -> Result<(), String> {
    let before = words::<24>(record, event, "paths_before_hex")?;
    let after = words::<24>(record, event, "paths_after_hex")?;
    let terminal = words::<24>(record, event, "paths_terminal_hex")?;
    let prior = words::<24>(anonymous, owned_rw::event, "prior_paths_hex")?;
    let ready = words::<20>(original, write::event, "paths_ready_hex")?;
    let endpoints = words::<20>(original, write::event, "paths_terminal_hex")?;
    // The anonymous proof already binds this first RW path to the write
    // mapping and proves the full contiguous allocation is in bounds.
    let first = &prior[4..8];
    for index in 0..pages {
        let leaf = index * 4 + 3;
        let protected = index < protected_pages;
        for depth in 0..3 {
            let slot = index * 4 + depth;
            check(
                before[slot] & !accessed == first[depth] & !accessed
                    && before[slot] & first[depth] == first[depth]
                    && before[slot] == before[depth]
                    && after[slot] == before[slot]
                    && terminal[slot] == endpoints[8 + depth]
                    && terminal[slot] & !accessed == after[slot] & !accessed
                    && terminal[slot] & after[slot] == after[slot],
                "RELRO changed shared ancestry or lost Accessed history",
            )?;
        }
        let frame = physical_frame(first[3]) + index as u64 * memory_frame_size;
        check(
            before[leaf] & !(accessed | dirty) == frame | (1 << 63) | 0x207
                && (index != 0 || before[leaf] & first[3] == first[3])
                && (index != pages - 1 || before[leaf] & ready[15] == ready[15]),
            "RELRO does not start with the six original private RW/NX pages",
        )?;
        let remove = if protected { writable } else { 0 };
        check(
            after[leaf] == before[leaf] & !remove,
            "RELRO changed more or fewer than the four admitted writable bits",
        )?;
        // Historical Dirty survives a downgrade. Only a still-writable
        // neighbour may acquire a new Dirty bit after the reply.
        let runtime_bits = accessed | if protected { 0 } else { dirty };
        check(
            terminal[leaf] & !runtime_bits == after[leaf] & !runtime_bits
                && terminal[leaf] & after[leaf] == after[leaf],
            "RELRO terminal leaf changed beyond admitted hardware use",
        )?;
    }
    check(
        terminal[..4] == endpoints[8..12] && terminal[20..] == endpoints[12..16],
        "RELRO terminal paths disagree with the two original write samples",
    )
}

pub(super) enum protection {
    libc,
    executable,
    interpreter,
}

struct geometry {
    event: &'static str,
    sequence: u64,
    next_sequence: u64,
    base: u64,
    protected_pages: usize,
    pages: usize,
}

pub(super) fn verify_reply(
    target: protection,
    record: &structured_record,
    original: &structured_record,
    flow: &flow,
    scenario: u64,
) -> Result<(), String> {
    let proof = match target {
        protection::libc => geometry {
            event,
            sequence,
            next_sequence,
            base,
            protected_pages,
            pages,
        },
        protection::executable => geometry {
            event: executable_relro::event,
            sequence: executable_relro::sequence,
            next_sequence: executable_relro::next_sequence,
            base: executable_relro::base(flow.profile),
            protected_pages: 1,
            pages: 2,
        },
        protection::interpreter => geometry {
            event: interpreter_relro::event,
            sequence: interpreter_relro::sequence,
            next_sequence: interpreter_relro::next_sequence,
            base: interpreter_relro::base,
            protected_pages: 2,
            pages: 4,
        },
    };
    let mut numbers = vec![
        ("sequence", proof.sequence),
        ("next_sequence", proof.next_sequence),
        ("base", proof.base),
        (
            "byte_length",
            proof.protected_pages as u64 * memory_frame_size,
        ),
        (
            "caller_root",
            required_number(original, write::event, "caller_root")?,
        ),
        ("fs_base", tls::fs_base),
        ("result_bits", 0),
        ("protected_pages", proof.protected_pages as u64),
        (
            "writable_pages",
            (proof.pages - proof.protected_pages) as u64,
        ),
        ("stage_attempts", 3),
        ("stage_rejections", 2),
        ("completion_rejections", 2),
        ("verified_bytes", proof.pages as u64 * memory_frame_size),
        ("invalidations", 1),
    ];
    let mut flags = vec!["committed", "bytes_preserved", "mapping_released"];
    if matches!(target, protection::libc) {
        numbers.push((
            "candidate_root",
            required_number(original, write::event, "candidate_root")?,
        ));
    } else {
        flags.push("restored");
    }
    // Every page is compared across commit. Through exit the caller may
    // use all three writable tails. The reported digests and retirement
    // checks then cover the protected prefixes. Preserve earlier evidence.
    if scenario >= 21 || matches!(target, protection::interpreter) {
        numbers.push((
            "terminal_verified_bytes",
            proof.protected_pages as u64 * memory_frame_size,
        ));
    }
    let fields = numbers
        .iter()
        .map(|(field, _)| *field)
        .chain(flags.iter().copied())
        .chain([
            "before_fnv64",
            "after_fnv64",
            "terminal_fnv64",
            "request_hex",
            "service_before_hex",
            "previous_correlation_hex",
            "correlation_hex",
            "next_correlation_hex",
            "paths_before_hex",
            "paths_after_hex",
            "paths_terminal_hex",
        ])
        .chain((!matches!(target, protection::libc)).then_some("paths_restored_hex"))
        .collect::<Vec<_>>();
    require_control_header(record, proof.event, &fields)?;
    for (field, expected) in numbers {
        require_number(record, proof.event, field, expected)?;
    }
    for field in flags {
        require_bool(record, proof.event, field, true)?;
    }
    let digest = required_number(record, proof.event, "before_fnv64")?;
    require_number(record, proof.event, "after_fnv64", digest)?;
    require_number(record, proof.event, "terminal_fnv64", digest)?;
    check(
        flow.raw_calls() == 12 + mapping_extensions(scenario) && flow.pending_after(proof.sequence),
        "RELRO requires a committed reply and the actual successor",
    )?;
    let previous = &flow.replies[proof.sequence as usize - 2];
    let acknowledged = required_number(previous, events[10], "sequence")?;
    let boundary = &flow.boundaries[proof.sequence as usize - 1];
    let request = boundary_invocation(boundary)?;
    check(
        match target {
            protection::libc => protect_readonly(request, acknowledged),
            protection::executable => match flow.profile {
                program_profile::true_program => protect_executable(request, acknowledged),
                program_profile::echo => protect_echo_executable(request, acknowledged),
                program_profile::cat => protect_cat_executable(request, acknowledged),
            },
            protection::interpreter => protect_interpreter(request, acknowledged),
        } == Some(proof.base)
            && decode_hex(record, proof.event, "request_hex", request_size)? == request.encode(),
        "RELRO did not retain the exact acknowledged mprotect request",
    )?;
    check(
        words::<10>(record, proof.event, "service_before_hex")?
            == [
                u64::from_le_bytes(*b"ANFSPR01"),
                scenario,
                proof.sequence,
                acknowledged,
                close::sequence,
                0,
                0,
                0,
                u64::MAX,
                0,
            ],
        "RELRO did not preserve the closed file service state",
    )?;
    let prior = words::<4>(previous, events[10], "correlation_hex")?;
    let current = words::<4>(record, proof.event, "correlation_hex")?;
    let next = words::<4>(record, proof.event, "next_correlation_hex")?;
    let reply = &flow.replies[proof.sequence as usize - 1];
    check(
        words::<4>(record, proof.event, "previous_correlation_hex")? == prior
            && words::<4>(reply, events[10], "correlation_hex")? == current
            && close::follows(prior, current)
            && close::follows(current, next),
        "RELRO lacks a fresh scheduler correlation after the prior reply",
    )?;
    Ok(())
}

pub(super) fn verify(
    record: &structured_record,
    original: &structured_record,
    anonymous: &structured_record,
    flow: &flow,
    scenario: u64,
) -> Result<(), String> {
    verify_reply(protection::libc, record, original, flow, scenario)?;
    verify_paths(record, original, anonymous)?;
    let successor = &flow.boundaries[next_sequence as usize - 1];
    require_bool(
        successor,
        events[9],
        "returned_to_caller",
        flow.raw_calls() > next_sequence,
    )?;
    require_number(successor, events[9], "fs_base", tls::fs_base)?;
    let pending = boundary_invocation(successor)?;
    check(
        pending.sequence() == next_sequence
            && pending.number() == 10
            && pending.arguments()
                == [
                    executable_relro::base(flow.profile),
                    0x1000,
                    1,
                    0x6003_92e0,
                    0x6003_92e0,
                    0x1_0003_b9c0,
                ],
        "pending mprotect invocation differs from the observed loader registers",
    )
}
