# ADR 0374 — Render Ember tide on Uniscreen

Accepted 2026-12-30 for the booted Uniscreen canvas.

## Context

A live desktop shader has to share the canvas with cards, inlays and
the UNIBAR. The renderer can [retire during a presentation](0373-show-the-live-uniscreen-display-path.md).
A GPU clock would lose the visible phase on CPU replay. Sending a picture
of the canvas with every scene would exceed the queue budget.

## Decision

[Oculus v1-rc.3](../../oculus/docs/adr/0007-select-a-built-in-canvas-shader.md)
owns the selection, theme and 512-step phase in Ny. Search for
`shader` or choose **Canvas → Ember tide**. The setting applies to both
desks for this session. Motion starts paused. The remappable motion
command controls both Ember tide and Particle field. Dragging, Wiring
and open inlays hold the phase. Plain needs no animation wakes.

Allow one private workspace import,
`exec_anomalous_vessel_workspace_ember_tide(phase, light)`.
[Workspace v1-rc.7](../../vessels/workspace-service/docs/adr/0006-replay-the-ember-tide-canvas.md)
records a single 12-byte command before any other drawing in the
implicit base. Tag 4 carries phase 0–511 and theme 0 or 1. Remaining
fields must be zero. Reject a duplicate, misplaced or malformed record.
Paint the click ripple, glass, cards and controls through the usual layers.

Keep the integer row calculation in the existing Rust rasterizer so
both replay and the independent CPU reference use the same primitive.
[Vesper Radeon v1-rc.12](../../vesper/radeon/docs/adr/0019-render-ember-tide-as-a-canvas-source.md)
evaluates it in the hosted compute shader. Neither renderer advances
time. This adds no kernel interface, device grant or shader upload.

## Consequences

Ship all three pins together. A host needs the new decoder to render
this source. A retired queue can replay the submitted phase immediately
on CPU. CPU rendering costs more than a flat fill. Particle field stays
the default and a fresh session restores it. The current source list
only admits built-in effects.

## Verification

Run `./djinn run -- uniscreen-smoke` for selection, both themes, the
second desk, motion, pausing and idle suppression. Compare CPU, Mesa
and Radeon with `uniscreen-radeon-reference`, `uniscreen-radeon-smoke`,
`uniscreen-queue-reference` and `uniscreen-queue-smoke`. Run the queue
checks with KVM and TCG. Force a timeout on entry to Display with
Ember tide selected. Check the replayed background and resized cards,
the changed transfer indicator, the late reply and a fresh desktop.
