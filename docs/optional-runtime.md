# Optional language runtime and reference inputs

The Rust boot image, the fast host tests and Eidolon's Python reference
codec run without a separate language SDK. Start with the
[Djinn guide](djinn.md). Install additional tools for the specific target
you want to run. Initialize the [source units](source-units.md) with
`./setup.sh --components` before using Oculus, Eidolon or the Ny vessel.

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

## Pinned guest SDK

The Ny rite vessel, Uniscreen and the [Darwin veil](../tools/darwin/README.md)
all read `runtime/` at the Anomalous root, independently of `NY_RUNTIME_DIR`.
The [artifact checker](../tools/xtask/src/ny_vessel_artifact.rs) pins the
SHA-256 of `manifest.json` to
`5ce04b9c771b5f2e159336433cecdd075eea1b35753401950a6f6e0da93d9551`.
It also checks the compiler, interpreter, assembler and
`nillib/native/libnilruntime_freestanding.a` against separate hashes.
The matching manifest records clean NIL Framework revision
`8445a2de58d4b0b26d15faa13a4444c97dc6d607`.

Run `./djinn run -- ny-vessel-inspect` with Oculus initialized to check the
installation. The Darwin proof checks the same five files when building
its own Ny payload with `./djinn run -- darwin-application-smoke`.

## Uniscreen guest

Initialize the display and agent packages with
`git submodule update --init vesper/radeon vesper/edid vessels/atoma`.
Their portable Ny sources enter the guest. Linux hardware checks use a
separate host SDK and are optional.

Use the [pinned guest SDK](#pinned-guest-sdk). The Uniscreen targets compile
without the standard library and reject unexpected native imports. The Linux
preview uses a [separate host SDK](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#dependencies).

## Refresh the shared runtime

For standalone host work, use the installed SDK override above to keep a
working guest generation intact. Refreshing `runtime/` replaces it. A new
SDK can pass the framework's validator and still fail the guest hash checks.

To refresh, choose a trusted [`exec-nilf`](https://github.com/exec-software/exec-nilf)
root checkout. For a split checkout, initialize the source units at the
commits pinned by that root before running its builder and validator.
Run these commands from the Anomalous root.

```sh
export NY_REPO_DIR=/absolute/path/to/exec-nilf
git -C "$NY_REPO_DIR" submodule update --init --recursive
./djinn run -- eidolon-sdk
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

## Other SDK consumers

- The [Djinn rebuild script](../.execute/djinn/code/scripts/build.sh)
  reads `NIL_SDK`. It accepts an installed SDK or a built framework tree
  with `build/bin/nilcompiler` and `nilstd/src/`.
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
