---
title: "Keyboard Editor Workspace Log"
date: 2026-10-05
tags: [native, editor, input, workspace, qualification]
status: qualification-in-progress
---

# Keyboard Editor Workspace Log

## Scope

[ADR 0064](../../docs/adr/0064-add-a-public-keyboard-editor-workspace.md) adds
Editor Lab, a public memory-only scratch editor in the existing userspace
workspace. F4 and the sixth Applications entry open it. This is the interactive
input/rendering prerequisite to native Antimatter; it is not the actual
Electron/React/CodeMirror application, an independently isolated editor, or a
connection to the durable document service. Ctrl+S explicitly reports Save
unavailable. Closing discards scratch contents.

The copyable local model owns no service identity or pending save. It stages
repeated insertion/deletion, retains one immediate predecessor, and preserves
original caret/selection through undo. Canonical feedback records replacement,
rejection, no-op, undo, unsupported shortcuts and input resets. Editor commands
require observe/present authority, current revision and exact focused visible
window identity. Public text and metadata use the existing candidate/display/
acknowledgement/publication transaction.

Physical focus consumes printable text before desktop shortcuts. F1/modal
launcher and Tab focus remain global; Escape collapses selection in the editor.
Both modifier sides, Caps state, release and repeated-make suppression retain
exact source sequencing. Small geometry blocks physical edits using the same
visibility predicate as painting, with explicit enlargement feedback. Selection
has a contrasting underline even for spaces. The compositor paints rows directly
without another Graphics-sized pixel buffer.

## Review and preliminary checks

Independent source review found no authority/publication blocker. It identified
invisible physical editing at small sizes and low-contrast whitespace selection;
both were corrected before native execution. Host regressions cover retained
held keys across focus changes, fresh typing after source loss, and preservation
of undo when the editor is enlarged again. Initial compile attempts also found
a missing taskbar match and two test-harness binding/error-formatting issues.
The sixth launcher entry required moving a literal popup-header test point.
These failed attempts remain retained rather than being reported as passes.

The focused run passed 62 compositor, 59 workspace, 33 editor-contract, 57
workspace-service and 259 xtask tests, plus doc tests. The subsequently added
small-window input regression is included in the full repository check. Scoped
Clippy with warnings denied and the native workspace build passed.

The native smoke uses literal expected editor checkpoints, without calling the
keyboard/pointer adapter to predict actions. Those semantic assertions run on
the host model; guest observations are exact frame sequences and full RGB
comparisons. Hidden guest revision/dirty/history values are not independently
attested. Independent glyph/caret/selection unit tests complement the shared
host compositor comparison. Existing workspace pointer and Graphics smoke
traces remain required regression checks.

## Evidence location and resource policy

Local evidence is retained under
`/home/nathan/Documents/Codex/2026-10-03/let/work/workspace-editor/`.
Builds/tests/VMs are serialized, with two Cargo workers, one test thread,
4 GiB soft/6 GiB hard memory limits and a 512 MiB scope swap cap. The guard
samples host availability and scope/host OOM counters and aborts on pressure.
Source/configuration files are frozen independently of evolving Markdown notes.

## Native editor checkpoint

`make check` passed in 351.58 seconds. The existing Graphics oracle was then
updated to navigate Welcome → Editor → Graphics with two Up events. Targeted
workspace xtask tests and warnings-denied Clippy passed for that host-only
change; the final 403-file freeze is `source-final.json`. The native user/kernel
artifacts are unchanged by that oracle adjustment.

`make workspace-editor-smoke` passed 95 exact frames in a private QEMU process,
including repeated editing, selection/deletion/undo, errors, focused shortcut
isolation, modal input, release-activated close and fresh window incarnation,
launcher activation, unavailable Save and resource-restoring shell return.
Both retained captures were pixel-checked; the capacity-error capture was also
visually inspected. The whole reviewed boot image was copied into that VM.

The existing workspace smoke also passed: 21 keyboard frames, 465 pointer/
Appearance frames and 26 Graphics frames, retaining fault/watchdog/context/
mailbox withdrawal, fresh sessions and shell recovery. Pointer motion grows by
three frames with the taller menu; Graphics adds one explicit navigation frame.

The exact emitted workspace ELF `ab7ea5360014b047f8591b832c9aefb6ce9b883e0e20be916b479b4c318e7355`
has a conservative entry bound of 61,240/65,536 bytes, leaving 4,296 bytes.
Fresh closure covers 496 register transfers, 25 local jump tables, 1,804 direct
transfers and 99 balanced local CFGs. No unresolved admitted transfer, dynamic
stack adjustment, red-zone use or SIMD/x87 instruction remains. Two recursive
invalid-UTF8 diagnostic calls are excluded only under the documented fixed
ASCII paragraph-label invariant. This is an emitted conservative bound, not a
hardware high-water measurement. RX is 88,578 bytes; RW initialized data is 16
bytes, within unchanged admission limits. Exact payloads match the linked kernel.

## Remaining qualification

Finish the other 15 required checks, durable/repeated
and native/ELF replacement regressions, exact artifact comparisons, isolated
VirtualBox initial-frame comparison and normal/workspace image restoration.

## Next integration gate

Route focused editing to a separately owned native application and connect its
existing authenticated durable document service. Keep exact pending-save
identity during typing, and expose save/rejection/unknown outcomes visibly and
semantically. Then compare the same behavior through ELF. The actual Antimatter
frontend/runtime port remains necessary for product Milestone 1.
