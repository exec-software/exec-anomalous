# Lambda on the Oculus host, 2026-12-25

## Ny desktop and Matrix composition

Used the separate host SDK built from NIL `68c2b8e` with exec-lambda
`9ee26f5`. All 16 standalone suites passed from a clean index export on
the historical and development runtimes. The combined consumer passed
28 checks with identical VM and native output. Replacing the pointer
inverse with truncation in a temporary copy failed the first-column,
release-offset and subpixel cancellation checks.

The reference renderer used a 1280 × 800 offscreen Linux nested display
and a fixed time of 10:10:38 UTC. Three actual dock presses produced
Clock, Session and Geometry. Moving Geometry advanced the revision from
6 to 7. The before and after frames each contained 76 primitives. Native
and VM PNGs matched byte for byte for each state and theme.

| Theme | Changed pixels | Missed by placement alone | Missed with instrument damage |
| --- | ---: | ---: | ---: |
| Dark | 8,524 | 259 | 0 |
| Light | 8,540 | 259 | 0 |

The missed pixels were the revision reading of a stationary Session card.
After the fix, the two dirty regions were (672,132,505,252) and
(691,416,486,240), given as left, top, width and height. This measures
one drag. The patch planner was checked separately against the 1,338-pixel
limit. No guest display submission is implied.

## One native browser control

The optional Dimension `anomalous.html` module used nil-web `3abefeb` and
nil-webview `63d3e49`. A private Xvfb session ran the GTK4 and WebKitGTK
provider. The same view loaded inline HTML and the NYHTML status template.
An escaped Unicode value produced no child element. Missing and out-of-root
templates left the original DOM in place. Native lowering of the template
cache still requires typed NIL global metadata.

The Antimatter Next working tree based on `ea442dad` contained the in-progress
Lambda renderer and Matrix backend. Checked a fresh renderer build as well
as the local dist build. The launcher verified a per-run readiness token,
opened the Lambda route and checked the mounted document, atom registry and
a read-only surface preference request in the WebView. The application
passed on the interpreter and compiled host client. A native child surface,
an authenticated page-to-host command bridge and guest hosting remain open.

## Guest admission

The unchanged Lambda edition produced 1,670,760 bytes of textual NIL.
The host bundle and interpreter agreed on a 41-line edition 2 report.
Anomalous's existing profile 47 (253,952-byte maximum) and profile 52
(425,984-byte maximum) both returned `manifest_edition` on the full input.
Those profiles cover other programs. The experiment establishes neither a
Lambda profile nor a reason to relax those checks.

A separate freestanding pane probe needed at least 24,598 executable bytes
before resolving allocation and runtime array helpers. The two-page vessel
fixture cannot host this code. Keep the bundled Lambda edition on its own
admission path. See Lambda ADRs 0014 and 0015.

## Wider validation

All 15 root smoke and exclusion targets listed in the repository guidance
passed, as did the Ny vessel smoke and 733 default kernel tests. The
all-features kernel run passed 886 tests. The full check stopped at xtask.
The graphical launcher lock test passed alone. Two unchanged Ny object
verifier tests still failed separately, covering symbol visibility and
message identity. The separate framework build had six failing checks
across repository policy, scalar contracts and secure hex, and six skips.

## A shared stage edge in the guest

The pinned freestanding compiler accepts a scalar Matrix paragraph shared
by the Oculus split layout and the vessel. For a 47-pixel stage starting at
−11, the middle third spans [4,20). The drawing run now calls that paragraph
for each boundary. The independent QEMU check still requires (4,7), 16 × 3,
all 144 RGB8 bytes, exit 44 and the existing 15 imports. The RX image was
6,726 bytes. The committed guest profile and kernel bounds are unchanged.

In a scratch build, truncating the width before scaling reduced it to 15
and failed the display call check. Shifting both edges right a pixel left
the payload length intact and failed the patch geometry check. Both errors
also failed the host Matrix check. This covers the scalar split in ADR 0182.
Full lattice tables and the server-backed renderer remain outside the vessel.

## A GTK4 child in the NIL UI window

The earlier top-level browser result is superseded on Linux x86-64. The
host SDK now uses NIL `d4441ae` from `feature/webview-ui-pane`. The original
framework checkout has separate development in progress. The first
framework change resolves same-named choice constructors within each book.
The second connects `webview.v1.mount` to a checked row or column and
retires the child when its UI owner is removed.

