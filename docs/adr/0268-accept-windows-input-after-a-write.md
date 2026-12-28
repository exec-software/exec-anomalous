# ADR 0268 — Accept Windows input after a write

- Status — Accepted for the opt-in ROT13 guest
- Date — 2026-12-28
- Related decisions — [0257](0257-deliver-a-windows-image-after-boot.md), [0266](0266-run-a-windows-text-filter.md) and [0267](0267-repeat-windows-console-input.md)

## Context

The two-read ROT13 image already runs the original Windows loop, but
the host supplies all input before entry. A user cannot see the first
result and decide what to type next. A live session also has a different
failure rule. Once the first write has appeared on the console, a later
invalid response cannot undo it.

## Decision

Keep the buffered protocol and its 1–32 byte limit. Add a live option to
the same disk. After the guest accepts the complete file, the host sets
the high bit of the first length byte and supplies 1–16 printable ASCII
bytes. Only `0x81` through `0x90` select live input. GetKey retains its
separate one-byte contract.

The kernel initially authorizes one delivery. After settling the peer's
first console write and retaining the actual bytes, it emits one
`kernel.ny_vessel.peer.waiting` record on COM1. That record carries the
first output in lowercase hex, the next read capacity, rite sequence 2
and delivery number 1. It follows the speaking task's entry record. The
ordinary report still records the completed calls after both tasks
finish. The existing host verifier checks that both views agree with
the expected first output. Extending the Rust verifier keeps the same
lifecycle checks for all peer profiles and saved transcripts.

The driver checks the waiting record, displays the first result and
then reads one line. A zero length closes input. Otherwise the length
must fit the previous write count, which is the capacity the Windows
utility requests on retry. The guest checks the bytes before extending
the phase list. While the peer is stopped in its own gate the kernel
updates and reads back the delivery count in its existing state page.
The binding also checks the actual length against the saved Win64
capacity before copying. No new mapping, handle, import or rite is needed.

| Response | Committed writes | Result |
| --- | ---: | --- |
| Printable text within capacity | 2 | The program reads EOF on its third read and exits 0. |
| Empty line or closed input | 1 | The program reads EOF on its second read and exits 0. |
| Invalid local line or 30-second host deadline | 1 | The driver sends EOF, checks cleanup and returns status 2. |
| Invalid or incomplete serial response | 1 | The guest closes input, releases both tasks and reports the refusal. |

## Tradeoffs

One follow-up fits the existing observation array and keeps the first
result available if the response fails. The host computes an independent
expectation and sends only input to the guest. The original instructions
still transform both chunks. A live transcript adds a prompt record,
giving 52 records for one write and 53 for two.

This fixture polls the UART with interrupts excluded on its single
bootstrap processor. Only the live length byte gets the larger, finite
poll budget. The body uses the normal transfer budget. These budgets
count polls and depend on emulation speed. The launcher also bounds
QEMU's wall time. This waiting model is limited to the opt-in guest.
A general console service would park the reader and schedule other tasks.

## Verification

Run `./djinn run -- windows-x64-rot13-live 'Hello, '`. Wait for
`Uryyb, ` before typing `Ny!`. Expect `Uryyb, Al!` and exit 0. Repeat with
an empty line. Use `windows-x64-rot13-live-smoke` to check the trace
through EOF, both memory sizes and the three guest refusal paths.
Check a saved log with
`cargo xtask verify-ny-live-filter-peer-transcript LOG 'Hello, ' 'Ny!' 'Uryyb, Al!'`.

Run `cargo test -p kernel --lib` for every possible first and second
length, and `cargo test -p xtask ny_vessel` for altered, duplicated and
misplaced records. Run `windows-x64-rot13-smoke` and
`windows-x64-getkey-smoke` to check the original command paths.
