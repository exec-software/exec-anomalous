# ADR 0253 — Record guest shortcut chords

Accepted 2026-12-27 for the Uniscreen guest.

## Context

The [Keys scope](0251-scope-guest-command-search.md) could find any
editable command, but the editor replaced only its base letter. This
made the old modifier implicit. A person could neither free a combination
nor recover a single default. Resetting from search discarded every edit
immediately.

## Decision

Keep a single effective map in the [Ny guest model](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/src/oculus/guest/model.ny).
For each slot, zero inherits the catalogue, one explicitly clears the
binding and other values encode a six-bit symbol with three modifier
bits. Seven slots occupy the low 63 bits of each of two words. Use the
same action order as the existing Keys scope. The encoding stays private
to the running guest. It is never a persisted command identifier.

Capture the base key and modifiers from the same set-1 make. Check the
combination against all editable commands, including unavailable commands,
before writing a slot. A collision names the owner and keeps recording
open. Equal-to-default assignments return to inheritance. Check a single
restore exactly like an assignment. Resetting the whole map requires a
separate click or Y so repeating Enter cannot confirm the reset.

The [desktop contract](../../specs/system/lambda-desktop.md#settings-commands-and-shortcuts)
defines the command and focus rules. Capture consumes the combination
before dispatch. Keep bare slash, Ctrl+Shift+P and Ctrl+Alt combinations
reserved. In search, a single extra token represents a non-letter after
`key `. Its literal lives beside the query banks. The query limit stays
at 24 characters. Use the live map in both palette results and hints.

## Consequences

Both desks share the same overrides. Exiting the guest service drops
them. The profile covers US letters, number-row digits, slash and
backtick with Shift, Ctrl or Alt, including Ctrl+Shift and Alt+Shift.
Meta, physical layout selection and multi-step shortcuts need additional
input support. No kernel, vessel or public Dimension interface changes.
The thirteen slot IDs still fit the search masks through bit 62.
Confirmation and restore controls occupy private IDs outside the masks.

## Verification

Run `./djinn run -- uniscreen-shortcut-smoke` and `./djinn run -- uniscreen-palette-smoke` for the strict
VM tests. Run `./djinn run -- uniscreen-smoke` with `ANOMALOUS_QEMU_ACCEL=kvm`
and `tcg`. Check changed modifiers, a cleared palette, conflict-safe
restore, keyboard and pointer confirmation, and live UNIBAR and drawer
hints. The capacity test replaces the running event counter with Pointer
and restores the cursor position. That holds the backdrop steady for a
byte comparison of the initial frame and the reset of all thirteen rows.
