# ADR 0307 — Relaunch after a Windows read failure

- Status — Accepted for the optional x86-64 Ny vessel test
- Date — 2026-12-28
- Related decisions — [0268](0301-accept-windows-input-after-a-write.md), [0272](0305-relaunch-windows-programs-in-one-boot.md) and [0273](0306-replace-a-refused-windows-image.md)

## Context

An image refusal exercises cleanup before an application runs. A live
input refusal under ADR 0268 lets the application see EOF and exit zero,
then ends the test. Neither case demonstrates a Windows executable
receiving a failed call, taking its own error exit and giving way to
another program. The pinned LTR Data ROT13 utility distinguishes a failed
read from a successful read of zero bytes.

## Decision

Add a supervised pair to the selectable test. The opening request is
`NYF1` followed by byte 2. The guest requires the ROT13 file and a live
input frame. The first read and write proceed as in ADR 0268. Only after
the guest has committed that write and reported its exact bytes may the
host supply the second read outcome.

| Reply on this first live prompt | Result |
| --- | --- |
| Zero | Successful EOF and exit 0 |
| Count from 1 through the first write count, then printable ASCII | Deliver one more line, then EOF |
| One byte `0xff` | Simulate an input device error without a further delivery |
| Malformed or incomplete reply | Follow the terminal refusal path from ADR 0268 |

Keep the failed read distinct from a malformed frame. Under the existing
exclusive gate, publish value 3 through the checked mode cell only for
the explicit device error. Values 1 and 2 still denote the ordinary
delivery counts. The binding checks the input handle, buffer, output
count location, one completed write and no pending write. It returns
false with a zero byte count. The original program chooses its exit.
Both the exit gate and final evidence check require status 1 for this
outcome and 0 for successful ROT13 runs. GetKey's byte-valued status
keeps its existing meaning.

Retire both tasks as in ADR 0272. Require restored accounting, a cleared
gate, the kernel root and intact protections. Report
`kernel.ny_vessel.peer.failed` after the release record. Only then may
the supervisor answer the next prompt with `NYN1` and either profile.
Check the UART for already pending data before issuing that prompt.
The second launch has ordinary input rules and cannot request failover
or image recovery. A successful EOF control uses the original pair
transcript. A second selection never authorizes a third.

## Tradeoffs

This small protocol extension lets the test exercise the published
program's failure path without editing the file or substituting an exit
status. It covers an explicit simulated device error and a cooperative
exit. Processor exceptions, hung programs, arbitrary exit statuses,
general device errors and Windows last-error reporting remain open.

Keep the Win64 binding in the existing assembly boundary, including the
distinct return sites for EOF and a failed read. Short branches and
relative stack address loads keep the binding inside the existing
two-page layout. Ny still plans the executable. Extend the existing
Rust transcript verifier to share pair ordering, release and accounting
checks. The existing Bash driver owns QEMU and its per-application
execution traces. No public guest or NIL interface changes are needed.

## Verification

Run `cargo test -p kernel --lib ny_`, `cargo test -p xtask ny_vessel_smoke`
and `./djinn run -- windows-x64-failover-smoke`. Check the first
application's two ReadFile visits, one delivery, one committed write,
one failed read, no EOF and exit 1. Compare the same input with EOF
and exit 0. Require a fresh application entry and normal exit on the
second launch. Replay with `verify-ny-failover-transcript` and reject
missing, displaced or duplicated exit, release or failure evidence.

Repeat the pair, image recovery, ordinary selection and dedicated
Windows tests. Run `./djinn run -- normal-exclusion` to check that
the ordinary kernel excludes the test code.