The companion revisions were WebView `90f953f`, nil-web `082af3a` and
Dimension `3f6b6e0`. The GTK4 4.14.5 and WebKitGTK 2.52.6 session used a
private Xvfb display. A direct provider check counted GTK windows before
and after mounting. There was one expanding WebKit child and no extra
window. Occupied slots, reuse, removal during navigation, stale handles
and a host-first close were exercised. The 17 existing provider cases
passed across text, binary, AOT and JIT with cleanup verified.

In both interpreter and native runs, isolated template rendering kept
Unicode model text escaped and the original DOM survived a refused load.
The server still uses its own template cache. Its 1,128 checks passed, and
a frozen-cache test saw the original include on the server while an
isolated render saw an edited include. The opt-in Dimension manifest
matched the checked exports and the Matrix example compiled to native code.

The actual Antimatter Next working tree based on `ea442dad` served
`/?surface=lambda`. After confirming application readiness and a successful
read through the same-origin bridge, the client inset the UI slot by 24
pixels, then restored it. Both clients observed a 48-pixel change in each
viewport dimension and the exact same Lambda root DOM object throughout.
A separate native run resized the 1200 × 780 window to 900 × 640, handled
the window manager close request and exited zero. The isolated profile
had no inference source configured. No inference or external service was
needed. The exec-lambda Core checks also passed against `e59f51e`.

The kit's vessel script ran against Anomalous `4a420e2` with the local
Dimension rite wrappers. QEMU confirmed all 144 bytes and released the
frames. The guest still has no browser engine or Lambda admission profile.

## Desktop input and build checks

On a private display, clicking the embedded command field and typing
`clock` filtered the live Lambda palette to **Place Clock**. The window
manager close request then exited normally. Clean exports of the Oculus
sources passed all 16 standalone Matrix suites with both SDKs. The kit
also passed its standalone export check without depending on pending
changes to its catalog or CLI.

Two Ny object regressions from the compiler rename were addressed in
`32230dd`. The synthetic object now has a symbol and relocation per pinned
import, and the normal-image check recognizes both the current NIL and
legacy Ny failure messages. The unchanged six-import startup profile and
the 15-import drawing profile are separate. The startup proof passed at
96 MiB and 320 MiB. The normal image passed exclusion.

The full Anomalous check passed through the kernel configurations,
including 733 default and 886 all-feature tests. It stopped at the
desktop launcher lock test. Holding a duplicate of the lock descriptor
reproduced the failure even in a single test process. `51e6f17` releases
the Unix file lock explicitly when the guard drops. The duplicate stays
open across reacquisition in the regression test, and closing it must
leave the second owner's exclusion intact. All 486 xtask tests, formatting
and xtask Clippy passed separately. The remaining build and lint steps
after xtask in the full target were not requalified in this run.

The NIL SDK ran 627 checks. After rerunning failures outside the private
display's restrictive file mask, 619 passed, two PostgreSQL checks were
skipped, and six failures matched the baseline. They concern repository
policy, the scalar contract, two unsupported-cast expectations, and the
Ny and Matrix secure-hex routes. The desktop, WebView and qualified enum
checks passed.

The 15 root smoke and exclusion commands and the Ny vessel smoke passed
in clean exports of the then-current checkpoint. The drawing evidence
above predates the later bonded IPC fixture at `5935c58`.

## One Uniscreen and a shared desk kit

