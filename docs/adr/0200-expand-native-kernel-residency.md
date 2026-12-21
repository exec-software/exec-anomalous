# ADR 0200 — Expand native kernel residency up to the first user page

- Status — Accepted for the native manifest profiles on x86-64
- Date — 2026-12-21
- Extends — [ADR 0043](0043-prove-resident-mapping-activation.md), [ADR 0075](0075-prove-owned-multi-region-launch.md), [ADR 0094](0094-map-a-program-arena-against-a-named-profile.md) and [ADR 0199](0199-stream-threshold-kernel.md)

## Context

Threshold can load a 4 MiB file. A native task switches to a separate
page-table root that must keep kernel code, read-only data, writable
state, descriptors and the bootstrap stack accessible. The original
root had one low supervisor page table, covering 0 through 2 MiB.
The kernel starts at 1 MiB and the first application instruction is
at 4 MiB. A second page table can use the intervening space without
relocating the application.

## Decision

For the [native manifest loader](0103-admit-compiler-produced-manifests-in-a-native-loader.md)
and its execution, setup and renderer profiles, reserve the entire
virtual interval below 4 MiB against user mappings. Verify that exact
reservation again before preparing the launch. The image builder,
preview and activation owner enforce an exclusive kernel end at or
below 0x400000, including BSS. Other controllers keep their existing
low-memory limits and guard pages.

Append supervisor tables after the user table list. Add missing low
ancestors only in the profile that admits them, in parent-first order.
Add a leaf table for each 2 MiB span touched by a resident interval,
in ascending prefix order. One region may cross the boundary. Count
each table once and enforce the combined 32-frame limit. Recompute the
required descriptors when binding the plan to an owner. A different
tree with the same number of tables can require different ancestors.

Use one entry calculation for construction and verification. Preserve
user access on user branches and clear it on each supervisor-only
branch. Map only explicitly admitted 4 KiB pages. Text is RX,
read-only data is R+NX and writable state and stacks are RW+NX.
Leave gaps absent. After activation allow hardware to add accessed
bits on present entries and dirty bits only on writable leaves.
Keep both leaf tables in the existing table lease through activation,
restoration and cleanup, including retries after a failed clear.

## Evidence and limits

The kernel derives its expected table count from the linked end and
the selected user geometry. The host checks the on-disk manifest
against image assembly and derives an independent expectation. The
manifest loader and initial execution need eight user tables. Setup
and renderer tasks need nine. Each adds one or two resident tables.
The stand-alone transcript checks without a disk retain their original
single-leaf expectation.

`make native-renderer-residency-smoke` first builds the ordinary
baseline, then links a separate proof image with enough read-only
padding to bring its memory end to exactly 4 MiB. The real payloads,
writable data and BSS move into the second span. The proof runs the
same Matrix save, refusal and cold-reopen checks and requires eleven
table frames and six leases. The ordinary boot image stays unpadded.

This gives the selected native kernels a 3 MiB combined budget for file
content and BSS. Further growth would cross the first user instruction.
The borrowed high physical alias and Threshold's bootstrap mappings
remain unchanged. Writable privileged aliases of executable storage
still exist. This decision establishes permissions in the owned root
only. It leaves the application ABI, storage formats, user arena sizes
and ELF adapter unchanged.
