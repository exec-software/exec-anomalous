# Optional language runtime and reference inputs

The Rust boot image, the fast host tests and Eidolon's Python reference
codec run without a separate language SDK. Start with the
[Djinn guide](djinn.md). Install additional tools for the specific target
you want to run. Run `./setup.sh` to initialize the required public
[source units](source-units.md), including Oculus, Eidolon and the Ny vessel.

## Choose an installed SDK

Standalone [Oculus](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#dependencies) and
[Eidolon](https://github.com/exec-software/exec-anomalous-grimoire-eidolon/blob/main/readme.md#shared-ny-runtime) actions look in
`runtime/` at the Anomalous root. To use an existing
[NIL Framework](https://github.com/exec-software/exec-nilf)
installation without replacing that directory, set `NY_RUNTIME_DIR` to
its absolute path. The directory should contain the executables directly.

```sh
export NY_RUNTIME_DIR=/absolute/path/to/sdk
./djinn run -- oculus-lattice-smoke
./djinn run -- eidolon-check-ny
```

The [component adapter](../.execute/djinn/code/scripts/anomalous_components.py)
prefers the NIL names. If a file is absent it also recognizes the
corresponding legacy Ny name. A broken link or invalid explicit override
is an error. Use a complete SDK from one generation, especially for the
native Eidolon tests.

| Override | Preferred path inside the SDK | Legacy path |
| --- | --- | --- |
| `NY_COMPILER` | `nilcompiler` | `nycompiler` |
| `NY_INTERPRETER` | `nilinterpreter` | `nyinterpreter` |
| `NY_ASSEMBLER` | `nilassembler` | `nyassembler` |
| `NY_LINKER` | `nillinker` | `nylinker` |
| `NY_STDLIB` | `nilstd/` | `nystd/` |
| `NY_RUNTIME` | `nillib/native/libnilruntime.a` or `nillib/native/libnil.a` | `nylib/native/libnyruntime.a` |

Use absolute paths for overrides. Relative paths are resolved from the
component's working directory, `oculus/` or `eidolon/`. The interpreter
and compiler are enough for the standalone Oculus suites with their
standard library. Eidolon's native checks also need LLVM support, the
assembler, linker, matching native archive and SDK manifest. The
[native test](https://github.com/exec-software/exec-anomalous-grimoire-eidolon/blob/main/tests/test_ny_native_cli.py) verifies the
manifest and the files it names.

## Uniscreen guest

Run `./setup.sh --components` to initialize the workspace with the
display drivers and the default agent. The guest uses portable Ny sources
from Oculus, Vesper Radeon, Vesper EDID and Atoma. Optional Linux hardware
checks use a separate host SDK.

Use the same immutable `runtime/` generation as the freestanding Ny rite
vessel. [Uniscreen](../tools/xtask/src/workspace_dev/uniscreen.rs) calls
the [vessel checker](../tools/xtask/src/ny_vessel_artifact.rs) directly.
Its `generation` constant is the required SHA-256 of `runtime/manifest.json`.
The checker also verifies the compiler, interpreter, assembler and
`nillib/native/libnilruntime_freestanding.a`. The older Ny object test has
a separate [generation pin](../tools/xtask/src/ny_object_artifact.rs).

The Uniscreen image also needs `clang-18` on PATH. The build asks the
pinned assembler to emit LLVM IR and uses the host compiler to optimize
that IR for the workspace's 256 KiB executable allocation. Both objects
must pass the same import check. Clang is separate from the verified NIL
generation. See [ADR 0267](adr/0267-fit-guest-card-motion-in-the-workspace.md).

Check the installed generation and build the guest from the Anomalous root.

```sh
sha256sum runtime/manifest.json
clang-18 --version
./djinn run -- ny-vessel-inspect
./djinn run -- uniscreen-image
```

Uniscreen targets compile without the standard library and reject a changed
toolchain or unexpected native imports. The Linux preview uses a
[separate host SDK](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#dependencies).

Public Anomalous and NIL Framework GitHub releases currently lack an SDK
archive for the generation required by the artifact checker. If you already
have it, install it in `runtime/` and run the verifier above. After
`./setup.sh`, you can boot the [Rust workspace demo](../readme.md#boot-in-qemu)
without this SDK.

## Refresh the shared runtime

If you already have a compatible SDK, use the directory override above.
To build and replace the shared `runtime/` instead, choose a trusted source
checkout explicitly. The refresh executes that checkout's own builder and
validator. The [NIL Framework parent](https://github.com/exec-software/exec-nilf)
selects independently versioned sources in
[`nilf.units.json`](https://github.com/exec-software/exec-nilf/blob/master/nilf.units.json).
Initialize the submodules at the commits selected by that checkout before
running the builder. A shared release label alone cannot identify the exact
sources. Run the refresh from the Anomalous root.

```sh
NY_REPO_DIR=/absolute/path/to/exec-nilf ./djinn run -- eidolon-sdk
```

[The refresh script](../scripts/refresh-ny-runtime.sh) asks the builder
to publish a generation under `.runtime/store/` and activate it through
`.runtime/sdk`. It checks the resolved location, copies that generation to
a staging directory, verifies the installed tools and compiled modules,
and runs the SDK validator against the selected source revision. Only then
does it replace `runtime/`. Both directories are ignored by Git.

The refresh defaults to a clean source tree with toolchain tests enabled.
`NY_BUILD_DIR` selects the build directory. `NY_RUN_TESTS=OFF` skips the
builder's test suite and `NY_ALLOW_DIRTY_SOURCE=ON` requests a development
build. Record these choices when reporting results. The refresh checks
for NIL tool names, `nilstd/`, `nillib/`, documentation, a manifest and a
freestanding archive. Legacy tool lookup for an **installed** SDK does
not imply that a historical builder can satisfy this contract.

## Build a separate host SDK

On Linux x86-64 the [NIL Framework launcher](https://github.com/exec-software/exec-nilf/blob/master/docs/djinn.md)
initializes and checks the [pinned source units](https://github.com/exec-software/exec-nilf/blob/master/nilf.units.json)
before building. Run these commands from the Anomalous root, skipping
the clone if you already have a current framework checkout.

```sh
git clone https://github.com/exec-software/exec-nilf.git ../exec-nilf
(cd ../exec-nilf && ./djinn sdk)
export NIL_SDK="$(cd ../exec-nilf/.execute/djinn-void/sdk && pwd -P)"
export NY_RUNTIME_DIR="$NIL_SDK"
python3 -I -B tools/source_units.py init oculus vessels/atoma
./djinn run -- oculus-all-smoke
./djinn run -- uniscreen-card-smoke
```

The installed SDK supports hosted checks without replacing the guest
`runtime/`. The interactive Linux preview also needs a display provider
and compatible Lambda and Dimension sources. See the
[Oculus dependencies](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#dependencies).

## Other SDK consumers

- The [Djinn rebuild script](../.execute/djinn/code/scripts/build.sh)
  reads `NIL_SDK`. It accepts an installed SDK or a built framework tree
  with `nilstd/src/` and a compiler in `.execute/djinn-void/cmake/bin/`,
  `build/cmake/bin/` or `build/bin/`.
- The [Oculus host tests](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#dependencies) use
  `NIL_SDK` or `.runtime/oculus-host/`. They need a compatible installed
  host SDK and separate Lambda sources. The interactive display and
  WebView examples have additional dependencies in that guide.
- The [Ny object](../tools/xtask/src/ny_object_artifact.rs) and
  [Ny vessel](../tools/xtask/src/ny_vessel_artifact.rs) checks pin
  distinct toolchain generations. A successful host test with an SDK
  selected through `NY_RUNTIME_DIR` does not change those pins.
  Check the required generation before replacing a working `runtime/`.

## External application comparisons

`scripts/native-application-reference.cjs` and
`scripts/native-document-reference.cjs` compare bounded contracts against a
separately installed [Antimatter checkout](https://github.com/exec-software/exec-antimatter).
Pass its path explicitly as their first argument. They load that checkout's
build dependencies and selected source. Run them only against a trusted source
version. Threshold boots independently of these comparisons. A newer
Antimatter checkout may have changed since a recorded comparison.

Linux loader tests need the exact [executables and libraries](../readme.md#pinned-linux-regression-inputs)
recorded in the proof configuration. Provision these inputs separately.
The bundled Djinn executable does not include language SDKs, external
fixtures or model weights.
