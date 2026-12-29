# ADR 0275 — Select a console memory layout per program

- Status — Accepted for the x86-64 development loader
- Date — 2026-12-28
- Related decisions — [0273](0273-deliver-reviewed-console-programs-after-boot.md) and [0274](0274-bind-a-snapshot-to-one-console-launch.md)

## Context

The C build of HAG Info with a captured device record uses 8,058 of
8,192 executable bytes. A word-frequency tool using the HAG allocator
needs a 12 KiB arena allocation and a separate 4 KiB table. Changing
the placement of every task would invalidate approved compact programs.
The size of the code alone cannot tell us which heap a program expects.

## Decision

Support two fixed maps in the post-boot loader. The Ny assembly binding
selects its arena and mailbox together and exports a marker for the large
layout. Its linker script uses that marker to position the state and arena.
The existing xtask validates both loads, the marker, sections, symbols and
gate sites against one complete map. It emits that map's header magic in
the reviewed catalog. See the [kernel contract](../../specs/system/kernel.md#console-memory-layouts).

The kernel takes the map from the authenticated program's catalog record.
Use that map for every copy, guard, alias, gate and release. Both variants
retain three mappings and only console write and task exit rights. The
original header is the only one available to embedded and peer profiles.
The ordinary kernel excludes both catalog versions.

## Tradeoffs

A large task holds ten additional pages, even when its code is small.
Fixed extents keep the loader bounded and allow existing compact and large
programs to alternate in one boot. ELF identity still covers the whole
file. The 64 KiB transfer limit, one-page stack and prohibition on
initialized writable data remain in force. A changed program requires
a fresh review and catalog.

## Verification

Run `cargo test --locked -p xtask ny_vessel_artifact` and
`cargo test --locked -p kernel --lib ny_`. Check both code limits,
the first-page mode cell, binding marker, invalid maps and embedded
refusal. Run the original `ny-vessel-smoke` and `normal-exclusion`
checks. Run Dimension's `make cc-large` against an assembled checkout.
Alternate layouts, include a full snapshot, exercise the final pages of
the large arena and state, and verify all frame counts after each exit.
