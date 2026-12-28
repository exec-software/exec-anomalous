# ADR 0266 — Run a Windows text filter

- Status — Accepted for the pinned ROT13 x64 proof
- Date — 2026-12-28
- Related decisions — [0256](0256-plan-a-windows-image-in-a-ny-user-task.md), [0257](0257-deliver-a-windows-image-after-boot.md) and [0264](0264-separate-windows-code-and-imports.md)

## Context

GetKey establishes a single-byte read, echo and process exit. It cannot
show that a Windows program can modify its own writable data, produce a
different output of a variable length and complete another read at EOF.
LTR Data's x64 ROT13 utility exercises all three with five KERNEL32
imports and no external C runtime.

## Decision

Build a separate, opt-in `ny_filter_peer_test` image. Keep the same
envelope, guest digest check, task boundaries and three owned mappings
as GetKey. Select the profile when building the image. Its [Ny planner](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/166cad8e56cb2c6c40d9aa3f84281170c186b90d/plan/rot13.ny)
checks the four PE sections, directories, paired full-width import
tables and names. It proposes seven transfers. The supervisor checks
those against an independent policy, then verifies the complete file.

Retain the PE distances from entry to the import table and writable
buffer. A zero-sized raw section contributes no file bytes. Require the
full 8,192-byte writable extent to be zero before launch. The filter
profile adds one page to each task's writable lease so that the mailbox
immediately follows the three pages containing state and zero-fill.
The application and native tasks have separate physical pages. Only the
first 16 bytes of the application's buffer can receive input, below the
private task's untouched region.

After the guest accepts the file, send a one-byte length and 1–16 printable
ASCII bytes. The [Win64 bindings](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/166cad8e56cb2c6c40d9aa3f84281170c186b90d/rot13.S) validate
the directional handle, synchronous arguments, buffer and writable
count. One native input read completes the application's initial
8,192-byte request as a short read. The application's own loop changes
the bytes. Its write must match the delivered count. A subsequent read
succeeds with a count of zero. Only `Sleep(0)` can return, since the
native caller is parked and there is no other runnable peer. The observed
exit status comes from `ExitProcess`.

The kernel checks protocol, length and printable output. It records the
actual committed input and output as lowercase hexadecimal. Keep the
expected transformation in the host test. Extend the existing Rust
transcript checker to verify both byte strings and the entire lifecycle,
including release. This keeps saved logs replayable through the existing
host verifier. The launcher and build adapter reuse the earlier shell
transport and Djinn commands. Neither supplies output to the guest.

## Tradeoffs

Each reviewed program still requires a matching disk and a specific
binding policy. The task receives one chunk per boot. The proof does
not implement arbitrary stream lengths, overlapped I/O, general handles,
timers, DLL loading or a Windows command shell. The planner has very
little spare space in its two pages. Both planner and template have
link-time size checks. A larger program needs another layout decision.

## Verification

Run `./djinn run -- windows-x64-rot13 'Hello, Ny!'` and expect
`Uryyb, Al!` with exit code 0. Compare `windows-x64-rot13-smoke` and
`windows-x64-rot13-wine` using the [same publisher file](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/166cad8e56cb2c6c40d9aa3f84281170c186b90d/README.md#run-rot13).
Inspect the traces for two reads, one native input delivery, one write,
one EOF and one exit. Replay the 51 records with
`cargo xtask verify-ny-filter-peer-transcript LOG 'Hello, Ny!' 'Uryyb, Al!'`.
Run `cargo test -p kernel --lib`, `cargo test -p xtask ny_vessel` and the
GetKey smoke test to cover malformed input, profile separation and cleanup.
