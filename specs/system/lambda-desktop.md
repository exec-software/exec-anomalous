# Lambda desktop

[ADR 0185](../../docs/adr/0185-compose-the-uniscreen-from-desks.md) defines
the native desktop. Use the [shared vocabulary](../../docs/nomenclature.md#lambda-desktop)
in application kits, commands, accessibility descriptions and tests.

## One surface

The Uniscreen is the root canvas and the only native window in a desktop
session. Lambda builds its contents from live state. Choosing Canvas under
Settings → Appearance hides the instruments to preview the background.
Keep the desk, stage and selection intact and block input to hidden content.

The Linux preview offers Plain and, with the optional canvas provider,
Particle field, Image and Movie. The field reacts to pointer movement and
presses below the UNIBAR without taking focus or consuming input. It uses
software gradients if its shader is unavailable. The host supplies local
images and muted looping movies. The profile records the chosen mode.
Keep file paths and session handles out of the profile.

Reduced motion gives the field and movie a still frame. Use Plain if a
still is unavailable, a provider is missing or media cannot be decoded.
Preserve contrast, focus and input geometry through each transition.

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

## Free card geometry

Each free card owns a position and size on its desk. Drag the body to
move it or the lower-right grip to resize it. Capture the card, mode,
original rectangle and pointer anchor together. Preview from that anchor
and keep the top-left corner fixed during resize. Bound each dimension
independently so that the controls stay usable and the card fits its field.
Use the resulting rectangle for layout, resize limits and subsequent moves.
Snap uses the current dimensions of both cards and acts only on moves.

An instrument can choose a frame inside those bounds. Draw and hit-test
the same outline. For a tool drop, test the current instrument's frame
and preview the incoming instrument's frame. Leave excluded pixels
available to content underneath.
In the [development guest](../../docs/adr/0402-separate-reactor-navigation-from-placement.md)
Pointer cuts 40 pixels from the upper-right and lower-left corners.
Geometry, Session and Keyboard keep rectangular frames. The outline
follows the instrument through a change of card, resize or split.
The card's bounds and the instrument's semantic identity remain intact.

Release commits the final preview as one edit. A stationary gesture or
one that returns to the same rectangle preserves history. Escape, loss
of input or a desk switch cancels the preview. **Shift+Arrow** adjusts one
dimension of the selected free card while the desktop owns focus.
Stage, split and Wiring views keep their own geometry. **Home** reveals
the editable desk while retaining the stage. See [ADR 0254](../../docs/adr/0254-resize-free-cards.md).

The [development guest](../../docs/adr/0400-restore-two-uniscreen-desks.md)
restores the last verified arrangements of Workspace and Input together.
Both cards keep their free bounds under an active or held stage. Start on
Workspace with empty undo and redo histories. A saved pair contains no
pointer capture, preview, transient overlay or live application handle.

## Split dividers

A split starts centred. Drag the shared edge to resize the two panes
together. The grab can start on either side of the edge. Preserve that
offset through the drag and use the final pointer position on release.
Keep both contents readable and ignore motion parallel to the edge.
For **Split across**, use **Shift+Left/Right**. For **Split down**, use
**Shift+Up/Down**. These keys resize a free card when Home exposes the desk.

The divider belongs to one desk's temporary stage. **Home** holds its
position along with the two cards. Choosing a split again centres it.
**Collapse** discards the stage. A single card has no divider.
Escape, a desk switch, an output change or lost input discards a preview.
A cancelled or stationary gesture preserves the previous undo and redo
state. A guest resize consumes one stage edit. Hosted stages leave the
underlying Lambda document and its edit history untouched. Neither
presenter writes the split into free-card rectangles or a saved profile.
See [ADR 0266](../../docs/adr/0266-resize-uniscreen-splits.md).

## From Antimatter to the desktop

Antimatter's Lambda bar supplies the order and the interaction model. The
native host owns one compact row. The current application supplies its name
and contextual action. No application can replace the system tools or put
window management buttons on the Uniscreen.

| Group, from left to right | Behavior |
| --- | --- |
| Application and Home | The four loose cards stay in a fixed position as the owner changes. Home lights up when a stage is waiting to be restored. |
| Undo, Redo and Snap | Edits belong to one desk. Recheck authority when replaying an edit. Snap aligns facing edges during a move. |
| Split across, Split down, Collapse and Stage | Show the focused card with a neighbor, dismiss the arrangement or display a single card. |
| Application action and tabs | Show the selected desk's command and the desk strip. Give long titles spare space from shorter labels. |
| Desktop and Wiring | Name both layers. Keep the same geometry and selection as the person changes how they inspect the desk. |
| System tools | Keep the folded drawer, Activity, Terminal, Arrangements, Command palette, Reactor and Settings within reach. |

A stage is temporary. Home sets it aside and reveals the underlying desk.
Pressing Home again resolves the original cards by identity, even if other
cards have moved or an index has been reused. A lone survivor fills the
stage. With no survivors the desk stays visible. Collapse forgets the held
arrangement. These changes leave the edit history and permissions intact.

Use icons for system tools and the application's quick action. Keep names
on the application, desk tabs and Desktop/Wiring switch. Short dividers
separate groups, and the accent marks selection. On a narrow display move
overflow actions into the command palette and give Arrangements the full
list of desks. Keep one hit region per visible key. Cancel a pending press
or drag when the output changes.

An **elevated tooltip** appears after a short hover or immediately with
`/`. It names the control and can show its shortcut, current state and a
related action. For example, Settings offers **Personalize canvas**.
Keep the panel open as the pointer enters it and block clicks through it.
Left and Right browse controls, Tab selects the alternate action, Enter
activates and Escape dismisses. Reduced motion removes the transition.

The Dimension desk API returns the active tab, strip generation, layer
and folded drawer flag in one `describe_unibar` result. A host resolves
the application action locally and checks its authority before dispatch.
The strip generation tracks tab changes. Inlays, layer changes and output
resizes also invalidate pending control presses.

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

## Settings, commands and shortcuts

Settings opens on Appearance. Drawer controls placement. Shortcuts lets
people edit key assignments. Access offers the same consent sheet as Monitor.
Display reports the hosted surface size and the refresh rate when known.
The Linux preview identifies the first output as **Output 1**. Its size
tracks the window. Physical monitor discovery and mode changes remain
separate work.

Storage presents a scoped [cleanup review](filesystem.md#storage-cleanup).
Changing the selection or closing Storage cancels the pending review.
Applying a review requires a separate action. The profile can save an
off, daily or weekly system schedule. Never save the trash selection,
a live approval or an unspent ticket. A host without a private, locked
profile keeps these controls unavailable.

The command palette searches the actions available on the current desk.
Settings can limit the search to its own actions. Match all query words
across the title, group and keywords. Rank exact titles first, then title
prefixes, preserving catalogue order within each group. Resolve the chosen
ID again at dispatch. A result carries no executable code or authority.
Desk switches and individual shape inspections refer to live identities
and cannot become persistent shortcuts.

Each installed application can offer a command to create a personal
profile under its own package ID, independently of the active desk.
The command for a complete layout places its pieces on the current desk
in one undoable edit. Check available space for the whole layout first.
Neither operation grants access to a producer or connects its ports.

List stable commands in Shortcuts, including temporarily unavailable ones.
Search also matches the assigned keys. Validate all overrides together
against the host catalogue. Reject unknown or repeated IDs, reserved keys
and conflicting assignments without displacing an existing binding. A
cleared key stays unbound until reassigned or reset. Resetting a command
restores its current default. Show the effective binding in the palette
and elevated tooltips.

The focused control owns text entry and shortcut capture. Recording a key
must never run the command. Keep desktop shortcuts out of Terminal input,
name entry, Reactor search and consent. Saved connection review can open
Monitor access. Require an explicit choice before acting on a connection.
A held key must not activate a newly opened control.

## From a package to a workbench

An application ships a collection of functionality. Through Dimension it
declares module identities, available atoms, typed ports, commands and
optional preset views. A module may operate without a visible control.
A preset specifies an arrangement of atoms and molecules in the lattice.
A package can reproduce a familiar IDE layout while leaving its editor,
debugger and output individually available.

Reactor groups shipped views, personal workbenches and exposed tools
by application identity. Search across all three. Clicking an application
or pressing **Enter** on its row toggles its children. A **Desks** entry
switches tabs. Choosing a view places it on the active desk. Dragging
the application header onto a free desk uses the same shipped view
as **Default view**. Prefer the declared default and fall back to the
first shipped view. If there are no views,
offer the tools alone. A drop must fit and be authorized as one edit,
including when a one-card view also has an individual tool command.
Never infer package identity from a display title.

In the hosted Dimension SDK, `anomalous.reactor` exposes `palette_tree`.
It projects a typed tree from a live palette and the host's visible tabs.
The same tab can have distinct entries under **Custom views** and
**Desks**. Keep the nodes separate by ID and parent. The host owns
disclosure state, verifies the current target and authorizes each action.

The [booted Reactor](../../docs/adr/0402-separate-reactor-navigation-from-placement.md)
uses the built-in Workspace and Input groups. Each ships a free default,
one split and two tools. The **workbench strip** sits below the UNIBAR.
Selecting a desk tab changes which live composition is active. Selecting
a saved name on the strip applies a composition to that desk and keeps
the tab in place. Each desk remembers its workbench selection while the
service is running. Indicate a saved view only while the current layout
matches it. Keep a changed live layout independent until explicitly saved.

A project view is the workbench's starting arrangement. Each child view
captures another complete arrangement, including tools from either app.
The guest supports one optional project and two children per application.
Children can exist without a project. Keep child names distinct within
the app. Removing the project preserves its children. Removing a child
closes the gap in that app's strip. Neither operation alters the live desk.

Browsing, saving and cancelling leave desk history intact. Applying a
changed layout is one reversible desk edit. Restoring the
[Views library](../../docs/adr/0403-remember-reactor-views.md) makes
the names searchable without applying a layout. The separate
[Desks record](../../docs/adr/0400-restore-two-uniscreen-desks.md)
restores both live arrangements. The guest records composition and
geometry only. Native files retain their [single root and tags](filesystem.md)
regardless of where a view appears in Reactor.

The following workflow describes the full package model.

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

A saved connection records the chosen endpoints. Reading the source and
connecting it to a recipient are separate decisions. On reopen, show the
source, recipient and purpose before reconnecting. Allow a person to forget
the connection while access is off. Revocation clears live values on every
affected desk. Removing an endpoint drops its connection. Undo may restore
the card geometry without restoring the authority to transfer data.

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

Activity's **Shapes** inspector and the Dimension desk API share a read-only
snapshot of the active desk. Press `I` to browse shapes or use
`inspect atom-ID` in Terminal to inspect one. The snapshot identifies each
committed instrument by card, atom, module and package. It shows current
state, selection, stage membership and typed ports, and distinguishes
active wires from saved proposals. Inspection exposes no samples, grants
or executable handles.

Resolve IDs within the current desk and session. Refresh the snapshot on
each inspection. Access or feed freshness can change without a layout edit.
Browsing shapes leaves the selection, stage and connections unchanged.

The intended Atoma workflow is to place a report on the active canvas,
connect permitted data and update the report in place. A person can then
inspect its source and rearrange the same shape. A concurrent edit must
produce a conflict or a fresh preview. Do not apply a stale request to
another selection. A report carries data and conveys no authority to act.

Expose, emit, connect, use and act are distinct decisions under the
[transaction authority model](transaction-authority.md). A gesture,
accessible action and agent invocation share the same operation semantics.
The caller's own grants, attendance, classification and audit record apply.
A layout is portable without live handles or delegated credentials. An
unattended agent cannot authorize its own outgoing connection or export.

## Evidence and remaining work

The [Oculus host targets](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md) exercise Lambda's Ny
controller, Matrix geometry and a separate server-backed Antimatter surface
inside one native HTML control. The interactive Linux preview includes a
contextual UNIBAR, reversible single and split stages, independent desk
histories, a movable drawer with reduced motion and Activity, Settings and
read-only Terminal inlays. The Linux profile restores tab names, the active
desk, instrument order and geometry, canvas mode, theme, motion, drawer
placement and command overrides. Input captures, search text, history,
stages, grants and live handles stay in the session.
The Linux Wiring layer can connect Monitor's CPU or Memory output to
Signal's Peak input by pointer or keyboard. Dimension checks the two
published usage ports. Lambda checks the caller's authority. Peak displays
the latest value and a rolling maximum and mean. The profile stores the
endpoint pair and requests a fresh decision to reconnect. Time and
Workspace still expose no connectable ports.

The web smoke matches a synthetic agent's inspected note to its
visible editor and verifies its removal. The native command palette opens
Atoma's connection status. Authenticated Atoma actions on the native desktop
remain open. The [workspace launcher](desktop-launcher.md)
describes the older bounded guest experiment. The fixed
[Ny vessel](../../docs/adr/0183-qualify-ny-link-admission.md) exercises
link admission within its own fixture.

### Current guest profile

The opt-in [Uniscreen guest](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#boot-the-uniscreen-in-anomalous)
shares the Ny command names and default bindings and the Matrix stage edges.
It hosts two desks, each with two regions, in the existing workspace
development service. The Ny presenter handles selection, loose placement,
staging, the Reactor, the command palette, inspection and session settings.
It uses the service's copied input, idle, RGB8 row and exit rites. The host
adapter has no independent action catalogue. A lost input stream cancels
capture. The service submits a complete frame before waiting for more input.

Geometry, Session, Pointer and Keyboard are built in. The software canvas
responds to input. The 33-pixel UNIBAR groups arrangement tools, desk tabs,
layer selection and system actions. The guest Wiring view identifies the
source feeding each card. Editing connections, guest storage, media and
GPU shader providers, full semantic inspection, the server-backed HTML
control and authenticated agent dispatch remain open.

[Atom controls, Permissions and Tutor](../../docs/adr/0405-atom-controls-permissions-and-tutor.md)
share a visible action target. Pointer's cut corners and Session's
circular edge pass input through to lower cards. A control can own the
header, replace the face, overlay the card or occupy the Uniscreen. The
guest uses Keyboard search, inline replacement and desktop settings as
its initial examples. Reopen system applications in place unless a
supported Alt launch explicitly requests a temporary alternate.

The Permissions shield reviews agent state, workflow actions, data and
related settings. Scope a decision to the current subject, resource,
operation and lifetime. A stored layout, guide step, active search or
agent-selected link supplies no authority to approve a request. The
guest currently enforces local limits on scene readings and named view
edits. The hosted Monitor has its own explicit session consent.

Each desk retains one reversible change to placement, geometry or stage.
Commit a drag only on release. Snap affects a move, never a stationary
click. Resolve the thirteen editable bindings through one map for input,
conflict detection and hints. The [guest shortcut editor](../../docs/adr/0253-record-guest-shortcut-chords.md)
records one US base letter, number-row digit, slash or backtick together
with the Shift, Ctrl and Alt state. Reserve bare slash for exploration
and search, Ctrl+Shift+P for palette recovery and Ctrl+Alt combinations
for the host. A rejected chord leaves the existing owner and the edited
row unchanged. Identify the owner on conflict.

Delete during capture clears one override to an explicit unbound state.
Ctrl+Backspace or the row's restore control requests the catalogue default
through the same collision check. Require a distinct confirmation before
resetting the entire map, including when invoked from search. Both desks
share these changes until the guest service exits.

Use `key` followed by a space and one base key to find every modifier
variant in the current scope. The query `unbound` matches explicitly
cleared slots. A command with no editable slot is never an unbound result.

The [guest search](../../docs/adr/0251-scope-guest-command-search.md)
accepts 24 letters and spaces. **All** searches available commands,
**Settings** limits results to preference actions, and **Keys** searches
editable bindings independently of command availability. A binding result
selects its shortcut capture. It must never execute its target. A scope
change retains the query and resets selection. Show at most eight complete
rows per page. Match pointer and keyboard selection to the same ranked
list and recheck the result before dispatch.

Use **/** in Settings to find preferences and in Keyboard shortcuts to
find a binding. Within the palette it cycles scopes except immediately
after `key `, where it supplies the slash key. Escape or dismissal
outside the palette restores the originating Settings page and selection.
Shortcut capture takes priority over search.

The guest exposes [elevated tooltips](../../docs/adr/0249-explore-the-painted-unibar.md)
through hover, the fixed **/** key and **Explore UNIBAR** in the palette.
Keyboard exploration starts on Activity and wraps through the enabled
controls in paint order. A folded drawer joins that order immediately
before Activity. Tab selects the related action while exploring and
switches desks again after dismissal. Show the live binding on either
action. Hover and crossing delays consume completed idle waits and must
leave the input count unchanged.

The [guest drawer](../../docs/adr/0248-project-one-drawer-into-the-guest.md)
starts on the right at anchor 750. An edge handle and a folded UNIBAR
icon are mutually exclusive. The same drawer offers Reactor, Desks,
Canvas, theme switching and placement settings. In Settings, dragging
on a quarter-scale preview changes the edge and anchor together. The
slider adjusts the anchor alone. The slide preference applies only to
this drawer. These preferences last for the current session. A command
may appear in the menu and on the UNIBAR at once. Pressing one copy and
releasing over another must leave both inactive.

Guest **Card motion** starts on. Stage, split, Home and collapse redraw
the same instruments between arrangements. A reversal starts from their
visible positions. Keep direct dragging and keyboard sizing immediate.
A desk switch or an inlay ends the move. Turning off **Card motion** in
Canvas or command search applies to both desks for the session. It leaves
particle and drawer preferences alone. See [ADR 0268](../../docs/adr/0268-fit-guest-card-motion-in-the-workspace.md).

Particle motion defaults to paused. Expose the same toggle in Canvas,
command search and keyboard settings. Both desks share the session
preference. Idle steps change the field and advance a click ripple without
adding input events. Stop idle presentation on Plain, during pointer
capture, behind an inlay and in Wiring. See the
[motion decision](../../docs/adr/0247-advance-the-canvas-on-idle-wakes.md).

Oculus builds an ordered scene from the canvas, card groups, inlay,
UNIBAR, hints and pointer. Clip each group to its own bounds and apply
opacity once to its composed contents. The CPU rasterizes geometry and
proportional outline text into RGB8 rows. Keep the desk visible under a
modal inlay while suppressing input to the obscured cards. The
[renderer decision](../../docs/adr/0245-render-lambda-in-bounded-rows.md)
defines the blur boundary below Settings and the palette's dimming layer.

**Settings → Display** distinguishes the observed PCI adapter from the
renderer and the active scanout path. [Vesper Radeon](../../docs/adr/0243-separate-display-discovery-from-composition.md)
classifies a private, read-only observation. Ambiguous adapters stay
unassigned. [Vesper EDID](../../docs/adr/0246-observe-the-preferred-display-timing.md)
reports the first supported preferred timing separately from current
output. Display shows Unavailable for missing, invalid, unsupported or
ambiguous observations. Retain Threshold's framebuffer in every case. The profile
cannot change the video mode or program AMD hardware. It adds no public
Dimension API or new package grants.
