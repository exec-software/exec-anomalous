# ADR 0402 — Separate Reactor navigation from placement

Accepted 2027-01-01 for the x86-64 development desktop. Revises the
application header and session slots in [ADR 0401](0401-browse-applications-on-uniscreen.md).

## Context

Workspace and Input each name both an application and a desk. Choosing
an app to inspect its tools could replace a carefully arranged pair of
cards. One unnamed slot per app also made it hard to compare layouts.
On the desk, a rectangular hit target could intercept a gesture in a
visible gap at the corner of a widget.

## Decision

Open Reactor with both applications folded, focus on the app matching
the active tab and **Desks** expanded. Clicking an app or pressing
**Enter** toggles its branch. A desk entry switches tabs. A view applies
to the active tab. For example, choosing Input's **Default view** while
on Workspace puts Pointer and Keyboard on Workspace. The Input desk
retains its own arrangement. The top-level **Surfaces** links to Wiring,
Activity and Canvas stay visible when **Desks** folds. Expanding an
application uses that space for its views and tools.

Dragging an app or its default view ten pixels exposes the free desk.
Preview both cards at the constrained drop position. A tool targets one
card. Returning to the drag origin or cancelling capture leaves the
composition intact. Commit a changed layout as one reversible edit.
Reapplying an unchanged free layout or moving focus alone preserves redo.

Oculus keeps up to two named custom views per built-in app for the life
of the desktop service. Each stores the current pair of desk words and
a name of up to 20 ASCII letters, digits and spaces. Compare names
without regard to case within each app. Saving a view leaves the active
composition unchanged. Applying it goes through the normal desk edit
path. Only committed desk arrangements enter the [Desks record](0400-restore-two-uniscreen-desks.md).

Let an instrument choose its frame within the existing card bounds.
Pointer cuts 40 pixels from the upper-right and lower-left corners.
Painting and hit testing use the same row spans. For a tool drop, test
the current instrument's frame and preview the incoming instrument's
frame. The other two corners retain their registration marks and the
lower-right resize grip. Other instruments default to a rectangle.

## Consequences

The guest keeps the existing display primitives, input rites and
36-byte desk record. Each Pointer frame uses 81 fill rectangles and six
edge marks regardless of size. The current options are a rectangle or a
pair of opposing chamfers. Arbitrary contours need further renderer work.
Session names disappear on exit, even when the applied arrangement
survives relaunch. The guest uses two built-in app groups. The hosted
Dimension SDK separately projects typed nodes from its catalogue and
visible desk tabs. Hosts recheck availability and authority at dispatch.

## Alternatives

Keeping a small disclosure target beside the default action let a missed
click replace both cards. Painting over a rectangular card to imitate a
cutout would obscure content underneath. Persisting a named library
would need its own identity, lifecycle and storage contract beyond the
current pair of desks.

## Verification

- Run `./djinn run -- uniscreen-card-smoke` and
  `./djinn run -- uniscreen-palette-smoke` for geometry, names and search.
- Run `./djinn run -- uniscreen-smoke` for the booted input trace. Its
  Reactor case checks two named views, overwrite cancellation, preserved
  redo, cut corners, drag capture, split placement and both desk switches.
- Run `./djinn run -- uniscreen-queue-reference` for the shared search,
  placement and undo checks, followed by queue withdrawal and CPU replay.

In a separate QEMU/KVM comparison, the full Reactor case presented 174
frames on each path. All 42 captured RGB8 scanouts matched byte for byte
between CPU and the Mesa reference queue. See the
[guest controls](../optional-runtime.md#reactor-toolbox) and the
[desktop contract](../../specs/system/lambda-desktop.md#from-a-package-to-a-workbench).
