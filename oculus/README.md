# Oculus

Oculus is the pre-alpha Matrix composition layer for the
[Uniscreen](../specs/system/lambda-desktop.md), the single root desktop
surface in Anomalous.
It resolves the lattice into output pixels, routes input in paint order and
plans bounded redraws. A Ny adapter connects it to Lambda. The Linux host
can exercise the desktop model or open the full server-backed application.

## Choose a host target

Run these commands from the Anomalous repository root.

| Command | What happens |
| --- | --- |
| `make oculus-all-smoke` | Rebuilds as needed and runs all 16 standalone Matrix suites. |
| `make oculus-lambda-smoke` | Compiles the real exec-lambda controller and scene builder with Oculus, then compares interpreter and native results. |
| `make oculus-desks-smoke` | Compares desk, Reactor, drawer and inlay behavior in the VM and native executable. |
| `make oculus-lambda-stage-smoke` | Checks vertical and horizontal splits and Home after edits and removals. |
| `make oculus-history-smoke` | Checks snapping, replay authorization, revision limits and undo branching. |
| `make oculus-layout-smoke` | Compares VM and native layout round trips and malformed record handling. |
| `make oculus-profile-smoke` | Reopens private host profiles in separate safe VM processes and verifies lock and corruption handling. |
| `make oculus-uniscreen` | Opens the Ny desktop preview in a single resizable Linux display. |
| `make oculus-uniscreen-smoke` | Presents one Uniscreen frame through the nested display provider and exits. |
| `make oculus-canvas` | Builds the optional Linux provider and opens the full canvas with its controls. |
| `make oculus-canvas-preview-smoke` | Presents a canvas frame without opening a profile. |
| `make oculus-canvas-smoke` | Compares VM and native control, fallback, staging and tooltip behavior using synthetic handles. |
| `make oculus-inspection-smoke` | Checks shape identity, selection, port state and saved wires through Activity and Terminal. |
| `make oculus-wiring` | Reopens a personal desk with Monitor and Signal, or places them on a new System usage desk. Access starts off. |
| `make oculus-wiring-smoke` | Uses deterministic samples to check Reactor composition, grants, live readings, staging, disconnect and revocation in the VM and native executable. |
| `make oculus-wiring-preview-smoke` | Presents one frame with installed packages or the ordinary desks if unavailable. Skips the profile and the Monitor supervisor. |
| `make oculus-lambda-web` | Starts Antimatter Next, verifies its readiness token and mounts Lambda as one native Dimension control inside a NIL UI window. |
| `make oculus-lambda-web-smoke` | Runs the browser client under the interpreter and as a native executable against an isolated server profile. Both must see a mounted Lambda document, registered atoms and a response from the same-origin API. Both resize the control, preserve the document and verify an agent-labelled note in the policy ledger, machine inspection and visible editor before removing it. |

The interactive targets use a graphical Linux session. The display smoke
tests can run under Xvfb. The web smoke disables the keyring and keeps the server out of the user's
inter-instance relay. An interactive launch uses a separate persistent
`oculus-lambda` profile under the XDG data directory by default. Set
`ANTIMATTER_STATE_DIR` to choose a different profile. Closing the native
window stops the server started by that launch.

## Try a workbench

Run `make oculus-uniscreen`. The [Uniscreen](src/oculus/lambda/uniscreen.ny)
starts with the Time and Workspace presets on first use. Their top commands
add Clock and Geometry respectively. To combine pieces, open **Reactor**, choose
**Workspace**, select **+ New profile**, type a name and press Enter. Open
**Reactor** again and choose **Time**. Drag Calendar to the desk. Go back
to **Workspace** to add Geometry. Its personal profile entry takes you back
to that live arrangement.

