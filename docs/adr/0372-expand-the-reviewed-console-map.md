# ADR 0372 — Expand the reviewed console map

- Status — Accepted for the x86-64 development loader
- Date — 2026-12-29
- Related decisions — [0295](0295-deliver-reviewed-console-programs-after-boot.md), [0296](0296-bind-a-snapshot-to-one-console-launch.md) and [0297](0297-select-a-console-memory-layout-per-program.md)

## Context

A histogram of 16-bit samples needs 512 KiB for 65,536 eight-byte
counters. Its C port also needs initialized lookup data, a larger arena
and a stack buffer. The previous large map provides 8 KiB of writable
state, 16 KiB of shared arena and a single 4 KiB stack page. Growing
the existing map would move its mailbox and invalidate previous programs.

## Decision

Introduce one more fixed map, selected by an absolute Ny binding marker
and a distinct catalog header word. Keep the default and large maps.
The [kernel contract](../../specs/system/kernel.md#console-memory-layouts)
specifies the addressing, capacities and receipt fields. Require the
inspected LOADs, sections, symbols and marker to identify the same map.

The expanded program gets 32 pages of RX, 160 pages of zero-filled state,
64 arena pages and a separate 16-page stack. Check every page in all
three mappings and preserve every guard. Derive the mailbox and stack
top from the selected map throughout startup and dispatch.

Only an expanded catalog entry may carry a complete ELF up to 256 KiB.
Derive the receive allocation and advertised capacity from the catalog.
Keep the input lease and recipient-bound snapshot limit at 64 KiB.
Authenticate every file byte before using a catalog entry. The loader
still grants only console write and exit. Embedded and peer programs
cannot select the new map.

The Ny smoke test applies [ADR 0358](0358-verify-boot-reports-by-profile.md)
to its live QEMU boot. Disable the adapter, verify the absent-device
report before checking the six Ny runs and keep the original capture.
The offline verifier accepts a complete archived boot without that
report. Both paths validate the same task events. This keeps changes
to device discovery from masking failures in the console bindings.

## Consequences

A full snapshot brings an expanded task to 289 mapped pages. Three
contiguous allocations make admission predictable but require the
corresponding free extents. A mixed catalog uses the larger temporary
ELF buffer even when the selected program is compact. Older launchers
can continue to use disks containing only earlier layouts.

## Verification

Run `cargo test --locked -p kernel --lib ny_` and
`cargo test --locked -p xtask ny_vessel_artifact`. Check exact limits
and one-byte overflows, wrong markers, disallowed embedded programs
and mixed catalogs. Run `cargo test --locked -p xtask ny_vessel_smoke`
to check live boot and archived replay, including damaged receipts. Run `./djinn run -- ny-vessel-smoke` and
`./djinn run -- normal-exclusion`. In Dimension, run `make cc-expanded`
against the pinned binding. Compare the histogram with Linux and check
repeated launches, short input, full snapshot, stack access and complete
frame recovery. Retest the two earlier layouts with `make cc-large`.
