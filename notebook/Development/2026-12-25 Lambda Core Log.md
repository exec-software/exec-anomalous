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