| Control | Action |
| --- | --- |
| Tab or Shift+Tab | Switch desks. In Wiring, Tab visits ports and Shift+Tab switches desks. A switch cancels any unfinished drag. |
| R | Browse the Reactor. Type to search, use arrows to select and Enter to open or place. Drag a package to place its layout. |
| Home or H | Set the full-screen arrangement aside. The four loose cards light up. Press again to return. |
| Split across or Split down | Show the selected card and a neighbor side by side or stacked. Stage shows one card. Collapse returns to the desk. |
| Undo and Redo | Walk this desk's last 50 edits. Selecting a card and changing the stage leave history alone. |
| Snap | Align facing edges while dragging. The cards remain independent. |
| Desktop and Wiring or W | Show content or work with its ports on the same desk. Time and Workspace offer inspection only. |
| P | Review Monitor access. Settings and the Monitor cards open the same sheet. |
| Arrangements | Switch by full name, rename a desk or create one. |
| Commands or K | Show desk actions, including those that do not fit on a narrow bar. |
| N or + | Add an empty personal desk under the current application. |
| E | Name the active workbench. Enter applies and Escape cancels. |
| A | Show Activity with this desk's card count, revision and permission decisions. |
| I | Inspect the current desk's shapes. Left, Right and Tab browse without moving the selection. |
| / | Explore the UNIBAR. Left and Right move focus. Tab or Down selects a related action when available. Enter activates it. Escape dismisses. |
| S | Open Settings. Select an edge and adjust the anchor with − or + in 25% steps. Left and right arrows also move the anchor. |
| C | Open Canvas from the desk or Settings. Escape or Enter returns to the same arrangement. |
| D | Toggle the drawer. Upper placements fold it into the UNIBAR. Settings can disable the slide animation. |
| Backtick | Open a read-only Terminal. Try `shapes`, `inspect atom-2`, `cards`, `desk` or `clear`. No host commands run. |
| Escape | Dismiss the active inlay, go back in the Reactor or cancel a drag. |
| T or Q | Toggle theme or exit while the desk has focus. |

The two shipped presets leave space for two personal desks in the preview.
The kit itself has no four-tab limit. Name entry accepts ASCII letters,
digits, spaces, hyphen, period and colon up to 44 characters. Hover over
a key for 320 ms to see its name. Some tooltips also show current state and
a related action. For example, move from Settings into **Personalize canvas**
or from Activity into **Inspect shapes**. Clicking the original icon still
opens its usual inlay. The **Stage** and **Split** controls present temporary
views. Use **Home** to edit the free desk while holding a stage. Session
readings on a stage describe that temporary layout. Activity reports on the
underlying desk.

### Personalize the canvas

Run `make oculus-canvas` or press **C** on a desk. The controls sit along
the bottom. The desk and stage stay in place while the preview hides them.
The four source keys follow the icons from left to right.

| Key | Effect |
| --- | --- |
| 1 | Plain uses the theme's field color. |
| 2 | Particle field responds to pointer motion and clicks. Try it on the open canvas. |
| 3 | Image fills the output with a centered crop of the supplied picture. |
| 4 | Movie loops local video silently. |
| T | Switch the whole surface between dark and light. |
| M | Reduce motion or resume it. The field and movie use still frames when motion is reduced. |

On Linux, supply a picture, a movie or both when starting the preview.
Use absolute paths to trusted local regular files. The provider recognizes
content from the file itself, so names can be extensionless.

```sh
OCULUS_IMAGE="/absolute/path/to/picture" OCULUS_MOVIE="/absolute/path/to/movie" make oculus-canvas
```

These paths belong to the host session. Only the mode, theme and motion
preference are saved. A source without a handle is dimmed. If decoding
fails, the desk stays usable on Plain. Reselect the icon to retry a repaired
file. New profiles prefer Particle field. Older profiles keep Plain until
you choose a different background. The provider supplies the shader. A
profile cannot install shader code.

### Inspect a shape

Press **I** to see the selected shape's name, module, desk-local identity
and current state. A connected Peak shows the route from its source.
The inspector, Terminal and the host's `inspect_screen` function read the
same Dimension snapshot. It contains typed ports and connection metadata.
It grants no access to a feed and contains no samples. Recheck the current
desk and its generation before using an atom ID.

