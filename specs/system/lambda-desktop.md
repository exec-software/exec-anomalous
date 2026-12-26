# Lambda desktop

[ADR 0185](../../docs/adr/0185-compose-the-uniscreen-from-desks.md) defines
the native desktop. Use the [shared vocabulary](../../docs/nomenclature.md#lambda-desktop)
in application kits, commands, accessibility descriptions and tests.

## One surface

The Uniscreen is the root canvas and the only native window in a desktop
session. Lambda builds its contents from live state. An image, shader or
animation can fill the canvas. Motion must respect reduced-motion settings.
A still or software-rendered fallback must preserve readable controls, focus,
contrast and input geometry when an effect is disabled or unavailable.
Background effects receive no application input.

The UNIBAR spans the top. It keeps the Reactor and system entries reachable
while the application section follows the active desk and focused module.
The tab strip selects one desk by stable ID. Each desk retains its own
lattice, selection and workbench. Two tabs may have the same title. Renaming
a desk changes its label. Saving a workbench profile records a reusable
arrangement. Switching tabs does neither.

A switch cancels unfinished captures, projects the destination and updates
the UNIBAR in one publication. A delayed release or command from an old
frame cannot operate on the new desk, even if both documents have the same
revision or the user switches back. Keep the active desk identity, session
generation and document revision with the presented controls. Recheck the
target and its availability at dispatch.

## Drawer placement and system inlays

Settings offers all four edges and an anchor along the chosen edge. Retain
the requested position when the drawer folds into the UNIBAR. Recompute
presentation from that preference after resize or a settings change. The
following convention makes “upper half” precise. Anchors run from 0 to 1000
inclusive, measured from the top on vertical edges and from the left on
horizontal edges. The midpoint belongs to the lower half.

| Requested edge | Anchor | Presentation |
| --- | --- | --- |
| Top | Any valid value | Integrated into the UNIBAR menu |
| Left or right | 0–499 | Integrated into the UNIBAR menu |
| Left or right | 500–1000 | Slides in from the chosen side |
| Bottom | Any valid value | Slides up from the bottom |

There is one drawer. Folding it into the menu preserves its contents,
ordering, accessible name and commands. Remove the independent edge trigger
and its hit region. Moving an open drawer must never leave two active copies.
Reject invalid preferences without losing the last usable placement. Offer
keyboard activation and an immediate transition when motion is reduced.

**Activity**, **Settings** and **Terminal** are system applications in the
UNIBAR. Activating an entry opens its inlay inside the same Uniscreen. An
inlay has its own focus and consumes input within its bounds. It leaves
the underlying lattice, profile and tab set intact. Dismissal restores the
prior focus if still valid. A repeated activation reuses the inlay. A desk
switch dismisses it and cancels captured input. Terminal still needs separate
authority for each operation. Its placement grants no execution rights.

## From a package to a workbench

An application ships a collection of functionality. Through Dimension it
declares module identities, available atoms, typed ports, commands and
optional preset views. A module may operate without a visible control.
A preset specifies an arrangement of atoms and molecules in the lattice.
A package can reproduce a familiar IDE layout while leaving its editor,
debugger and output individually available.

1. Open the Reactor and select an application. Choose a shipped view to
   place the developer's arrangement or inspect its pieces.
2. Create a personal profile under that application. Drag atoms from this
   or another package onto the desk. Offer the same placements by command.
3. In the wiring view select an output port and a compatible input port.
   Show direction, form, source, purpose, authority and expected effects.
   Validate each connection. Reject missing ports, ambiguous producers and
   incompatible forms. A loop requires explicit feedback semantics.
4. Name the workbench and save the profile. Reopening resolves the recorded
   module and port identities. Keep unresolved pieces visible and inactive
   until the user repairs them. Never silently bind by label or replay a grant.
   Editing a personal profile leaves the shipped preset unchanged.

For example, **3D image generation: Genhenna** could use an image importer
from GIMP, a generator and an exporter from X. The importer supplies an
image shape. The generator consumes it and produces a render. The export
connection describes a possible action. Sending a render still requires
approval under the applicable policy. These are example providers.

## Shapes for people and agents

A shape describes an identifiable item and the operations available on it.
It can represent a control, module, connection, report, data value or file.
The human rendering and the machine description refer to the same identity,
form, version, provenance, state and permitted operations. A file shape
binds to the [native object and version](filesystem.md). Its name, tags and
virtual folders do not determine its type or identity.

Agnes can place a report on the active canvas, connect permitted data and
update the report in place. A person can inspect its source, select the same
shape and change the arrangement. A concurrent edit must produce a conflict
or a fresh preview. Do not apply a stale request to another selection.
A report contains data, never implicit instructions to the host.

Expose, emit, connect, use and act are distinct decisions under the
[transaction authority model](transaction-authority.md). A gesture,
accessible action and agent invocation share the same operation semantics.
The caller's own grants, attendance, classification and audit record apply.
A layout is portable without live handles or delegated credentials. An
unattended agent cannot authorize its own outgoing connection or export.

## Evidence and remaining work

The [Oculus host targets](../../oculus/README.md) exercise Lambda's Ny
controller, Matrix geometry and a separate server-backed Antimatter surface
inside one native HTML control. The interactive Linux preview includes a
contextual UNIBAR, independent tabs, in-memory Reactor profiles, a movable
drawer with reduced motion and Activity, Settings and read-only Terminal
inlays. The web smoke matches a synthetic agent's inspected note to its
visible editor and verifies its removal. The [workspace launcher](desktop-launcher.md)
describes the older bounded guest experiment. The fixed
[Ny vessel](../../docs/adr/0183-qualify-ny-link-admission.md) exercises
link admission within its own fixture.

These paths do not yet form a production guest shell. Qualify persistent
profiles, a visual wiring editor, live system application providers, saved
drawer preferences, shader fallback and authenticated agent actions on the
same running desktop before claiming that integration.
