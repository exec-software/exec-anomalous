# ADR 0388 — Remember the applied Uniscreen Canvas

Accepted 2026-12-31 for the x86-64 development desktop.

## Context

[Tune](0376-preview-ember-tide-within-the-workspace-budget.md) displays
the same shader for a draft as it does for the applied Canvas. Following
the renderer would retain cancelled previews and continuously save
animation ticks. The workspace has a private display channel and no
writable settings store. [ADR 0385](0385-a-medium-the-guest-never-formats.md)
keeps sector writes out of the ordinary kernel. The paired settings
records remain available for a future storage service. Relaunch creates
a new workspace service. The QEMU
development image runs on a snapshot disk.

## Decision

Oculus in Ny owns the meaning of an edit. It stages one word on Apply
or a change of theme, source or motion. The last applied phase anchors
playback. Both desks use this one setting. Desks, layouts, bindings,
input history and drafts are outside the record.

The private display word has tag `0x4341` in bits 31–16. Bits 15 and
14 select light theme and motion. Bits 13–12 select Plain, Particle
field or Ember tide in that order. Bits 11–10 select Copper, Lagoon or
Iris. Bits 9–1 hold the phase. Bit 0 must be zero. An unknown tag, a
selector of three or a nonzero reserved bit invalidates the entire word.

The existing Rust workspace bridge owns the copied mailbox and the
boundary between a queued presentation and its CPU replay. The paired
host adapter owns native imports for linked renderer tests. Extend those
two boundaries to transport the Ny decision. Neither makes a settings
decision. The public rite ABI, user rights, Dimension SDK and renderer
packet format stay unchanged.

The Uniscreen supervisor accepts a private v3 display preface before
the first row or queue chunk. Its exact little-endian layout is a
40-byte header (size 40, version 3, body length 9 at offset 32, all
other fields zero), `UCAP`, the profile dword and one zero pad byte.
This keeps the display channel's three-byte body alignment. A second
preface while one is pending is rejected. Queue retirement preserves
the candidate for CPU replay. Only a complete verified scanout promotes
it. Changes produce one `workspace.canvas_applied` record immediately
after the matching `workspace_service.frame_presented` sequence.

The supervisor keeps the applied word after task teardown, outside all
released mappings. The high half of the sixth startup argument supplies
it as private display word 11. The low half still carries the PCI state.
On the first launch only, the BSP may seed it from the four-byte
`opt/anomalous/uniscreen-canvas` firmware file. Zero selects defaults.

## Tradeoffs

The optional QEMU launcher owns one host path. It passes a sealed copy
to QEMU, then checks the adjacent serial records on a normal exit.
An unchanged choice does no file work at exit beyond reading the log.
The launcher locks the parent while comparing and replacing the current
word. A changed profile, an unrecognized file or a failed guest session
cannot silently replace the saved choice. A crash can lose changes
since boot. The guest cannot name paths, read unrelated settings or
write the host file. This development facility relies on a trusted
image, launcher and private serial log. It provides no general storage
or per-user account service.

## Verification

Run the kernel tests for `workspace_canvas` and the
[launcher tests and boot sequence](../optional-runtime.md#remember-canvas-settings).
Start without a seed, apply Iris at frame 511 and cancel a later edit.
Relaunch via `desktop` before closing QEMU. Compare that complete frame
with a new boot. Repeat with a queue host stopped exactly on Apply.
The delayed response must leave one edit, and an idle restart must
leave the original profile inode in place.