### Connect two packages

Run `make oculus-wiring` with the approved Monitor and Signal packages.
You can also choose **+ Usage desk** under either package in the Reactor.
To compose it yourself, open **Signal** and choose **+ New profile**.
Name it, add **Peak**, then drag **CPU** or **Memory** from **Monitor**.

1. Open **Wiring**. Press **P** to review access to aggregate CPU and memory
   usage. **Keep off** is the default. Choose **Allow this session** if you
   want readings. With the keyboard, press Tab and then Enter.
2. Drag the output beside CPU or Memory to the input beside Peak. You can
   also use Tab to choose an output, Enter to select it and Enter again to
   connect the highlighted input. Escape cancels a loose end.
3. Peak shows the current reading and the maximum and mean over the last
   30 seconds. Only samples delivered after connection count. **W** returns
   to the desk. Stage and Split keep displaying the same readings.
4. Click a connected input or press Delete while it has focus to disconnect.
   **P** also lets you revoke Monitor access for the entire session. This
   stops the subscription, clears the readings and leaves saved connections
   inactive.

After restart, open Wiring and choose **Review saved** or press **V**.
Use the left and right arrows to inspect each pair. Tab selects the
primary action. Shift+Tab from the initial state selects **Forget link**,
which works without granting access. Enter confirms the highlighted action.
To use a connection again, allow Monitor access, return to **Review saved**
and choose **Reconnect**. An unavailable package leaves its saved
connections inactive.

### Reopen a desk

The interactive Linux host saves committed changes automatically. Restart
to recover the selected desk, application bindings, names, instrument order,
positions and sizes, saved endpoints, canvas mode, theme, motion preference and drawer
anchor. A restart creates fresh policy state and clears readings, inlays,
undo history, Snap, held stages and unfinished gestures. The host reads
versions 1 and 2 and writes version 3 on the next committed change.

The default profile lives in `$XDG_STATE_HOME/anomalous-uniscreen` with
`$HOME/.local/state` as the fallback state directory. Set `OCULUS_STATE_DIR`
to an absolute path under a trusted parent. Give it a new leaf on first use.
The host creates a private directory and holds the Dimension lock while
open. A busy, incomplete or damaged profile stops the launch and preserves
the existing files. Use `OCULUS_EPHEMERAL=1 make oculus-uniscreen` for an
isolated session that skips profile storage. The one-frame smoke always
runs this way.

With Monitor installed, the interactive host starts a private supervisor.
The worker runs only while access is granted and a desk has a Monitor
source. It can keep supplying a connected desk while a different tab is
active. The host releases the subscription on suspend and shutdown.
The server-backed HTML application runs in its own host target. The two
targets do not yet share live state.

## Dependencies

The standalone suites use the repository's historical shared runtime, or
`NY_RUNTIME_DIR` set to an absolute flat SDK path. See the
[optional runtime notes](../docs/optional-runtime.md). Use `make -B` when
changing the SDK so all cached programs are recompiled.

The controller tests, desk tests and web targets use a separate LLVM-enabled
Linux host SDK with record arrays. The web client also uses `nil.std.ui` and `webview.v1.mount`. Set
`NIL_SDK` to the absolute directory containing
`nilcompiler`, `nilinterpreter`, `nilassembler`, `nillinker` and `nilstd/`.
It defaults to `.runtime/oculus-host` under the Anomalous root. To build a
development SDK from a NIL Framework source tree with child mounting, run
the following from the root. Set `NIL_SOURCE_DIR` to a matching worktree
if your main framework checkout is on another branch. The tested revision
is `d4441ae` on `feature/webview-ui-pane`. No vessel compiler or guest
runtime pins change.

