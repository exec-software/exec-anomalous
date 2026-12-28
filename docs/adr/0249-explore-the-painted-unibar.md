# ADR 0249 — Explore the painted UNIBAR

Accepted 2026-12-27 for the Uniscreen guest.

## Context

People need to discover the actions behind the UNIBAR icons with either
a pointer or a keyboard. The set of controls changes when a desk gains
history, a stage opens or the drawer moves. A separate navigation list
would have to duplicate those rules. A hover delay also needs to work on
a stationary canvas where the presenter normally blocks on input.

## Decision

Register each enabled control once during paint. Use its rectangle for
pointer hits and pass its identity and bounds to the [Ny tooltip
controller](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/src/oculus/guest/tooltip.ny). Retain the focused
control, its neighbours and the two ends for wraparound. Clear focus when
the control disappears. This takes constant space and follows the actual
desk even when its tools change.

The **Explore UNIBAR** palette action and the fixed **/** key start on
Activity. Show the current binding and a short fact where available.
Left and Right visit enabled controls. Tab switches between the primary
and related action when both exist. Enter invokes the selected command
through the normal dispatcher. Escape dismisses this layer first.
Keep the palette shortcuts available while exploring.

On the pointer path, give the tooltip body its own inert hit region and
paint the related action above it. Preserve the command and origin checks
from [the drawer](0248-project-one-drawer-into-the-guest.md). Recheck the
pointer on release even if motion stopped during capture. Opening an
inlay, changing desks and losing the input stream clear the interaction.

Use the [existing idle wait](0247-advance-the-canvas-on-idle-wakes.md).
Allow 32 completed idle wakes for hover and 18 to cross neighbouring
icons on the way into a panel. A partial countdown on a still canvas
needs no presentation. A moving field samples the countdown at its
existing cadence and can lift the title into place. Keep the hit regions
fixed. Keyboard entry is immediate.

## Consequences

The delay varies with input and interrupt delivery. Continuous input can
postpone a hover. An open stationary tip on a paused canvas returns to
blocking input. Waiting contributes no user events. This is guest UI
state. The only Rust change lists the Ny source in the existing image
builder. The vessel interface, rights and public Dimension API stay
unchanged.

## Verification

Run `./djinn run -- uniscreen-tooltip-smoke` with the host NIL SDK to check focus,
removal, wraparound, timing, crossing, animation and all 1,024 horizontal
anchors in the strict VM. Run `./djinn run -- uniscreen-smoke` with
`ANOMALOUS_QEMU_ACCEL=kvm` and again with `tcg`. The guest tests exercise
palette discovery, disabled controls, the folded drawer, alternate actions,
cancellation, idle input accounting and the release position in scanout.