The desktop and storage decisions are recorded in
[ADR 0185](../../docs/adr/0185-compose-the-uniscreen-from-desks.md) and
[ADR 0184](../../docs/adr/0184-one-root-and-tagged-files.md). The
[glossary](../../docs/nomenclature.md#lambda-desktop) distinguishes the
live desk, reusable profile, UNIBAR, drawer and system inlay.

Dimension `8e2b5cf` passed the source-only and kit CLI manifest checks.
Both Ny and Matrix desk consumers agreed across VM and native executions.
The seven public functions cover desk snapshots, contextual metadata,
placement and inlay labels. Command dispatch remains with the host.

Clean exports of Lambda `4d53730` and `8dc01fe` each passed 36 controller
and 49 Uniscreen assertions on the interpreter and the native backend.
Coverage includes a replayed release after switching away and back, an
unfinished Reactor drag, independent ledgers, refusing a two-instrument
layout at 63 of 64 slots, UTC day changes, personal profiles and hit
testing when a drawer moves into the menu. All 16 Matrix suites passed
without including pending edits to other lattice books.

The nested display used provider `f3a00b5` with its matching runtime
`2ec6407`. It presented 116 primitives on the initial frame. A private
1280 × 800 X11 session exercised the slide-out drawer, changed the right
anchor from 75% to 25% in Settings, opened the integrated drawer, named a
Time profile “3D image generation: Genhenna”, switched to Workspace and
queried its two cards through Terminal. The session exited normally.
That first preview was ephemeral. No wiring editor, external provider or
saved workbench was exercised in that session.

## A note shared by the agent harness and visible editor

The installed Antimatter server VM and its pinned standard library differed.
The old VM served the document but failed on `text.index_of_literal_from`
during the first edit. A minimal search reproduced the failure. Built
a separate local interpreter from the server's NIL pin `bbf824db`.
The launcher can use that interpreter independently of the client SDK.

Both embedded clients verified the same-origin bridge, resized the native
slot, kept the same root and exercised an isolated note. The page's ordinary
harness recorded two permitted, unattended arrangement decisions attributed
to the label Agnes. The inspected atom and the hit-testable editor agreed
on the unique text. Removal restored the original field. Only the private
smoke dismisses first-run setup and runs these operations. This exercises
an actor label and existing policy. It establishes no identity credential,
cross-package wiring, inference or guest browser support.


## Elevating the Antimatter bar and reopening desks · 26 December

The starting point was Antimatter's `lambda/ui/Bar.tsx`, its icons and
the Home behavior in `LambdaShell.tsx`. The UNIBAR keeps the application
name and Home on the left, followed by Undo, Redo, Snap and the region
controls. Desk tabs share the row with a contextual action. The two named
layers and system tools stay on the right. A system tool occupies the
Uniscreen as an inlay. The nested Linux host has no application window keys.

Dimension `a2695b2` adds `describe_unibar`. The desk contract, including
the detached tab and invalid-layer cases, passed for Ny and Matrix on both
host backends. Oculus `a299b60` passed the desktop tests with clean Lambda
sources at `4371f01` and `64ee88f`. A separate export of Oculus at that
checkpoint ran all 16 standalone Matrix proofs without local lattice edits.

The stage builds a temporary projection with Lambda's own split and
placement operations. Home resolves survivors by card ID after a removal.
The history test walks 50 undo and redo steps, checks that the current
policy survives replay, and compares magnetic drag previews with the final
placement. The desk checks include widths from 320 to 1920 pixels, release
across two copies of a command, and output changes during an active drag.
The VM and native binaries agreed on these checks and on the layout codec.

A private X11 session presented the single row, used both split directions
and Home, changed the drawer anchor from 75% to 25%, opened the Reactor,
named a personal Time profile “3D image generation: Genhenna” and added
Calendar. Terminal reported two cards on Workspace. After returning to
the personal tab, exiting and launching again, the same title, Calendar
geometry, selection and folded drawer were visible. Durable storage uses
the safe VM. Its tests used separate processes and exercised exclusion,
unsafe paths, missing files, changed snapshots and torn inactive writes.
The tested native backend still lacks the binary `text.from_bytes` path
used by the settings store. The profile never restores a grant.

The separate native HTML control passed the resize and agent-labelled
note checks again in both modes. The desktop Wiring layer inspects
instrument identities. Port editing and a shared running guest session
remain open.

## Connecting Monitor to Signal · 26 December

Oculus `d820d51` adds the first live connection in the Linux Uniscreen.
The host checks installed declarations with Lambda's registration adapter
and Dimension's application contract. Monitor publishes aggregate CPU and
memory usage. Signal accepts one source per Peak input. Connection uses
Lambda's existing decisions for expose, emit, connect, use and act. The
user can place the pieces individually in the Reactor or open the System
usage arrangement. No additional Dimension entry point was needed.

At `8d58cf1`, a clean source export with Lambda `fd51402` and Dimension
`a2695b2` passed the 16 standalone Matrix suites, Lambda controller, desks,
history, stage, layout, Wiring and profile checks. The VM and native
Wiring runs exercised a hand-built Signal profile with Memory from Monitor,
two recipients, independent review by pointer and keyboard, stale data,
reduced motion, removal and Undo. The layout reader accepts version 1.
Version 2 stores the endpoints in each desk's saved card order. Separate
safe VM processes verified autosave on a connection-only edit, reopen
without grants or samples and forgetting a connection while access is off.

The one-frame Linux checks presented 230 primitives on the ordinary desk
and 207 on System usage. A separate 1280 × 800 X11 run used private profile
storage and copies of the installed Monitor and Signal 1.0.0 packages.
There was no subscription on entry. Approving Monitor produced a 24-byte
sample. Dragging CPU to Peak showed current, maximum and mean usage.
Stage kept the same input. A fresh process reopened with one saved pair,
no readings and access off. Authorizing the source left Peak idle until
explicit reconnection. Revocation removed the sample. Both exits removed
the private mailbox and stopped the supervisor.

These checks cover the two known Linux package bindings. Other shape
types, an authenticated agent acting on this desk and the full guest
desktop still need integration.

## Canvas and control surfaces, 26 December

Anomalous `977b2de` connects the Uniscreen to the optional Linux canvas
provider in display `baa82c5`. The field follows the particle motion,
proximity links and pointer waves in the Execute site source. GLES2 shades
the light and bloom. Cairo draws the fine lines, nodes and controls and
supplies gradients when EGL is unavailable. Only a session handle crosses
the display boundary. Layout version 3 adds one byte for the selected
source. Older layouts keep Plain. Paths, pixels and executable code stay
out of the layout.

The UNIBAR presents system tools and the active application's quick action
as glyphs. A tooltip can add state and a secondary action. The pointer can
cross a neighboring key briefly while moving diagonally into that action.
Activity, Terminal and the in-process inspection call share Dimension's
desk snapshot from `7368412`. A live CPU to Peak wire was visible from
both endpoints. Restart preserved the proposal with access off. Revoking
access after reconnection removed the sample and the host released the
mailbox on exit.

A clean export with Dimension `86a07cd`, Lambda `ffa31a5` and display
runtime `b13a6bd` passed the 16 standalone suites plus Lambda, desks,
stage, history, Wiring, layout, profile, inspection and canvas checks.
The ordinary desk, Wiring and Canvas presented 234, 225 and 179 primitives
respectively. The standard nested provider also presented the ordinary
desk. The display checks covered nested Linux, simulated KMS, Matrix and
Canvas. The Canvas suite also passed with EGL unavailable.

On a private 1280 × 800 Linux display, independent captures changed during
particle motion and looping WebM playback. They matched byte for byte with
motion reduced. A JPEG choice reopened unchanged. An invalid picture kept
the Plain fallback visible under the pointer. Reselecting the icon loaded
the repaired picture in the same session. The media paths are host inputs
until a native picker is available. The built-in field is the only shader
choice. The guest and authenticated Agnes report placement remain open.

## Commands, Settings and keyboard input, 26 December

Oculus `62addd7` and `1b94439` use the command and binding API from
Dimension `7b0d554`. It is included in SDK candidate `4e9dba0`.
The Linux preview has 58 configurable commands, plus targets for the
other open desks and individual placements. A query filters detached
descriptions. Invocation checks the current desk again. The host still
owns the handlers, package registration, consent and link review.

The command tests distinguished placing Calendar from inspecting atom-2.
From Time they created a Workspace profile, named it, placed the pair
from Time and undid both placements in one edit. A dormant Monitor
shortcut had no effect until the package was installed. Using it then
placed the instruments with access off. Modified Return could neither
authorize a producer nor reconnect or forget a saved link.

On a private Linux display, assigning A to Settings exposed the Activity
conflict. Ctrl+J opened Settings after a process restart. Resetting that
key restored S. The layout tests cover version 4, versions 1–3 with
defaults, duplicate IDs, invalid assignments and the size of a full
four-desk record with every command overridden. The SDL provider has no
per-keyboard identity. A held key is tracked by keycode across devices.

A clean export with Dimension `4e9dba0`, Lambda `c6ee778`, display
`baa82c5` and runtime `b13a6bd` passed the 16 Matrix suites and ten
host suites. The desk, Wiring and Canvas previews presented 234, 194 and
179 primitives. The standard nested provider also presented the desk.
With Lambda `ffa31a5` the command and Wiring tests passed again in the
strict VM and native executable. The nested display presented 234
primitives using that version's vector scene storage.

The [display note](2026-12-26%20Display%20Path.md) separates the nested
provider's measured output from future hardware controls. The guest
desktop, a physical AMD display driver and arbitrary third-party command
handlers remain open.

The 15 separate OS validation targets passed on the starting tree.
The unchanged `make check` recipe reached the Linux loader guard with
the installed interpreter and libc differing from the pinned inputs.
The [retained fixtures](2026-11-20%20Source%20Debug%20Metadata%20Log.md)
matched all three reviewed digests. With the desktop changes in the
validation tree, the loader image and the rest of the recipe passed in
resumed runs, including a restart at the interrupted kernel Clippy job.
No expected digest or host package changed.
