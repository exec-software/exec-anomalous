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

## Pinned guest SDK

The Ny rite vessel, Uniscreen and the [Darwin veil](https://github.com/exec-software/exec-anomalous-tools-darwin/blob/6185e6610318c714295665de7a0156e5f7b68fb4/README.md)
all read `runtime/` at the Anomalous root, independently of the host
override `NY_RUNTIME_DIR`. The [artifact checker](../tools/xtask/src/ny_vessel_artifact.rs)
expects manifest SHA-256
`5ce04b9c771b5f2e159336433cecdd075eea1b35753401950a6f6e0da93d9551`
and checks the compiler, interpreter, assembler and freestanding archive
individually. The matching manifest records clean NIL Framework revision
`8445a2de58d4b0b26d15faa13a4444c97dc6d607`. The Darwin guest build uses
the same checks through `./djinn run -- darwin-application-smoke`.

## Darwin runtime

The raw Darwin test above needs only the vessel SDK. The library test
adds GNU Make, GNU binutils and a second NIL assembler capable of
exporting a callable Ny function without a program entry. Leave
`runtime/` intact. The following commands use the tested NIL Framework
revision and LLVM 18.1.3 on x86-64 Linux. Run them from the Anomalous root.

```sh
git clone https://github.com/exec-software/exec-nilf.git ../nil-darwin
git -C ../nil-darwin checkout --detach 4be8eb5e6a2621c97211e92e3691c37daef4379a
git -C ../nil-darwin submodule update --init --recursive
cmake -S ../nil-darwin -B ../nil-darwin-build -G Ninja \
    -DCMAKE_BUILD_TYPE=Release -DCMAKE_C_COMPILER=clang \
    -DCMAKE_CXX_COMPILER=clang++ -DLLVM_DIR=/usr/lib/llvm-18/lib/cmake/llvm \
    -DNIL_ENABLE_LLVM=ON -DBUILD_TESTING=ON
cmake --build ../nil-darwin-build --target nilassembler
export ANOMALOUS_DARWIN_NILASSEMBLER="$PWD/../nil-darwin-build/bin/nilassembler"
make -C grimoire/darwin check NILCOMPILER="$PWD/runtime/nilcompiler" \
    NILASSEMBLER="$ANOMALOUS_DARWIN_NILASSEMBLER" OUT="$PWD/build/darwin-host-check"
./djinn run -- darwin-runtime-smoke
./djinn run -- verify-darwin-runtime-log build/qemu_darwin_runtime_96M.log
```

The host harness exercises only the result function. The boot test
builds `build/darwin-runtime/fixture.macho` and embeds it in
`build/darwin-runtime-test.img`. To build without booting, run
`./djinn run -- darwin-runtime-image`. The assembler path is explicit.
The host and the kernel each check the 408 resolved bytes against
`30682c437f0df18f7d120d3206ef4ebf8a838bf319e2b33c677f1847c316b33b`.
An SDK or linker producing different bytes needs review before use.
The [design record](adr/0268-link-an-independent-darwin-runtime.md)
describes the expected results and single-thread limit.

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

Check the installed generation and build the guest from the Anomalous root.

```sh
sha256sum runtime/manifest.json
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
For the split framework, run `./djinn setup` from its root to initialize
the pinned units and Execute kit. Check them with
`python3 -I -B scripts/nilf_units.py verify`. A newly built SDK may differ
from the guest pins even when verification succeeds. A shared release label alone cannot identify the exact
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
