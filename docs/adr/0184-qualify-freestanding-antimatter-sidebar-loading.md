# ADR 0184 — Qualify freestanding Antimatter sidebar loading

- Status — Accepted for standalone qualification
- Date — 2026-12-16
- Builds on — ADRs 0131, 0181, 0182 and 0183
- Amends — ADR 0183's sidebar array descriptor limit

## Context

The release-derived `sidebar:load` program needs 424 basic blocks.
Its host validation workspace alone leaves too little room in the
320-page guest arena for the package and execution workspace. The
desktop validator already reuses storage between phases and functions.

Three valid six-project documents exposed a separate execution limit.
The application creates short-lived arrays while validating projects.
The runtime charges these descriptors cumulatively. All three replies
fit the session, but each run used more than 128 descriptors.

## Decision

Add the default-off `native_sidebar_preferences` feature on top of
`native_desktop_preferences` in the manifest, Flow and executor crates.
Use ADR 0181's freestanding validator for profile 59. Allow at most
256 blocks in one function and 448 across the edition. Keep the 112 KiB
edition limit, 64 functions and one transfer budget for the whole program.

Allow the scoped sidebar executor to use the same 192 descriptor slots
already reserved for desktop queries on both host and freestanding
builds. Keep the 1,024-element limit. Clearing the workspace restores
the ordinary 128-descriptor limit. Select NILData operations separately
from descriptor capacity. The sidebar still has no desktop builders,
object mutation or access to another preference snapshot.

Require only console output and one sidebar read bound to the edition.
Keep the 4,096-byte input, 65,536-instruction and 512-byte response
limits. Stage the reply until a successful terminal return. If the
program runs out of instructions after its write, retain the call count
and publish zero bytes.

## Qualification boundary

Run `make sidebar-preferences-freestanding-proof` on Linux x86-64 with
the absolute private fixture directory in
`ANOMALOUS_SIDEBAR_PREFERENCES_FIXTURES`. Select the sidebar admission
and provider at compile time. The parent holds the reference replies.
The `x86_64-unknown-none` child receives only the package, snapshot or
provider condition, limits and authority ceiling through test pipes.

Compare the outcome, source line, instructions, reads, writes and
published bytes with the host proof. Include a project chain supplied
in reverse order. Keep application results 42, 43 and 44 distinct.
The test does not reproduce Linux HTTP error envelopes. An oversized
snapshot fails at the child input boundary before the provider runs.

The test transport defines no guest ABI. A fourth renderer method
requires a native launch policy, a separate sidebar snapshot grant,
edition delivery, linked image and stack measurements, and evidence of
task retirement before publication. The normal image and existing
guest method set remain unchanged.