```sh
cmake -S "${NIL_SOURCE_DIR:-../exec-nil-framework}" -B .runtime/oculus-build \
    -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_BINDIR=. \
    -DNIL_ENABLE_LLVM=ON -DNIL_BUILD_EXPERIMENTAL_TOOLS=ON
cmake --build .runtime/oculus-build --parallel 4
cmake --install .runtime/oculus-build --prefix "$PWD/.runtime/oculus-host"
```

The interactive Uniscreen uses the separate display runtime. The tested
nested Linux provider is `exec-nil-framework-display` at `baa82c5` and its
matching runtime is `exec-nil-framework-display-runtime` at `b13a6bd`.
Use SDL2 and PangoCairo development packages. From the Anomalous root,
build the two display tools and the provider with the following commands.

```sh
runtime="$(realpath ../exec-nil-framework-display-runtime)"
cmake -S "$runtime" -B "$runtime/build" -DCMAKE_BUILD_TYPE=Release
cmake --build "$runtime/build" --parallel 4 --target nilcompiler nilinterpreter
make -C ../exec-nil-framework-display build/linux-nested.so
```

The optional `linux-canvas.so` also needs EGL, GLES2 and GdkPixbuf
development packages. The field has a Cairo fallback. Image formats
include PNG, JPEG, BMP and WebP with the corresponding loaders. Movies
use GStreamer 1.0 at runtime with the GdkPixbuf sink and the demuxer and
decoder for WebM VP8/VP9, Ogg Theora or MP4 H.264. Run
`make -C ../exec-nil-framework-display check-canvas` to exercise real
frames, playback, failure recovery and teardown. Once built, the canvas
provider is picked up by the Uniscreen and Wiring targets. Set
`OCULUS_CANVAS=0` to use the standard nested provider.

For live Wiring, use a trusted Lambda Linux build. The tested toolchain
uses LLVM 18. Adjust `LLVM_DIR` to match your installation. To build both
packages and check their status, run the following from the Anomalous root.
The build preserves disabled packages. Close running hosts before updating
a package.

```sh
runtime="$(realpath ../exec-nil-framework-display-runtime)"
cmake -S "$runtime" -B "$runtime/build" -DCMAKE_BUILD_TYPE=Release \
    -DNIL_ENABLE_LLVM=ON -DLLVM_DIR=/usr/lib/llvm-18/cmake
cmake --build "$runtime/build" --parallel 4 \
    --target nilcompiler nilassembler nilinterpreter nillinker nilruntime
../exec-lambda/scripts/build-linux.sh
../exec-lambda/build/linux/lambda-package status monitor
../exec-lambda/build/linux/lambda-package status signal
```

Use sibling checkouts by default. The overrides below accept absolute paths.

| Override | Expected source |
| --- | --- |
| `LAMBDA_DIR` | exec-lambda with the Ny desktop, Linux registration, monitor and wiring modules |
| `LAMBDA_LINUX_DIR` | Trusted installation containing Lambda's package verifier, approvals, supervisor and packages. Defaults to `$LAMBDA_DIR/build/linux`. |
| `DIMENSION_DIR` | exec-anomalous-dimension with `anomalous.application`, `anomalous.html`, `anomalous.desk` and `anomalous.settings` |
| `NIL_ROOT` and `DISPLAY_ROOT` | Source trees for the display runtime and provider. Only the Uniscreen targets use these. |
| `NILWEB_SRC` and `NILWEBVIEW_SRC` | The respective source directories of exec-nil-framework-web and exec-nil-framework-webview |
| `NILWEBVIEW_PROVIDER` | Trusted absolute path to the Linux GTK4 and WebKitGTK 6 provider. Defaults to `libnilwebview.so` in the host SDK. |
| `ANTIMATTER_DIR` | exec-antimatter-next with its pinned NIL backend dependencies and a built Lambda renderer |
| `ANTIMATTER_SERVER_INTERPRETER` | Interpreter built from the server’s pinned NIL sources. Independent of the client SDK. |
| `ANTIMATTER_RENDERER_DIR` | Optional renderer build containing the Lambda entry point. Defaults to Antimatter Next's dist directory. |

