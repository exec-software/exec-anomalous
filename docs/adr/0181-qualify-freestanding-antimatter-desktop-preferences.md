# ADR 0181 — Qualify the freestanding Antimatter desktop query

- Status — Accepted for standalone qualification
- Date — 2026-12-16
- Builds on — ADRs 0131, 0179 and 0180

## Context

The profile-58 desktop program has 633 basic blocks in 79 functions.
The shared guest arena has room for 320 pages, including the packaged
edition, two transfer pages and both workspaces. Keeping a complete
validator state for each block would exceed this budget. Cutting the
existing 256-block limit would also exclude valid older programs.

## Decision

Add the default-off `native_desktop_preferences` feature to the manifest,
Flow and executor libraries. Freestanding builds can admit profile 58
and execute the same scoped snapshot query with the same instruction,
input and output budgets as ADR 0180. The feature does not grant access
to an object, enable setup writes or select a kernel image.

Only the opted-in freestanding validator shares storage between parsing
and control-flow analysis. During parsing, the storage holds names for
unresolved instructions and labels. Check all references and derive
authority, including in unreachable code, before replacing those tables
with block states. A new admission returns the storage to parsing.
An admitted program continues to borrow the validated plan.

For the freestanding desktop profile, enforce 640 blocks across the
edition and 256 per function. Resolve branches within their declaring
function. Calls use checked signatures. This lets validation drain one
function's work queue before reusing its states for the next function.
Keep one transfer counter and check store conflicts across the entire
program. Earlier profiles retain their original edition limits.

## Qualification boundary

`make desktop-preferences-freestanding-proof` builds a separate
`x86_64-unknown-none` executable with the vessel toolchain. On Linux
x86-64, a test entry point uses standard input, standard output and
process exit. A dedicated 320-page arena and a 256-page stack are
separated by an unmapped page. The probe measures the deepest changed
stack word on return. This observation applies to the tested inputs
and build. It is not a general stack bound.

Use the same private fixture directory as ADR 0180. The parent verifies
the edition and package, supplies the snapshot and limits, and keeps
the expected responses outside the child. Require the freestanding run
to reproduce the host outcome, source line, instruction count, service
counts and complete Linux response. Verify denial before read, refused
reads, exhausted fuel and insufficient output space without partial
publication. Check that a refused admission leaves the workspace reusable.

The transport belongs exclusively to this test. It defines no Anomalous
wire format and installs no Linux calls in a guest vessel. The existing
renderer continues to serve setup and appearance. A desktop route needs
its own launch policy, native snapshot authority, edition provisioning,
linked image measurements and guest retirement evidence.
