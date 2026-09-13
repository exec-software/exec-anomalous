---
title: "Supervised Vessel Rite ABI Log"
date: 2026-09-13
tags: [kernel, abi, rites, shell, display, vessels, supervision]
status: active
domain: operating-system
---

# Supervised Vessel Rite ABI Log

## Goal

Create the first narrow kernel/user boundary that can support a supervised shell
vessel and a supervised display-manager vessel without turning either into a
ring-0 subsystem.

## Initial slice

Added allocation-free `rite_call` and `rite_reply` prefixes to
`anomalous-abi`, with explicit operation IDs, payload classifications, status
values, rights bits, and host tests for failure-closed prefix validation.

The minimum grants are intentionally separate:

- shell vessel: `console_write`, `input_read`, `task_exit`;
- display manager vessel: `display_update`, `input_read`, `task_exit`.

This is not yet a syscall gate. It is the shared wire/layout contract that a
feature-only x86-64 proof can consume next.

## Kernel admission slice

Added an architecture-neutral kernel rite module around the ABI prefix. One
non-copyable channel binds a trusted rights grant and reply sequence to an exact
generational task identity. Caller-declared rights may narrow that grant but
cannot add authority, and a stale vessel incarnation is denied.

The module admits no payload pointer or bytes. It produces a non-copyable,
sanitized guard for later operation-specific preflight, or a fixed payload-free
rejection. Admission and completion query the real task table for the exact
running incarnation. The guard exclusively borrows its channel, while a
kernel-owned pending marker survives even deliberate forget; dropping,
forgetting, or finding the task stale makes continuation terminal. This prevents
a later call from overtaking a pending operation.

Prefix admission enforces checked envelope length, a kernel-owned 4 KiB maximum,
exact zero-length input and yield requests, an exact eight-byte task-exit size,
and typed console/display metadata shapes. It does not validate UTF-8, task-exit
reserved bytes, or display-patch contents because no payload bytes enter this
layer. Structured console events remain rejected until their schema exists.

All attempts, including rejections, consume a monotonic sequence. The channel
issues u64::MAX once and then reports terminal internal exhaustion instead of
wrapping.

## Native architecture checkpoint

The end target is x86-64, with a native x64 kernel and native fixed-width rite
transport. Required 32-bit x86 compatibility is a future user-space
compatibility-veil concern: Win32/NT pointer widths, handles, PE loading, and
calling conventions must terminate at that translator and become ordinary
native rites. No IA-32 kernel target is implied.

An ABI audit found that the original rite_reply relied on four bytes of
implicit x86-64 alignment padding before sequence. That is unsuitable for a
kernel/user copy boundary and would also make the layout target-dependent.
The prefix now names those bytes as an explicit zero-required u32, and
compile-time size/offset assertions pin the call, reply, and exit layouts.

The x86-64 feature gate must remain client-neutral: it recovers an exact task
incarnation and trusted grant from kernel state, regardless of whether the
eventual caller projection is a person-facing shell, an AI client, or exec-hag.

## Observed evidence

- `cargo test --package anomalous-abi` passed 8 tests.
- `cargo test --package kernel --lib rite::tests` passed 12 focused tests.
- `make check` passed every configured host suite and warning-denied Clippy.
- `make normal-exclusion` built and inspected the ordinary image successfully.

## Remaining acceptance evidence

- Future `rite-smoke` QEMU proof with no private payload leakage
- Future normal-image exclusion for feature-only rite gate payloads

## Design notes

Unknown operation numbers are data and fail as `bad_operation`, not undefined
behavior. Unknown payload kinds or rights bits fail as `bad_payload`. Missing
rights fail as `denied`. Claimed payload length greater than the caller-supplied
limit fails as `limit_exceeded` before any payload interpretation.

Kernel admission freezes the next validation order: exact header, known
operation, known structural metadata, declared operation right, trusted
incarnation and grant, operation/payload-prefix compatibility, then checked
bounds. The caller's `payload_limit` is a declaration rather than a security
limit; per-operation kernel caps remain authoritative. The architecture gate
must still safely copy once into fixed kernel storage and validate copied
content. The admission guard then rechecks live task state. A successful
non-input rite can enter only a unit-returning, infallible bounded commit
callback. Its reply is constructed only after that callback returns. Input
would-block and
all error outcomes use separate no-commit completion paths, so no callback may
produce an effect and then downgrade the result. The ABI helper's declaration
checks and the kernel's authoritative admission policy are intentionally
layered; an ABI-level success is never execution authority.
