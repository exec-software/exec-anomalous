# Oculus

Oculus is the pre-alpha Matrix windowing and composition layer for Anomalous.
It resolves the lattice into output pixels, routes input in paint order and
plans bounded redraws. A Ny adapter connects it to Lambda. The Linux host
can exercise the desktop model or open the full server-backed application.

## Choose a host target

Run these commands from the Anomalous repository root.

| Command | What happens |
| --- | --- |
| `make oculus-all-smoke` | Rebuilds as needed and runs all 16 standalone Matrix suites. |
| `make oculus-lambda-smoke` | Compiles the real exec-lambda controller and scene builder with Oculus, then compares interpreter and native results. |
| `make oculus-lambda-web` | Starts Antimatter Next, verifies its readiness token and opens Lambda in one native Dimension WebView. |
| `make oculus-lambda-web-smoke` | Runs the browser client under the interpreter and as a native executable against an isolated server profile. Both must see a mounted Lambda document, registered atoms and a response from the same-origin API. |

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
arrays and WebView v1. Set `NIL_SDK` to the absolute directory containing
`nilcompiler`, `nilinterpreter`, `nilassembler`, `nillinker` and `nilstd/`.
It defaults to `.runtime/oculus-host` under the Anomalous root. To build a
development SDK from the sibling NIL Framework checkout, run the following
from the root. No vessel compiler or guest runtime pins change.

```sh
cmake -S ../exec-nil-framework -B .runtime/oculus-build \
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

Build the provider with CMake in the WebView checkout. Point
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
  control to the server's `/?surface=lambda` route. The provider owns a
  top-level host window. Page messages have no native command authority.

These are host integrations. The guest still needs a dedicated application
profile and a display provider. The [development log](../notebook/Development/2026-12-25%20Lambda%20Core%20Log.md)
records the tested revisions, measurements and limits.
