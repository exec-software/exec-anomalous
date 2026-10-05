# Bounded native editor models

The editor models are userspace prerequisites for the native Antimatter direction
in [ADR 0045](../adr/0045-select-native-antimatter-ny-and-hag-direction.md).
They are small Rust reference components, not the complete Electron/React/
CodeMirror frontend. The workspace Editor Lab exercises physical keyboard focus and live rendering
for public memory-only scratch text under [ADR 0064](../adr/0064-add-a-public-keyboard-editor-workspace.md). The Linux Antimatter copy remains the behavior
reference; its independently changing working tree is not modified by this gate.

## Preserve the qualified model

`editor_state`, `loaded_editor_state` and `opened_editor_state` keep their
existing one-entry undo behavior: a second changed insert fails until undo
consumes the entry. Their layout, constructors, error meanings and earlier
native/ELF proofs remain the reference for that profile. Saving never silently
clears undo or changes the current editor revision, selection or appearance.

The opt-in `repeated_opened_editor_state` owns an opened state and permits
consecutive changed edits. It deliberately retains **one immediate predecessor**,
including the predecessor's selection. A successful changed edit replaces an
older undo entry only after validating text, resulting capacity and revision.
`edit_effect::changed { discarded_undo }` explicitly reports that replacement.
This is a local retention policy, not a claim of unbounded undo, redo or
CodeMirror history parity. A caller must choose this model explicitly.

The implementation stages a copy of only the local editing state, then invokes
the existing insertion validation on that candidate. It publishes the candidate
only after success. Rejected edits preserve text, selection, revision, appearance,
undo, saved bytes and any pending save. A content no-op preserves the previous
undo entry and revision; as in the original model, it may collapse selection to
the end of the inserted range. `edit_effect::unchanged` refers to text content,
not necessarily caret position. Undo restores the immediate predecessor and
consumes the entry while advancing the revision; appearance remains unchanged.

The wrapper is neither `Copy` nor `Clone`. Its `state()` view is read-only. No
mutable underlying-state escape allows callers to replace the saved baseline
or fork a pending request. This is a safe Rust API, not a serialized layout.

## Saves retain exact identity

The wrapper delegates all save operations to the existing opened model from
[ADR 0056](../adr/0056-prove-task-bound-native-document-open-and-save.md).
Beginning a save copies the precise text/revision and reserves its request ID.
Further local edits cannot replace that pending snapshot. Only an exact
correlated acknowledgement advances the saved baseline and store version.
Acknowledging B after an edit to C saves B and leaves C dirty. Saving C next
can make C clean; undoing afterward is dirty relative to the saved C baseline.

An unknown outcome remains unknown while local editing continues. The exact
pending snapshot stays retained, a second save stays blocked and returning to
previously saved text cannot make an uncertain editor clean. A negative response
cannot resolve a request already marked unknown. Reopen/reconciliation requires
fresh authenticated service state; it is not inferred from text equality.

## Native repeated-save proof

`native_repeated_editor_test` selects an alternate client built with
`repeated_proof` and reuses the existing native durable runtime, copied routes,
startup descriptor, task ownership, checked copies and sector gates. There is
no new privileged operation, document wire version or disk format. The service
continues to own all format/mount/checkpoint policy over the temporary mechanism
specified in [ADR 0063](../adr/0063-prove-native-durable-document-storage.md).
The shared runtime emits its existing `kernel.native_durable_test` evidence;
the separately selected image and strict repeated-session host oracle establish
which application trace is required. Higher failure/relaunch/ELF profiles keep
explicit selection priority.

A fresh disposable extent starts with empty A at version one. A host challenge
B reaches only the initial editor and is constructed by three consecutive
inserts. While B's save is pending, replacing its first byte produces C directly.
The service acknowledges B, reads back B while C remains dirty, saves C, then
observes undo to B and a last-byte edit to D. Saving D advances content version
to four, crossing both checkpoint slots multiple times. Both userspace owners
retire before remount, then a new VM recovers D without receiving its expected
bytes. The host predicts packet contents, revisions, saved versions, media and
rendered pixels independently. Such a trace remains scripted; it does not
establish keyboard routing or interactive Antimatter execution.

The existing wire profile still admits one printable ASCII line, 31 text bytes,
and undo depth zero or one. These are fixture-local capacities. They introduce
no filesystem name, path or depth limit and do not become general editor limits.
Qualification evidence belongs in the
[Repeated Native Editing Log](../../notebook/Development/2026-10-04%20Repeated%20Native%20Editing%20Log.md).

## Live integration gate

Editor Lab consumes copied physical input and presents acknowledged complete
frames through the existing workspace. Focused editor routing prevents text keys
from triggering desktop shortcuts, handles input loss, and blocks physical
editing when the chosen text scale cannot fit. Legitimate edit rejection produces
canonical feedback while preserving local document state. The emitted workspace
has a qualified 61,240-byte conservative entry bound within its 64 KiB stack;
future changes require artifact-specific review.

The [Keyboard Editor Workspace Log](../../notebook/Development/2026-10-05%20Keyboard%20Editor%20Workspace%20Log.md)
records the 95-frame QEMU trace, existing workspace regressions, VirtualBox
initial-frame comparison and memory guard. Connecting a separately owned native
editor to the isolated durable service remains additional work. The co-located
public component has no save authority and is not independently isolated
Antimatter.

`local_editor_state` is the copyable scratch-only model used by that built-in.
It shares staged repeated insertion and adds atomic Backspace/Delete helpers,
preserving the original selection in undo. It carries no document identity or
pending save. Its compact desktop projection exposes text, caret, selection,
revision, dirty state, history depth and structured feedback. Ctrl+S explicitly
reports Save unavailable. Closing discards the scratch contents. The existing
opened models and durable service remain the reference for the next integration.
