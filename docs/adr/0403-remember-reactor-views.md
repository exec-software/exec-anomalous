# ADR 0403 — Remember Reactor views

Accepted 2027-01-01 for the x86-64 development desktop. Revises the
lifetime of named views in [ADR 0402](0402-separate-reactor-navigation-from-placement.md).

## Context

A user can save a mixed arrangement, switch desks and keep working.
The [Desks record](0400-restore-two-uniscreen-desks.md) restores the two
live compositions. It cannot recover an earlier arrangement by name or
identify the application under which the user saved it. A workbench
also needs a project view distinct from the views beneath it.

## Decision

Give each built-in application an optional project root and up to two
child views. Each represents a complete two-card composition. Saving,
replacing or removing an entry changes the Views collection. Recalling
one applies its composition to the active desk through normal desk
history. Recall alone never writes Views. A root and its children can
exist independently. Removing a root leaves its children under the app.

### Launch record

The private `UVW1` record is exactly 196 bytes. Four ASCII tag bytes
precede 24 unsigned little-endian 64-bit words in six slots.

| Slots | Display words | Owner and role |
| --- | --- | --- |
| 0–1 | 18–25 | Workspace child views |
| 2–3 | 26–33 | Input child views |
| 4 | 34–37 | Workspace project root |
| 5 | 38–41 | Input project root |

Four zero words mark an empty slot. An occupied slot contains the desk
snapshot and right rectangle defined by ADR 0400, then two name words.
Validate both cards, the instrument pair, layout, Home flag, divider
and reserved bits exactly as for a live desk. Each name word packs ten
six-bit symbols from the low end and reserves its high four bits as zero.
Values 1–26 denote case-folded ASCII letters, 27 a space and 29–38
digits 0–9. Zero pads the rest of the name. Reject other symbols, blank
names, leading, trailing or repeated spaces and data after padding.

Child names must be distinct within each application. A second child
requires a first. Clearing the first moves its sibling into the first
slot as part of the same edit. The other app and both roots stay in
place. Roots may reuse a child name. Reject the entire collection if
any entry is invalid.

On the first launch the supervisor checks the QEMU firmware directory
for one exact-size `opt/anomalous/uniscreen-views` entry. The existing
reader bounds the directory at 128 descriptors and accepts a matching
selector from 0x20 through 0x3fff. Missing or invalid input starts an
empty collection. Subsequent service launches use the last confirmed
collection. Mailbox bytes 36–231 hold Views even when the preceding
36 bytes reserved for Desks have no seed. The workspace copies both
records before the first rite reuses the page.

### Editing and presentation

Oculus in Ny owns the tree, names and editing gestures. Extend the
existing Rust workspace transport because it owns the mailbox and sends
the prefaces shared by queued rendering and CPU replay. The linked
Radeon host mirrors that private interface for replay. Neither renderer
needs a new scene command or a storage right.

`exec_anomalous_vessel_workspace_views_profile(slot, left, right, name0, name1)`
stages one slot. Four zero words request removal. The private version 5
display preface is 82 bytes. Its 42-byte body includes two required zero
bytes so the public display rite can admit whole RGB8 triples.

| Bytes | Little-endian field |
| --- | --- |
| 0–3 | Header length 40 and version 5, each 16 bits |
| 4–31 | Zero |
| 32–39 | Body length 42 |
| 40–43 | ASCII `UVS1` |
| 44–47 | Unsigned slot index 0–5 |
| 48–79 | Four slot words |
| 80–81 | Zero |

Reject a malformed preface, a second pending edit or a late edit after
rows or a queue chunk have begun. Validate the full proposed collection
including any compaction. Retain the pending edit across CPU replay.
Only verified presentation promotes the edit. For a changed collection,
emit `workspace.views_applied` with the matching frame sequence and all
24 decimal words in `views`. Applied records immediately follow
`workspace_service.frame_presented` in Canvas, Desks, Views order.
Each is optional and appears at most once.

### Host persistence

Extend the existing Python QEMU launcher because it owns the host paths,
firmware descriptors, serial log and clean-exit check. Opt in with
`run --views-profile PATH`. Require distinct profile paths. Read at most
197 bytes through a nonblocking descriptor opened without following a
final symlink. Require a regular file owned by the effective user with
one link. Pass only a valid copy to QEMU in a sealed memory descriptor.

After a zero exit, accept complete adjacent serial records with the
same sequence. Bound each line at 640 bytes, discard oversized lines
and suppress saves on reported faults. For a changed collection, flush
and sync a private sibling, lock the parent directory and compare the
destination with the launch seed. Refuse a changed or unrecognized
destination. Otherwise replace the file atomically.

## Tradeoffs

A service restart keeps confirmed edits without a host path. A cold
boot needs an opted-in launcher and a clean close. An interruption
can lose edits from this boot. Each profile is replaced independently.
The development image and serial channel must be trusted. This fixed
format covers two built-in apps and the existing 1024 × 768 desk
geometry. It carries no application permissions, files or undo history.

## Verification

- Run `cargo test --locked -p kernel --lib workspace_views` for name
  boundaries, validation, compaction, independent roots and preface timing.
- Run `python3 -IB scripts/test_uniscreen_canvas.py` for sealed seeds,
  serial ordering, clean shutdown and conflicting or malformed destinations.
- Build with `./djinn run -- uniscreen-queue-image`, then run
  `python3 -IB scripts/uniscreen-queue.py views-check`. Save and replace
  a mixed view while preserving another app's child and a project root.
  Compare recall after shell relaunch and cold boot. Confirm that recall
  alone leaves the saved file intact. Repeat with a queue renderer to
  exercise the same presentation boundary on both paths.
