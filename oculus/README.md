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
| `make oculus-uniscreen` | Opens the Ny desktop preview in a single resizable Linux display. |
| `make oculus-uniscreen-smoke` | Presents one Uniscreen frame through the nested display provider and exits. |
| `make oculus-lambda-web` | Starts Antimatter Next, verifies its readiness token and mounts Lambda as one native Dimension control inside a NIL UI window. |
| `make oculus-lambda-web-smoke` | Runs the browser client under the interpreter and as a native executable against an isolated server profile. Both must see a mounted Lambda document, registered atoms and a response from the same-origin API. Both resize the control, preserve the document and verify an agent-labelled note in the policy ledger, machine inspection and visible editor before removing it. |

The interactive targets use a graphical Linux session. Both display smoke
tests run under Xvfb. The web smoke disables the keyring and keeps the server out of the user's
inter-instance relay. An interactive launch uses a separate persistent
`oculus-lambda` profile under the XDG data directory by default. Set
`ANTIMATTER_STATE_DIR` to choose a different profile. Closing the native
window stops the server started by that launch.

## Try a workbench

Run `make oculus-uniscreen`. The [Uniscreen](src/oculus/lambda/uniscreen.ny)
opens with the Time and Workspace presets. Their top commands add Clock and
Geometry respectively. To combine pieces, open **Reactor**, choose
**Workspace**, select **+ New profile**, type a name and press Enter. Open
**Reactor** again and choose **Time**. Drag Calendar to the desk. Go back
to **Workspace** to add Geometry. Its personal profile entry takes you back
to that live arrangement.

| Control | Action |
| --- | --- |
| Tab or Shift+Tab | Switch desks. A switch cancels any unfinished drag. |
| R | Browse the Reactor. Type to search, use arrows to select and Enter to open or place. Drag a package to place its layout. |
| N or + Desk | Add an empty personal desk under the current application. |
| E | Name the active workbench. Enter applies and Escape cancels. |
| A | Show Activity with this desk's card count, revision and permission decisions. |
| S | Open Settings. Select an edge and adjust the anchor with − or + in 25% steps. Left and right arrows also move the anchor. |
| D | Toggle the drawer. Upper placements fold it into the UNIBAR. Settings can disable the slide animation. |
| Backtick | Open a read-only Terminal. Try `cards`, `desk` or `clear`. No host commands run. |
| Escape | Dismiss the active inlay, go back in the Reactor or cancel a drag. |
| T or Q | Toggle theme or exit while the desk has focus. |

This host preview keeps up to four live desks in memory. The two shipped
presets leave space for two personal desks. Name entry accepts ASCII letters,
digits, spaces, hyphen, period and colon up to 44 characters. Closing the
display discards the arrangements and preferences. The kit's model has no
four-tab limit. The preview does not start a monitoring service or launch
foreign programs. The server-backed HTML application runs in its own host
target. The two targets do not yet share live state.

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
nested Linux provider is `exec-nil-framework-display` at `f3a00b5` and its
matching runtime is `exec-nil-framework-display-runtime` at `2ec6407`.
Use SDL2 and PangoCairo development packages. From the Anomalous root,
build the two display tools and the provider with the following commands.

```sh
runtime="$(realpath ../exec-nil-framework-display-runtime)"
cmake -S "$runtime" -B "$runtime/build" -DCMAKE_BUILD_TYPE=Release
cmake --build "$runtime/build" --parallel 4 --target nilcompiler nilinterpreter
make -C ../exec-nil-framework-display build/linux-nested.so
```

Use sibling checkouts by default. The overrides below accept absolute paths.

| Override | Expected source |
| --- | --- |
| `LAMBDA_DIR` | exec-lambda with the Ny desktop, chrome, scene and instrument modules |
| `DIMENSION_DIR` | exec-anomalous-dimension with `anomalous.html` and `anomalous.desk` |
| `NIL_ROOT` and `DISPLAY_ROOT` | Source trees for the display runtime and provider. Only the Uniscreen targets use these. |
| `NILWEB_SRC` and `NILWEBVIEW_SRC` | The respective source directories of exec-nil-framework-web and exec-nil-framework-webview |
| `NILWEBVIEW_PROVIDER` | Trusted absolute path to the Linux GTK4 and WebKitGTK 6 provider. Defaults to `libnilwebview.so` in the host SDK. |
| `ANTIMATTER_DIR` | exec-antimatter-next with its pinned NIL backend dependencies and a built Lambda renderer |
| `ANTIMATTER_SERVER_INTERPRETER` | Interpreter built from the server’s pinned NIL sources. Independent of the client SDK. |
| `ANTIMATTER_RENDERER_DIR` | Optional renderer build containing the Lambda entry point. Defaults to Antimatter Next's dist directory. |

The tested inputs include Dimension `8e2b5cf`, nil-web `082af3a`, nil-webview
`90f953f` and exec-lambda `4d53730` or `8dc01fe`. These targets compile
the Dimension sources directly. Build the provider with CMake in the WebView checkout.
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
  revision, focus, hover, empty field and theme during redraws. Stage hit
  testing works. The free presenter declines a staged page until a stage
  content presenter is available.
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
