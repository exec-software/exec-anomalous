# ADR 0400 — Restore both Uniscreen desks after presentation

Accepted 2026-12-31 for the x86-64 development desktop.

## Context

[Free cards](0254-resize-free-cards.md) can be dragged or resized on
either desk. A split or a full-size stage temporarily projects them into
different rectangles. Recording those painted pixels would also capture
unfinished gestures, animation and hover state. Tab swaps the active and
inactive slots, so the order of the slots cannot identify a desk.

[Canvas](0388-remember-the-applied-uniscreen-canvas.md) already survives a
service restart. Existing launchers and saved four-byte files must keep
working. [ADR 0385](0385-a-medium-the-guest-never-formats.md) leaves
sector writes outside the ordinary kernel.

## Decision

The Ny owner in Oculus compares committed state before and after input.
Changes to free bounds, instrument assignment, arrangement, divider or
Home include undo and redo. A focus change alone counts only when it
changes the single instrument on stage. A desk switch, cancelled drag,
hover or animation causes no save. Each edit carries a complete pair
in Workspace then Input order. Restore starts with Workspace active.
The history, pointer, inlay, shortcut map and active tab start fresh.

The private record is 36 bytes. ASCII `UDK1` precedes four unsigned
little-endian 64-bit words. Each desk supplies the two words used by
its existing undo snapshot. Validate both desks before accepting either.

| Bits | First word of each desk | Second word |
| --- | --- | --- |
| 0–39 | Left card | Right card |
| 40–43 | Two distinct two-bit instrument kinds, left first | Zero |
| 44–45 | Free, across, down, stage in that order | Zero |
| 46 | Home is showing free cards over a held layout | Zero |
| 47 | Selected card, zero for left | Zero |
| 48–57 | Divider coordinate | Zero |
| 58–63 | Zero | Zero |

Each rectangle packs x, y, width and height from low to high in ten-bit
fields. The surface is 1024 × 768. Bounds start at (8, 56), end at
(1016, 712) exclusive, and have a 235 × 230 minimum. Across accepts
edges 267 through 757, down accepts 314 through 462. Other layouts
require edge zero. Free requires Home clear.

On first launch the supervisor can read the exact-size firmware entry
`opt/anomalous/uniscreen-desks`. On subsequent launches it retains its own
verified copy. It writes only a validated record to the first 36 bytes
of the zeroed mailbox before task entry. The existing Rust transport
owns the mailbox and copies the record before the first rite overwrites
it. Display words 14 through 17 supply the four values, or zeroes when
absent. Words 12 and 13 still report the live renderer and readback.

The Ny owner stages the pair through
`exec_anomalous_vessel_workspace_desks_profile`. The bridge sends a
private display preface with size 40, version 4, body length 36 at
offset 32, all other header bytes zero, followed by the record. A
duplicate pending preface or one after a row or queue chunk has started
is rejected. The candidate remains pending across CPU replay. Only
verified scanout can promote it. A changed pair emits
`workspace.desks_applied` with the frame sequence and four decimal
integers in `desks`. A frame can have both Canvas and Desks, in that
order, immediately after `workspace_service.frame_presented`.

### Assembled checks

Djinn now runs the Canvas and Desks transport tests and the host profile
tests during its usual check. Its component preflight recognizes Oculus
and Eidolon by the presence of each package manifest. Their version
files can have different casing during the migration. The source-unit
verifier still checks the pinned revision, manifest and declared version.

## Tradeoffs

The existing launcher owns a separate optional Desks path. On normal
close it checks adjacent serial records, locks the parent and compares
the launch seed before atomically replacing the file. The two profiles
are independent. An abnormal exit can lose this boot's changes. Storage
ownership, public rites, Dimension permissions and renderer packets are
unchanged. The host still needs to trust the development image and
serial log. A different surface or a different instrument set needs its
own validation and migration decision.

## Verification

Run the [launcher and guest checks](../optional-runtime.md#remember-desk-layouts)
and `cargo test --locked -p kernel --lib workspace_desks`. The packet
tests exercise all divider coordinates and reject malformed bounds or
reserved fields on either desk. In QEMU interrupt the renderer at a grip
release, cancel the next drag by switching desks, resize with the keyboard,
undo and redo, then set aside a resized split with Home. Compare both
frames after a shell relaunch and a cold boot. A restart without edits
must preserve the saved file, and Home must restore the held divider.
