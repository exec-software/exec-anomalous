# ADR 0375 — Preview Ember tide within the workspace budget

Accepted 2026-12-30 for the booted Uniscreen.

## Context

The [original shader](0374-render-ember-tide-on-uniscreen.md) has one
colour scheme. A user choosing a backdrop needs to see it at desktop
size and be able to return to their original desk. The expanded Ny guest
and its renderer exceeded the 256 KiB workspace image budget when Clang
materialized full addresses throughout the guest.

## Decision

[Oculus v1-rc.4](../../oculus/docs/adr/0008-preview-ember-tide-before-applying-it.md)
keeps an editable copy of the palette, motion preference and phase.
**Tune Ember tide** gives the preview its own UNIBAR and timeline on
the same root surface. Apply promotes that copy to both desks for this
session. Cancel discards it. Desk geometry and card motion stay separate.

[Workspace v1-rc.8](../../vessels/workspace-service/docs/adr/0007-record-ember-tide-palettes.md)
and [Vesper Radeon v1-rc.13](../../vesper/radeon/docs/adr/0020-select-ember-tide-colours-in-the-paint-pass.md)
share the existing tag 4 base primitive. The third signed 16-bit field
selects Copper (0), Lagoon (1) or Iris (2). Keep Copper's original bytes.
The other two colours use the private drawing import
`exec_anomalous_vessel_workspace_ember_tide_palette`. The remaining
unused fields must be zero. Both the CPU rasterizer and compute pass
evaluate the submitted phase with fixed integer coefficients.

Keep the pinned assembler's large-model object for independent import
inspection. For the optimized Ny objects in the Uniscreen build, compile
the same LLVM IR with `-fpie -mcmodel=small`. A high fixed load address
is compatible with signed 32-bit instruction-relative references when
the target code and data are nearby. The static link resolves the
displacements. The workspace, including its SDMA entry when present,
still has to fit the existing image, data and stack layout.

## Consequences

The new preview can show the rendered frame before the user commits to
a source. Pausing or dragging holds that phase, including on CPU replay.
Earlier hosts that expect a zero third field cannot render the new
palettes. Deploy the three pins together.

Both optimized guest objects now rely on their static targets being
within range. A future layout that spreads them apart must revisit
this decision. Keep the existing checks on both sets of imports, on
register use and on the final static image. The build rejects residual
relocations, dynamic imports, GOT, PLT and TLS. No SDK or kernel change
is required.

## Verification

Run `./djinn run -- uniscreen-smoke` and `./djinn run -- uniscreen-sdma-guest-smoke`
to exercise the ordinary and queued links. Inspect the service with
`readelf -rW` and subtract the image start from the payload end in
`nm` output. The queued test build used 221,456 bytes before page
alignment and had no remaining relocations.

Run the linked and queued Uniscreen smoke and reference targets with
the matching renderer. Check the colours on both themes, a drag outside
the timeline, keyboard wrap, playback and cancellation. Force a queue
timeout at phase 511 on Iris. The restored CPU frame must retain its
colour, phase and resized card layout. Verify that the late reply is
ignored and a new session restores the original particle field.