The Uniscreen uses Dimension `7368412` or the SDK candidate `86a07cd` for
the UNIBAR, shape snapshots, application contracts and settings. Use
exec-lambda `ffa31a5` for the layered presenter. The launcher selects the
compatible adapter when using the earlier single-frame presenter.
The host compiles these sources directly.
Persistent settings run in the safe VM because the tested native
backend cannot yet decode the binary settings snapshot with `text.from_bytes`.
The layout codec and desk controls run in both modes.

The web target uses nil-web `082af3a` and nil-webview `90f953f`. Build the provider with CMake in the WebView checkout.
It must expose the optional GTK4 child entry point. Point
`NILWEBVIEW_PROVIDER` at the resulting `build/native/libnilwebview.so`.
Build the renderer using Antimatter Next's own project instructions. Its
server uses that project's toolchain and binds to IPv4 loopback. The
launcher uses curl and GNU coreutils. It chooses an ephemeral-range port
unless `ANTIMATTER_PORT` is set. A readiness mismatch stops the launch.

An older server interpreter can serve the page and still fail on the first
edit when it lacks `text.index_of_literal_from`. With the standard sibling
checkout, build its matching interpreter locally without replacing its SDK.

```sh
cmake -S ../exec-antimatter-next/build/deps/nil -B .runtime/oculus-server \
    -DCMAKE_BUILD_TYPE=Release -DNIL_ENABLE_LLVM=OFF -DBUILD_TESTING=OFF
cmake --build .runtime/oculus-server --target nilinterpreter --parallel 4
```

The launcher prefers an explicit interpreter override. With the default
Antimatter tree it then checks this optional local build. Otherwise the
server selects its own interpreter. Rebuild when its pin changes. The smoke
uses a synthetic unattended actor labelled Agnes. It verifies the real
arrangement policy and rendered result. It does not authenticate an agent.

## What is implemented

- The [Core adapter](src/oculus/lambda/core.ny) projects up to 64 cards,
  including split and picture-in-picture stage views. A captured drag keeps
  its grab offset. Only release commits a placement through Lambda policy.
- The [instrument presenter](src/oculus/lambda/instruments.ny) keeps the
  scene and transient labels together. Each desk retains a Lambda launcher.
  The presenter accounts for the Reactor, calendar, clock, geometry,
  revision, focus, hover, empty field and theme during redraws.
- The [UNIBAR](src/oculus/lambda/unibar.ny) supplies one geometry for
  drawing and input. The [stage presenter](src/oculus/lambda/stage.ny)
  projects a temporary Lambda layout and keeps the free page intact.
- The [Linux host](src/oculus/lambda/screen_linux.ny) uses Lambda's
  registration adapter to check the installed declarations against
  Dimension. [Wiring](src/oculus/lambda/connected.ny) follows each card
  and atom through edits. The current example accepts Monitor usage at a
  Signal input. Other package types need their own registered bindings.
- The [profile store](src/oculus/lambda/profile.ny) alternates between two
  private layout files. A versioned Dimension setting selects the committed
  file and records its digest. The [codec](src/oculus/lambda/layout_record.ny)
  validates the record and rebuilds controls from trusted local definitions.
- The [web client](src/oculus/lambda/web.ny) navigates one application-owned
  control to the server's `/?surface=lambda` route. The host creates one
  window and a dedicated expanding column. `mount_html` puts a WebKit
  child in that column. The host polls both queues and closes the control
  before closing its window. Page messages have no native command authority.
- [Stage boundaries](src/oculus/lattice/stage-edges.mat) run in both Oculus
  and the freestanding Ny drawing vessel. `make ny-vessel-smoke` verifies
  the guest's computed rectangle and every pixel in QEMU.

Running the full Lambda desktop in the guest still needs a dedicated
application profile and display provider. The [development log](../notebook/Development/2026-12-25%20Lambda%20Core%20Log.md)
records the tested revisions, measurements and limits.
