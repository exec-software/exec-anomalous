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
| `make oculus-lambda-web` | Starts Antimatter Next, verifies its readiness token and mounts Lambda as one native Dimension control inside a NIL UI window. |
| `make oculus-lambda-web-smoke` | Runs the browser client under the interpreter and as a native executable against an isolated server profile. Both must see a mounted Lambda document, registered atoms and a response from the same-origin API. Both must resize the control and preserve the live document. |

The last two targets require a graphical Linux session. The smoke also runs
under Xvfb. It disables the keyring and keeps the server out of the user's
inter-instance relay. An interactive launch uses a separate persistent
`oculus-lambda` profile under the XDG data directory by default. Set
`ANTIMATTER_STATE_DIR` to choose a different profile. Closing the native
window stops the server started by that launch.

## Dependencies

The standalone suites use the repository's historical shared runtime, or
`NY_RUNTIME_DIR` set to an absolute flat SDK path. See the
[optional runtime notes](../docs/optional-runtime.md). Use `make -B` when
changing the SDK so all cached programs are recompiled.

The Lambda targets use a separate LLVM-enabled Linux host SDK with record
arrays. The web client also uses `nil.std.ui` and `webview.v1.mount`. Set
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

Use sibling checkouts by default. The overrides below accept absolute paths.

| Override | Expected source |
| --- | --- |
| `LAMBDA_DIR` | exec-lambda with the Ny desktop, chrome, scene and instrument modules |
| `DIMENSION_DIR` | exec-anomalous-dimension with the optional `anomalous.html` module |
| `NILWEB_SRC` and `NILWEBVIEW_SRC` | The respective source directories of exec-nil-framework-web and exec-nil-framework-webview |
| `NILWEBVIEW_PROVIDER` | Trusted absolute path to the Linux GTK4 and WebKitGTK 6 provider. Defaults to `libnilwebview.so` in the host SDK. |
| `ANTIMATTER_DIR` | exec-antimatter-next with its pinned NIL backend dependencies and a built Lambda renderer |
| `ANTIMATTER_RENDERER_DIR` | Optional renderer build containing the Lambda entry point. Defaults to Antimatter Next's dist directory. |

Use Dimension `3f6b6e0`, nil-web `082af3a`, and nil-webview `90f953f` or
compatible sources. The Dimension module is a source preview outside the
pinned kit catalog. Build the provider with CMake in the WebView checkout.
It must expose the optional GTK4 child entry point. Point
`NILWEBVIEW_PROVIDER` at the resulting `build/native/libnilwebview.so`.
Build the renderer using Antimatter Next's own project instructions. Its
server uses that project's toolchain and binds to IPv4 loopback. The
launcher uses curl and GNU coreutils. It chooses an ephemeral-range port
unless `ANTIMATTER_PORT` is set. A readiness mismatch stops the launch.

## What is implemented

- The [Core adapter](src/oculus/lambda/core.ny) projects up to 64 cards,
  including split and picture-in-picture stage views. A captured drag keeps
  its grab offset. Only release commits a placement through Lambda policy.
- The [instrument presenter](src/oculus/lambda/instruments.ny) keeps the
  scene and transient labels together. It accounts for the clock, geometry,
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
