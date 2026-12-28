# ADR 0254 — Resize free cards

Accepted 2026-12-27 for the guest and hosted Uniscreen.

## Context

Lambda already defines a free card resize gesture and a keyboard operation.
The guest stored only two positions per desk and always painted 430 × 398
pixels. Its move bounds and snap offsets assumed that size. Hosted Oculus
also needed to route the keyboard gesture and build against Lambda versions
on both sides of the move from a fixed strip to a measured UNIBAR.

## Decision

Use the [free card contract](../../specs/system/lambda-desktop.md#free-card-geometry).
The lower-right grip selects resize at press time. Compute each preview
from the original point, including the final point on release. This lets
the pointer travel past a limit and reverse without losing its grab offset.
Both pointer and Shift+Arrow apply the same bounds. Moving a card uses
the two actual widths when aligning adjoining edges.

In the [guest](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/src/oculus/guest/card.ny), pack each rectangle
as four ten-bit pixel values for the fixed 1024 × 768 output. Keep the
existing free margins. Require at least 235 × 230 pixels and use ten-pixel
key steps. The [Ny presenter](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/src/oculus/guest/main.ny) uses
the same pair of words to switch desks and replay a layout. The first
holds a rectangle and the existing eight bits of composition state. The
second holds the peer rectangle. Each desk has one reversible edit, so
the undo and redo directions share that second history word.

In the [hosted Uniscreen](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/src/oculus/lambda/uniscreen.ny),
route Shift+Arrow through Lambda's existing `desk_resize` and history
path. Lambda measures the desktop in thousandths. Its minimum is 235 × 230
in those units and the step is ten units. Select the appropriate strip
hit test at build time. Both presenters keep the same input controller,
policy checks and saved rectangle format.

## Consequences

The two systems use the same gestures and different coordinate spaces.
The guest retains sizes until its desktop service exits. The hosted profile
persists committed rectangles. A temporary stage never overwrites them.
The guest packing depends on its fixed output size. A future larger
logical surface must revisit that encoding before it can exceed 1023 in
any field. No new public API, file format or display driver is required.

## Verification

Run `./djinn run -- uniscreen-card-smoke` for geometry limits and unequal-width
snapping. Run `./djinn run -- uniscreen-smoke` under KVM and TCG for real guest
input, clipping, cancellation, stage retention and pixel replay.
Run `./djinn run -- oculus-lambda-smoke`, `./djinn run -- oculus-desks-smoke`
and `./djinn run -- oculus-profile-smoke`
with both Lambda source layouts. Verify capture and release separately,
including a different final pointer position, and reopen the hosted
profile in a fresh process. The [Oculus guide](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md)
lists the controls and build dependencies.

The [gesture replay](https://github.com/exec-software/exec-anomalous-tools-lambda-gestures/blob/main/README.md) has fixed
strip coordinates and expected card IDs. Compile its live experiment
with the legacy dock adapter and a matching Lambda version. The measured
UNIBAR dispatches actions outside that replay's input path, so its
gestures are checked by the hosted desk tests.
