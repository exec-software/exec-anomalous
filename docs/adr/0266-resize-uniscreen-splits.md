# ADR 0266 — Resize Uniscreen splits

Accepted 2026-12-28 for the guest and hosted Uniscreen.

## Context

[Free cards](0254-resize-free-cards.md) can change size. Staging two
cards still gave each half the available space. A calendar beside a
clock is one case where that leaves the calendar short of space. A user
should be able to widen it and still return to the original free desk.

## Decision

Keep a single divider with each desk's temporary stage. Both presenters
implement the [same gesture](../../specs/system/lambda-desktop.md#split-dividers).
Home holds the divider with the pair of cards. Choosing a split starts
the pair at the centre again. A fresh session starts with no held stage.

[Oculus ADR 0002](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/d91dafb675bed4d1835588ce7a699cb003db5854/docs/adr/0002-adjust-split-stages.md)
describes the guest snapshot and the conversion from hosted pointer
coordinates to a Lambda split fraction.

## Consequences

Both presenters keep the existing free-card rectangles and profile
format. The guest can undo a divider change with the other stage edits.
Hosted undo still belongs to the underlying Lambda document. On the host,
selecting the split again is the quick way to restore equal panes.

## Verification

Run `./djinn run -- uniscreen-card-smoke` and `./djinn run -- uniscreen-smoke`.
The [QEMU test](../../scripts/uniscreen-smoke.py) checks both pane edges,
including a release whose last motion arrives with the button event.
Compare the divider frames with `ANOMALOUS_QEMU_ACCEL=kvm` and
`ANOMALOUS_QEMU_ACCEL=tcg` using separate `ANOMALOUS_UNISCREEN_CAPTURE`
directories. Run `./djinn run -- oculus-lambda-stage-smoke` and
`./djinn run -- oculus-desks-smoke` to check hosted placement and input.
