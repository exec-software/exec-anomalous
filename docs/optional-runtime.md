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

The Windows planners use the same verifier. Run
`cargo xtask ny-vessel-sdk-path` to check the installation and print its
resolved directory.

The Uniscreen image also needs `clang-18` on PATH. The build asks the
pinned assembler to emit LLVM IR and uses the host compiler to optimize
that IR for the workspace's 256 KiB executable allocation. Both objects
must pass the same import check. Clang is separate from the verified NIL
generation. See [ADR 0268](adr/0268-fit-guest-card-motion-in-the-workspace.md).

Check the installed generation and build the guest from the Anomalous root.

```sh
cargo xtask ny-vessel-sdk-path
sha256sum runtime/manifest.json
clang-18 --version
./djinn run -- ny-vessel-inspect
./djinn run -- uniscreen-image
```

Uniscreen targets compile without the standard library and reject a changed
toolchain or unexpected native imports. The separate Oculus Linux preview uses a
[separate host SDK](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#dependencies).

Public Anomalous and NIL Framework GitHub releases currently lack an SDK
archive for the generation required by the artifact checker. If you already
have it, install it in `runtime/` and run the verifier above. After
`./setup.sh`, you can boot the [Rust workspace demo](../readme.md#boot-in-qemu)
without this SDK.

## Hosted Radeon renderer

Start with the [Uniscreen guest](#uniscreen-guest) prerequisites. On
x86-64 Linux add a C11 compiler, pkg-config, the development headers for
libepoxy and SDL 2.0.18 or newer, and Mesa with surfaceless EGL. The
compute shaders require OpenGL 4.5 and `GL_ARB_gpu_shader_int64`.
The checked image build supplies the Ny object and freestanding runtime
for all three commands. Run only from a trusted checkout.

```sh
./djinn run -- uniscreen-radeon-smoke
./djinn run -- uniscreen-radeon-run
./djinn run -- uniscreen-radeon-reference
```

The first command selects a Radeon context and compares each pixel with
the CPU rows. The second opens one interactive SDL window. Press **S**,
**Down** twice and **Enter** to check the renderer in Display. Press
**Esc** then **Q** to quit. The third forces Mesa software for the same
comparison. Hardware mode must fail under `LIBGL_ALWAYS_SOFTWARE=1`.
The host controls scanout. See [ADR 0269](adr/0269-render-the-uniscreen-guest-on-a-hosted-radeon.md).

To compare the physical GPU with independent QEMU captures, use fresh
directories. Keep these local. The GPU check refuses to overwrite a file.

```sh
gpu=$(mktemp -d)
guest=$(mktemp -d)
ANOMALOUS_RADEON_CAPTURE="$gpu" ./djinn run -- uniscreen-radeon-smoke
ANOMALOUS_UNISCREEN_CAPTURE="$guest" ./djinn run -- uniscreen-smoke
for frame in cards-stage cards-reverse cards-free cards-enabled; do
    cmp "$gpu/$frame.ppm" "$guest/$frame.ppm" || exit 1
done
```

## Booted Uniscreen renderer

Use the [hosted renderer prerequisites](#hosted-radeon-renderer) plus
GNU objcopy, Linux memfd support, Python 3, QEMU x86-64 with Q35 and ivshmem-plain,
and a GTK display for interactive use. Headless checks need no GTK session.
Use a trusted host and checkout. The renderer receives drawing commands
and can see the desktop pixels.

```sh
./djinn run -- uniscreen-queue-run
./djinn run -- uniscreen-queue-smoke
./djinn run -- uniscreen-queue-reference
```

Each command builds the separate `build/uniscreen-queue-dev.img`.
Use `uniscreen-queue-image` to build it alone. Booting it without the
launcher uses CPU vectors. The launcher requires the requested renderer
at startup. For a machine without a Radeon, use the explicit Mesa
reference check or launch the ordinary desktop with `uniscreen-run`.

Press **S**, **Down** twice and **Enter**. Look for **Vesper / Radeon via
QEMU** alongside **QEMU standard VGA** and **Threshold framebuffer**.
Press **Esc** then **Q** to return to the guest shell. Close the QEMU
window to release both processes. Restart the VM to obtain a fresh queue.

Look for `Vesper queue final paint packs RGB8` in the renderer log.
The [last paint pass](adr/0280-use-gpu-packed-rgb-for-uniscreen.md)
packs RGB8 directly in guest row order. The host keeps the alpha bytes
private. The linked renderer and intermediate blur passes keep RGBA.

The guest [copies the complete payload directly into private memory](adr/0293-stage-queued-rgb8-directly.md).
It checks the receipt on both sides of the copy. A changed receipt
discards the frame before the first display write.

On a matching 24-bit Q35 display, the guest
[groups four pixels into three aligned writes](adr/0281-present-queued-rgb8-in-aligned-words.md).
It then reads back the entire frame before reporting
`workspace_service.frame_presented`. CPU replay and other framebuffer
layouts retain the ordinary presenter.

The headless commands boot the same image first without the device,
then with the requested renderer. They compare every rendered frame
with CPU rows on the host, check for opaque alpha and compare complete
guest scanouts, including
the renderer label, free-card resizing and the palette. A stopped
renderer forces the guest to replay the pending scene. The test then
resumes the renderer, observes its late reply and checks further input,
Display and shell recovery. Set `ANOMALOUS_QEMU_ACCEL=kvm` or `tcg` to
choose the CPU backend. Set `ANOMALOUS_UNISCREEN_CAPTURE` to an existing
directory to keep the QMP captures.

[ADR 0271](adr/0271-queue-booted-uniscreen-scenes.md) describes the
fixed machine and the private protocol. Linux retains the physical
adapter and monitor. The guest still stages and presents a 1024 × 768
RGB8 frame through Threshold.

## Radeon SDMA readback

The [booted workspace](adr/0274-direct-radeon-readback-from-the-guest.md)
chooses one of two logical copy destinations per scene. Vesper validates
that choice and submits a matching private command. Keep the OS, workspace
service and Vesper Radeon at the pinned revisions. The launcher requires
the selected profile and the supervisor checks the receipt before presentation.

Start with the checks that need no physical GPU or libdrm.

```sh
./djinn run -- vesper-sdma-policy-smoke
./djinn run -- uniscreen-sdma-guest-smoke
```

The packet check uses the NIL SDK, a C compiler and binutils. It exercises
the strict VM, native adapter, transfer ordering and guest entry. The guest check also needs
the Uniscreen build tools, GNU objcopy, Linux memfd, Python 3 and QEMU
with Q35 and ivshmem-plain. It boots a CPU reference, then reads the
actual requests from two queued boots. It replies with the wrong SDM1
destination and, separately, the wrong SDM2 command page with a correct
slot. Both guests must retire the queue with `sdma_receipt` and match the
reference desk and following tab change byte for byte.

With libdrm and libdrm_amdgpu development headers and pkg-config, check
the [mapping lifecycle](adr/0275-scope-sdma-mappings-to-one-copy.md)
without a GPU, render node, display server or QEMU.

```sh
./djinn run -- vesper-sdma-memory-smoke
```

This links the same freestanding Ny policy and host adapter to a simulated
DRM device. It changes each of the 36 layout and command words, tests
failures during setup and rollback, and interrupts the transfer at each
step. The [Ny transfer policy](adr/0278-require-cpu-release-before-presentation.md)
runs in the hosted Vesper renderer. It allows a temporary CPU mapping of
the active destination only after the last GPU unmap. A missing address
or an unconfirmed CPU release prevents publication.

On the reference Radeon 8060S with SDMA 6.1.1, use the [QEMU setup](#booted-uniscreen-renderer)
above plus the libdrm and libdrm_amdgpu development packages. Mesa must
expose the EGL device's render node, `GL_EXT_memory_object` and
`GL_EXT_memory_object_fd`. Run as a normal user with access to that
render node and the PCI identification words in sysfs.

```sh
./djinn run -- uniscreen-sdma-smoke
./djinn run -- uniscreen-sdma-run
```

The hardware check starts with the simulated memory tests. Three separate
test renderers then withhold the successful fence, final GPU unmap and
CPU unmap results in turn. Each expected error must preserve the previous
receipt and pixels and be followed by five matching CPU scanouts. The
unmap tests check mapping permissions, ranges and the order of real
driver calls. The regular renderer checks alternating `sdma_slot` values in
`workspace.queue_complete` events and the guest's handling of a late reply.
Use `ANOMALOUS_QEMU_ACCEL=kvm` and `ANOMALOUS_QEMU_ACCEL=tcg` to repeat
the boots with each guest CPU backend.

Look for `Vesper SDMA Ny lifecycle, per-copy CPU mappings enabled`, then
`Vesper SDMA 6.1.1 ready, two full copies verified` in the host terminal.
**Settings → Display** still shows **Vesper / Radeon via QEMU**.
The change affects readback after the compute shader. Unsupported hardware
or software GL fails startup. Use the standard queue or CPU launcher on
other machines. Close QEMU and check the copy count and teardown message.
See [ADR 0273](adr/0273-use-radeon-sdma-for-queued-readback.md) for the
ownership and recovery boundaries.

### Guest GPU addresses

To run the [guest-translated profile](adr/0276-verify-guest-gpu-addresses.md)
on the same 8060S, use these targets.

```sh
./djinn run -- uniscreen-sdma-va-smoke
./djinn run -- uniscreen-sdma-va-run
```

The booted Ny driver resolves source, destination and command ranges.
The renderer must announce `Vesper SDMA guest VA reserved, relocation disabled`.
If the exact 0x908000-byte reservation at GPU virtual address 0x200000000
is unavailable, use `uniscreen-sdma-run` for host-selected addresses.
The launcher refuses an unexpected profile.

In the serial log, `workspace.queue_complete` reports `sdma_ib` as an
integer. Expect 0x200904000 for slot 0 and 0x200906000 for slot 1.
The smoke run checks each address, all three failure paths, the late reply
and CPU scanout. Use the same KVM and TCG options as for SDM1.
Physical GPU ownership, shader execution and display scanout stay
unchanged.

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
git -C /absolute/path/to/exec-nilf submodule update --init --recursive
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
