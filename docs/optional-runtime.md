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
git -C ../nil-darwin checkout --detach 8ca1ef5d4fd177c39d0cf52c877ba5c23417c47b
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
The [design record](adr/0310-link-an-independent-darwin-runtime.md)
describes the expected results and single-thread limit.

## Darwin C consumer

Use the export-capable assembler built above and the original vessel
SDK. This test adds Clang, LLD and LLVM tools from LLVM 18.1.3, plus
two pinned source files from the public Dimension kit. No Apple SDK,
runtime libraries or operating system image are used. From the root
of Anomalous, run the following commands.

```sh
git clone https://github.com/exec-software/exec-anomalous-dimension.git ../dimension-darwin
git -C ../dimension-darwin checkout --detach e46fcbec022bf158c0943f943f8989ae846f7bda
export ANOMALOUS_DARWIN_DIMENSION="$PWD/../dimension-darwin"
export LLVM_BIN=/usr/lib/llvm-18/bin
./djinn run -- darwin-c-smoke
./djinn run -- verify-darwin-c-log build/qemu_darwin_c_96M.log
./djinn run -- verify-darwin-c-log build/qemu_darwin_c_320M.log
```

The kit can also [verify the guest against its public interface](https://github.com/exec-software/exec-anomalous-dimension/blob/e46fcbec022bf158c0943f943f8989ae846f7bda/code/interop/darwin/readme.md#boot-the-c-consumer).
With `jq` available, run the following command from the Anomalous root.
It compiles the C source independently, repeats both boots, replays the
logs and compares the object and final image with the kit's evidence.

```sh
ANOMALOUS_ROOT="$PWD" make -C "$ANOMALOUS_DARWIN_DIMENSION" darwin-guest
```

To build without booting, run `./djinn run -- darwin-c-image`. The
`build/darwin-c/` directory contains the compiled `consumer.o`, the
Mach-O archive `libanomalous_darwin_macho.a`, the private linker output
`linked.macho` and the final guest `fixture.macho`. Only the final file
is embedded in `build/darwin-c-test.img`. The build verifies the source,
object and link digests and stops on a mismatch. The guest checks the
payload independently. See [ADR 0311](adr/0311-run-the-darwin-dimension-c-consumer.md)
for the required frame and symbol layout.

## Darwin dynamic linking

Use the same compiler, separate NIL assembler, LLVM tools and Dimension
checkout as the [static C test](#darwin-c-consumer). From the Anomalous
root, build and boot the two files with the following commands.

```sh
./djinn run -- darwin-dynamic-smoke
./djinn run -- verify-darwin-dynamic-log build/qemu_darwin_dynamic_96M.log
./djinn run -- verify-darwin-dynamic-log build/qemu_darwin_dynamic_320M.log
"$LLVM_BIN/llvm-objdump" --macho --dyld-info build/darwin-dynamic/consumer.macho
"$LLVM_BIN/llvm-objdump" --macho --exports-trie build/darwin-dynamic/libanomalous_darwin.dylib
```

Use `./djinn run -- darwin-dynamic-image` for a build without QEMU.
The disk is `build/darwin-dynamic-test.img`. The two original files
under `build/darwin-dynamic/` are embedded intact. The executable still
has three binds on disk. The guest's `bound` event gives their resolved
addresses before the C client runs. The later `runtime` event must
identify the caller as `c11-dynamic`. The static and dynamic transcript
verifiers reject each other's records.

The [Dimension kit](https://github.com/exec-software/exec-anomalous-dimension/blob/e46fcbec022bf158c0943f943f8989ae846f7bda/code/interop/darwin/readme.md#executable-with-one-dynamic-library)
can check the public interface against both linked files. With `jq`
installed, run this command from the same Anomalous checkout.

```sh
ANOMALOUS_ROOT="$PWD" make -C "$ANOMALOUS_DARWIN_DIMENSION" darwin-dynamic-guest
```

The [loader decision](adr/0312-bind-the-darwin-c-client-to-a-dylib.md)
covers one fixed pair. No Apple SDK, shared cache or dyld binary is
required. Changes to either file require review of both the independent
digest checks and the mapped layout.

## Darwin library startup

Use the [C11 environment](#darwin-c-consumer) with the same NIL and LLVM
tools. Run these commands from the Anomalous root.

```sh
./djinn run -- darwin-startup-smoke
./djinn run -- verify-darwin-startup-log build/qemu_darwin_startup_96M.log
./djinn run -- verify-darwin-startup-log build/qemu_darwin_startup_320M.log
for file in build/darwin-startup/consumer.macho build/darwin-startup/*.dylib
do
    "$LLVM_BIN/llvm-objdump" --macho --dyld-info "$file"
done
```

Use `./djinn run -- darwin-startup-image` to build
`build/darwin-startup-test.img` without booting it. The three original
files remain under `build/darwin-startup/`. The executable lists
`libanomalous_darwin.dylib` before `libanomalous_reply.dylib`. Since
the first library imports the Ny function from the second, reply must
initialize first. Its local pointer moves from `0x3b0` to `0x1000063b0`.

Check the `bound` record for the three C imports and the `initialized`
record for the Ny target, rebased pointer, both initializer PCs and
the marker observed on the user stack. The runtime record identifies
`c11-startup`. Both runs must report errno 9 after the failed write,
ten bytes on retry, exit status zero and restored resources.

The [Dimension check](https://github.com/exec-software/exec-anomalous-dimension/blob/e46fcbec022bf158c0943f943f8989ae846f7bda/code/interop/darwin/readme.md#executable-with-two-dynamic-libraries)
independently compiles the C object, checks all four imports, the
initializer records and the rebase, then replays both logs. With
`jq` installed, run it from the same checkout.

```sh
ANOMALOUS_ROOT="$PWD" make -C "$ANOMALOUS_DARWIN_DIMENSION" darwin-startup-guest
```

To exercise the parser with both real file sets, build the
[single-library guest](#darwin-dynamic-linking) too, then run the
adapter's opt-in tests.

```sh
DARWIN_PAIR_DIR="$PWD/build/darwin-dynamic" \
DARWIN_STARTUP_DIR="$PWD/build/darwin-startup" \
cargo test --locked -p anomalous-macho-adapter --features darwin_startup --test linked -- --ignored
```

[ADR 0313](adr/0313-initialize-darwin-library-dependencies.md) describes
the private startup convention and the limits of this two-library graph.

## Darwin image discovery

Start with the [C11 environment](#darwin-c-consumer). Use a Dimension
revision that includes both public clients. From the Anomalous root,
run the following commands with a clean kit checkout.

```sh
git -C "$ANOMALOUS_DARWIN_DIMENSION" fetch origin codex/darwin-discovery
git -C "$ANOMALOUS_DARWIN_DIMENSION" checkout --detach 2c2088af9847ed9cf75d05a08a14ce8832c73d6b
./djinn run -- darwin-discovery-smoke
for ram in 96M 320M
do
    ./djinn run -- verify-darwin-discovery-log build/darwin-startup/consumer.macho \
        "build/qemu_darwin_discovery_direct_${ram}.log"
    ./djinn run -- verify-darwin-discovery-log build/darwin-discovery/consumer.macho \
        "build/qemu_darwin_discovery_transitive_${ram}.log"
done
```

The direct client prints `anomalous`. The second prints `relocated`.
It imports only `_write` and `__exit` from bindings. The guest still
finds reply through bindings and runs reply's initializer first.
Each live discovery log has 24 records, including six reports from the
kernel's network checks with no NIC attached. Replay also accepts older
18-record logs that predate those checks.

Compare the `discovered` records across the two memory sizes. All three
bases must move, while the client digest stays the same. Swapping the
programs during log replay must fail. Keep the two checked libraries
in `build/darwin-discovery/` for replay.

With `jq` installed, the [Dimension harness](https://github.com/exec-software/exec-anomalous-dimension/blob/2c2088af9847ed9cf75d05a08a14ce8832c73d6b/code/interop/darwin/readme.md#two-external-programs-on-one-disk)
also checks both C objects, the two graphs, the contents of the disk
and rejection of logs for the wrong executable or profile.

```sh
ANOMALOUS_ROOT="$PWD" make -C "$ANOMALOUS_DARWIN_DIMENSION" darwin-discovery-guest
```

Use `./djinn run -- darwin-discovery-image` to package the catalog disk
alone. To try a separate program, follow the runtime's
[example and link instructions](https://github.com/exec-software/exec-anomalous-grimoire-darwin/blob/93e2377574ffc3664dea39d24b6873d5b6e8182c/readme.md#link-a-separate-c-object).
For example, compile the example with `-O2` in place of `-Os` to exercise
the 16-byte code alignment. With LLVM 18.1.3 the entry offset changes
from `0x3f8` to `0x400`. From the Anomalous root, set `program` to the
resulting absolute path.

```sh
./djinn run -- darwin-discovery-run "$program"
./djinn run -- verify-darwin-discovery-log "$program" build/qemu_darwin_discovery_external_96M.log
```

The run command builds the same catalog profile and supplies the raw
program at boot. The demo uses the project's entry shim, a ten-byte
constant, a failed write to descriptor -1, a retry to stdout and
`_exit(0)`. Use only test inputs you intend to execute in the guest.
[ADR 0314](adr/0314-discover-darwin-images-at-boot.md) explains the
bounded loader and the distinction between file identity and trust.

## Returning from Darwin C main

The [Dimension example](https://github.com/exec-software/exec-anomalous-dimension/blob/a4b7c34db09958044ef1ae6564895294d3ca9e0b/code/tests/darwin_main.c)
calls `write` once and returns from `int main(void)`. The runtime runs both
initializers, calls C and forwards the result to `_exit`. The program
prints `Hello, Darwin!` followed by a newline.

Start with the [C11 environment](#darwin-c-consumer) and install `jq`.
Use a clean Dimension checkout. From the Anomalous root, select the
tested kit revision and run its guest check.

```sh
git -C "$ANOMALOUS_DARWIN_DIMENSION" fetch origin a4b7c34db09958044ef1ae6564895294d3ca9e0b
git -C "$ANOMALOUS_DARWIN_DIMENSION" checkout --detach a4b7c34db09958044ef1ae6564895294d3ca9e0b
ANOMALOUS_ROOT="$PWD" make -C "$ANOMALOUS_DARWIN_DIMENSION" darwin-main-guest
```

The harness compiles the C object, checks that its only import is
`_write`, links it with the runtime and verifies both 96 and 320 MiB
boots. In `build/qemu_darwin_discovery_external_96M.log`, look for
a 15-byte `write`, a `returned` record with two distinct return
addresses, then a zero exit status. The `runtime` record must report
`c11-main` and zero errno on both observations. The harness also rejects
a mismatched executable and an attempt to replay this as a startup log.

To keep an executable of your own, compile a freestanding C object
using the [runtime build instructions](https://github.com/exec-software/exec-anomalous-grimoire-darwin/blob/8cd88102d9f132937c26bdab2eb15c2213c7ec14/readme.md#link-a-returning-c-main).
Set `object` to its absolute path. Run these commands from Anomalous.

```sh
make -C grimoire/darwin link-main CLIENT_OBJECT="$object" OUT="$PWD/build/darwin-main" \
    NILCOMPILER="$PWD/runtime/nilcompiler" NILASSEMBLER="$ANOMALOUS_DARWIN_NILASSEMBLER"
program="$PWD/build/darwin-main/consumer.macho"
./djinn run -- darwin-discovery-run "$program"
./djinn run -- verify-darwin-discovery-log "$program" build/qemu_darwin_discovery_external_96M.log
```

Use one static constant array containing 1 to 256 output bytes plus a
trailing NUL. Write the entire payload to descriptor 1, excluding the
terminator, and return zero. This test supplies no arguments, environment
or general libc. Use only programs you intend to execute.
[ADR 0368](adr/0368-run-a-returning-darwin-c-main.md) describes the
two stack observations and the limits of the check.

## Multiple writes from C

The [three-call client](https://github.com/exec-software/exec-anomalous-dimension/blob/0cd5edad72f62a14f455c58406b0cea98827503c/code/tests/darwin_writes.c)
prints the same greeting as the [one-call example](#returning-from-darwin-c-main).
The calls write `Hello, `, `Darwin` and `!\n`. The client checks each
result before making the next call.

Use the [C11 environment](#darwin-c-consumer), `jq` and a clean kit
checkout. From the Anomalous root, run the following commands.

```sh
git -C "$ANOMALOUS_DARWIN_DIMENSION" fetch origin 0cd5edad72f62a14f455c58406b0cea98827503c
git -C "$ANOMALOUS_DARWIN_DIMENSION" checkout --detach 0cd5edad72f62a14f455c58406b0cea98827503c
ANOMALOUS_ROOT="$PWD" make -C "$ANOMALOUS_DARWIN_DIMENSION" darwin-writes-guest
jq -s '[.[] | select(.event == "kernel.darwin_application_test.write") | .value]' \
    build/qemu_darwin_discovery_external_96M.log
```

Expect `[7, 6, 2]` at both 96 and 320 MiB. Each log has 28 records
with four traps, three replies, one exit and zero errno. The kit
checks the slice addresses, the output from each call and the
return to the runtime.

The [four-call client](https://github.com/exec-software/exec-anomalous-grimoire-darwin/blob/3e47ff532c6ad67051f893396bb52493d9c2045f/test_writes.c)
writes `split and repeat` and a newline twice. It reads the errno
cell after every write. This adds a direct import from the reply
library. Running another external program replaces the two external
logs, so copy them first if you want to keep both runs.

```sh
make -C grimoire/darwin check-main OUT="$PWD/build/darwin-writes" \
    NILCOMPILER="$PWD/runtime/nilcompiler" NILASSEMBLER="$ANOMALOUS_DARWIN_NILASSEMBLER"
program="$PWD/build/darwin-writes/writes/consumer.macho"
./djinn run -- darwin-discovery-run "$program"
./djinn run -- verify-darwin-discovery-log "$program" build/qemu_darwin_discovery_external_320M.log
```

A returning client can issue one to eight writes to descriptor 1
and emit up to 256 bytes in total. Each call takes the next nonempty
slice of the same constant array. Once the payload is complete the
client can start again at offset zero. Finish the last pass before
returning zero. See [ADR 0375](adr/0375-resume-a-darwin-caller-after-each-write.md)
for the call and replay checks.

## Arguments and environment for Darwin C

Use the [C11 environment](#darwin-c-consumer) and `jq`. The
[example](https://github.com/exec-software/exec-anomalous-dimension/blob/379dabc1ff4d04d535da97eb70a5ba83643d174f/code/tests/darwin_process.c)
defines `int main(int argc, char **argv, char **envp)`. From the OS
root with a clean Dimension checkout, run the public check.

```sh
git -C "$ANOMALOUS_DARWIN_DIMENSION" fetch origin 379dabc1ff4d04d535da97eb70a5ba83643d174f
git -C "$ANOMALOUS_DARWIN_DIMENSION" checkout --detach 379dabc1ff4d04d535da97eb70a5ba83643d174f
ANOMALOUS_ROOT="$PWD" make -C "$ANOMALOUS_DARWIN_DIMENSION" darwin-process-guest
```

Both invocations print `Hello, Darwin!` and return zero. The program
checks every string and both null pointers before the first write.

| Launch file in the kit's `code/tests` directory | argc | Environment entries | Write lengths |
| --- | ---: | ---: | --- |
| `darwin_process.txt` | 3 | 2 | 7, 6, 2 |
| `darwin_process_short.txt` | 1 | 0 | 15 |

To keep a copy of the program for further runs, build it from the OS
root. The full input supplies the program name, an argument containing
spaces, an empty argument, `NAME=Darwin` and `EMPTY=`.

```sh
kit="$ANOMALOUS_DARWIN_DIMENSION/code"
mkdir -p build
"$LLVM_BIN/clang" -target x86_64-apple-macos11 -std=c11 -Os -ffreestanding -nostdinc \
    -fno-stack-protector -mno-red-zone -fno-omit-frame-pointer -fno-unwind-tables \
    -fno-asynchronous-unwind-tables -I"$kit" -c "$kit/tests/darwin_process.c" -o build/process.o
make -C grimoire/darwin link-main CLIENT_OBJECT="$PWD/build/process.o" OUT="$PWD/build/process" \
    NILCOMPILER="$PWD/runtime/nilcompiler" NILASSEMBLER="$ANOMALOUS_DARWIN_NILASSEMBLER"
program="$PWD/build/process/consumer.macho"
input="$kit/tests/darwin_process.txt"
./djinn run -- darwin-process-run "$program" "$input"
./djinn run -- verify-darwin-process-log "$program" "$input" build/qemu_darwin_discovery_external_96M.log
```

Use one to eight `arg=VALUE` lines followed by up to eight
`env=NAME=VALUE` lines. End every line with LF. The first argument
must be nonempty. Other values can be empty. Spaces and equals signs
are literal. Use distinct, case-sensitive shell variable names.
The entire file is limited to 512 bytes of printable ASCII and LF.
Only explicit entries reach the guest.

Keep secrets out of this test. The launcher makes a temporary copy in
the build directory for QEMU, removed when the child finishes. Abrupt
termination can leave that copy behind. The `process` record includes
the two counts, byte length and input digest. Replay requires the same
input and executable, along with the two library files in the build
directory. The next external run replaces both logs. The
[entry contract](adr/0399-pass-explicit-inputs-to-darwin-main.md)
retains the [stdout limits](#multiple-writes-from-c).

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

### Reactor toolbox

Open [Reactor](adr/0402-separate-reactor-navigation-from-placement.md)
with **R** or its UNIBAR icon. Both apps start folded, with focus on
the app matching your current tab. **Desks** starts open. Click a
heading or press **Enter** to toggle it. **Right** expands a branch
and **Left** folds it. Use **Up**, **Down** or **Tab** to move between
rows. Type to search across branches. **Esc** clears a search before
closing the panel.

On the Workspace tab, open **Applications → Input** and choose
**Default view**. Pointer and Keyboard now occupy Workspace. Choose
**Desks → Input** to visit the separate Input tab. Switch back to
Workspace to continue with the pair you placed there.

| To try | Gesture |
| --- | --- |
| Place an app | Drag the app name or **Default view** ten pixels to reveal the free desk, including the area behind Reactor. Release to place the previewed pair. **Esc** cancels the drag. |
| Reset the layout | Choose **Default view** to restore the app's original free cards on the active tab. |
| Try a split | Choose **Split across** in Workspace or **Split down** in Input. |
| Combine tools | Drag a tool onto a free card. Click a tool to use the target at the foot of Reactor. Click the target to change it. |
| Name a layout | Expand either app and choose **Save current view**. Type a name and press **Enter**. The new row stays selected. |
| Recall or replace a view | Choose its name under **Custom views** or search for it. **Enter** applies it. **Ctrl+Enter** or the pencil opens **Replace view**. **Esc** cancels the edit. |
| Open a surface | Choose Wiring, Activity or Canvas under **Surfaces**. These top-level links stay visible when **Desks** folds. Expanding an app temporarily hides them to make room for its views and tools. |

**Ctrl+Z** and **Ctrl+Y** undo and redo one desk edit. Browsing, saving
a name and reapplying an identical free layout preserve a pending redo.
Pointer has two clipped corners. Drag through the exposed upper-right
or lower-left triangle to reach the surface behind it. Its lower-right
grip still resizes the card.

### Permissions and live instruments

Click the UNIBAR shield, choose **Settings → Permissions**, or search for
`permissions` in the command palette. **P** also works on the guest desk
when unassigned. Use Up and Down to browse or click a category. The
[session choices](adr/0405-atom-controls-permissions-and-tutor.md) start
fresh with each presenter launch.

| Area | What you can do in the guest |
| --- | --- |
| Data access | Press **Y** or click **Allow for session** to show scene counters. Press **N** to block both readings on both desks. |
| Workflow actions | Block or allow creation, replacement and removal of saved workbenches. Opening existing views and changing the live desk remain available. |
| Agents | Inspect Atoma's connection. Agent requests are unavailable while the service is offline. |
| Settings | Open desktop preferences. |

Click Session's gear near the top of its dial. Pick **Draw commands** or
**Layers** with a click or Left and Right. Escape returns to the desk. The
meter uses the last completed frame, including desktop controls. Watch it
change as panels open and close. The guest does not measure processor busy
time. The hosted Linux Monitor supplies aggregate CPU and memory readings
after its own explicit permission review.

Each desk keeps its own dial source and card options during the session.
Press **Ctrl+comma** on a selected card to edit it. Geometry and Pointer
swap in a settings face. Session and Keyboard use a full desktop inlay.
**Ctrl+F** in Keyboard filters current shortcuts. Enter on a result opens
its remapping control. An assigned global shortcut takes precedence.

Press **S** twice to keep one Settings page open. With it open, **Alt+S**
opens a temporary second view. Escape or **View 2** restores the first.
A specifically assigned Alt chord takes precedence. The hosted UI also
accepts Alt-click and Alt+Enter on eligible system app launches.

### Tutor

Use the book in the UNIBAR, Reactor or Settings, or press **F1**. Type
`how do I remap a key` and select a guide. Tutor outlines the current
target. Use the actual control to continue. Escape or the tip's close
button stops the guide. The first Escape leaves the current view in place.

| Key | Launch argument | Guide |
| --- | --- | --- |
| F1 | `--tutor library` | Find a task |
| F2 | `--tutor card-settings` | Configure the selected card |
| F3 | `--tutor display` | Identify the active renderer |
| F4 | `--tutor shortcuts` | Remap a command |
| F5 | `--tutor workbench` | Save or update the project layout |

The QEMU queue runner accepts the argument only in interactive `run`
mode. For example, after building the queue image, run
`python3 -IB scripts/uniscreen-queue.py run --tutor card-settings`.
A caller selects a known guide. The guest owns its text and steps.
A general file-creation service and database-backed guide library are
still pending.

### Workbench strip

Use the row just below the UNIBAR to switch layouts on the current
desk. The tabs above switch between live desks. Each of the two built-in
apps can keep one project view and up to two child views. Each view
captures both cards, including their instruments, sizes and arrangement.

Try this on a fresh Workspace desk.

1. Click **New workbench**, type `Atlas` and press **Enter**. This saves
   the current layout as the project view.
2. Press **R**, type `input pointer` and press **Enter**. Pointer replaces
   the selected card. Click **+** beside Atlas and save this child view
   as `Inspect`.
3. Click **Atlas** to return to the original layout, then **Inspect** to
   bring back Pointer. The underline marks a matching saved layout.
   Resizing a card changes the live desk and leaves both saved views intact.
4. Press **R** and search for `workspace inspect` to find the child or
   `project atlas` to find the root. **Enter** recalls the result.
   If you have saved the other app's project, its name at the far right
   of the strip also opens it on this desk.

| Task | Control |
| --- | --- |
| Recall a saved layout from the desk | **Ctrl+0** selects the project. **Ctrl+1** and **Ctrl+2** select the children in strip order. An assigned global shortcut takes precedence. |
| Save or update the project | Use **New workbench** or the pencil beside the project name. **Ctrl+Enter** on the desk or on an application row in Reactor opens the project editor. |
| Replace a child | Use the pencil beside its row in Reactor or select the saved result and press **Ctrl+Enter**. **Enter** saves the name and the current desk arrangement together. |
| Remove a saved layout | In its editor, choose **Remove saved layout** or press **Delete**, then confirm with **Y** or **Remove**. **Esc** cancels. |

Names accept up to 20 letters A–Z, digits and spaces. Two children
of the same app need distinct names, ignoring case. Children can exist
before you name a project. Removing a project leaves them available.
Removing the first child moves the second into its place. Neither action
changes the live cards. See [Remember Reactor views](#remember-reactor-views)
to keep the library across QEMU boots.

### Built-in canvas shader

The booted desktop renders [Ember tide](adr/0374-render-ember-tide-on-uniscreen.md)
on CPU without any extra runtime. The hosted renderer and QEMU queue
use the pinned Vesper compute shader. Keep Oculus, the workspace service
and Radeon at their matching pins when building a guest and host.
The private drawing interface carries the phase, theme and a built-in
palette number. The host keeps physical GPU ownership and Threshold
scans out the guest frame. The [optimized guest link](adr/0376-preview-ember-tide-within-the-workspace-budget.md)
uses instruction-relative addressing within the existing fixed workspace.

### Remember Canvas settings

Both desks share the theme, backdrop, motion, Ember tide colour and
phase. **Q** returns to the shell. Type `desktop` to start another
service with the last [verified Canvas](adr/0388-remember-the-applied-uniscreen-canvas.md).
Both desk arrangements also survive a relaunch. A moving background resumes from the
last explicit edit. Preview, Cancel and idle animation never save a frame.

To keep this preference across QEMU boots, use a trusted x86-64 Linux
host with QEMU GTK. Choose a new path dedicated to the profile. From
the checkout root, build the queue image and run it on the CPU.

```sh
./djinn run -- uniscreen-queue-image
profile="${XDG_STATE_HOME:-$HOME/.local/state}/anomalous/Canvas"
python3 -I -B scripts/uniscreen-queue.py run --canvas-profile "$profile"
```

For a paired Vesper queue host, put its executable after `run` and
before `--canvas-profile`. Close the QEMU window normally to save.
Reopen with the same path. The launcher writes only a changed, verified
choice to a private four-byte file. A missing or malformed seed starts
from defaults. Choose another path if the file is unrecognized or
another session changed it. Without the option, changes last until the
VM closes. The guest disk stays in snapshot mode.

Run the launcher checks without a display. The second command uses the
queue image built above. Append a Radeon queue-host executable to
`canvas-check` to interrupt the renderer during Apply and test CPU replay.

```sh
python3 -I -B -m unittest discover -s scripts -p test_uniscreen_canvas.py
python3 -I -B scripts/uniscreen-queue.py canvas-check
```

### Remember desk layouts

Resize a free card with its lower-right grip or **Shift+Arrow**. Press
**Tab** and change the other desk. Return to the shell with **Q** and
type `desktop`. Workspace opens first. Both desks retain their card
bounds, instruments and arrangement. **H** can bring back a held split
with its divider where you left it. Undo history and shortcuts start fresh.

To restore both desks across QEMU boots, build the queue image above and
choose a dedicated file for the [pair](adr/0400-restore-two-uniscreen-desks.md).
Choose separate paths for Desks, Canvas and Views. Each works on its own.

```sh
state="${XDG_STATE_HOME:-$HOME/.local/state}/anomalous"
python3 -I -B scripts/uniscreen-queue.py run --desks-profile "$state/Desks" --canvas-profile "$state/Canvas"
```

Close the QEMU window normally. The launcher saves both desks in one
private 36-byte file only after a verified edit. Tab, an interrupted
drag and an idle restart leave the file untouched. A malformed profile
falls back to defaults and the launcher refuses to overwrite it. Use a
different file if another session is editing that layout.

Run `python3 -I -B scripts/uniscreen-queue.py desks-check` for a headless
round trip with temporary files. Append the queue host and its usual
renderer flags to stop the GPU on release and verify CPU replay. The
linked host accepts the same four unsigned decimal words, separated by
commas, in `ANOMALOUS_RADEON_DESKS`.

### Remember Reactor views

Press **Q** and type `desktop` at the shell to relaunch. The supervisor
retains the [saved projects and child views](adr/0403-remember-reactor-views.md)
for this boot. Loading the library leaves both live desks in place.
Use **R** to search for a saved name or choose it on the
[workbench strip](#workbench-strip).

To keep these names and arrangements across QEMU boots, give the
launcher a dedicated Views path. The following example keeps all three
profiles. Omit the Desks and Canvas options to restore only the library.

```sh
./djinn run -- uniscreen-queue-image
state="${XDG_STATE_HOME:-$HOME/.local/state}/anomalous"
python3 -I -B scripts/uniscreen-queue.py run \
  --views-profile "$state/Views" --desks-profile "$state/Desks" \
  --canvas-profile "$state/Canvas"
```

Close QEMU normally and reopen with the same path. The launcher saves a
changed library in a private 196-byte file after a confirmed presentation.
A missing or malformed file starts with an empty library. The launcher
refuses to overwrite an unrecognized file or one another session changed.
A forced exit can lose changes from this boot.

Run `python3 -I -B scripts/uniscreen-queue.py views-check` to save and
replace a mixed view, relaunch the service, then recall it after a cold
boot. The check uses temporary profiles. For the linked Radeon host,
`ANOMALOUS_RADEON_VIEWS` accepts the 24 decimal words from a
`workspace.views_applied` record, separated by commas.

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
an ISA serial device with a socket backend, and a GTK display for interactive use.
Headless checks need no GTK session.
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

Press **S**, **Down** twice and **Enter**. The [Display inlay](adr/0373-show-the-live-uniscreen-display-path.md)
shows the current desk in miniature. Look for **QEMU standard VGA** and
the path **Radeon → OpenGL → Threshold**. The software reference shows
**Mesa**. A CPU-only boot shows **Oculus → Direct → Threshold**.
If the queue retires while Display is open, the transfer stage changes
to **CPU fallback** without waiting for input.
Press **Esc** then **Q** to return to the guest shell. Close the QEMU
window to release both processes. Restart the VM to obtain a fresh queue.

The launcher gives [Vesper a private wake channel](adr/0357-wake-the-queued-desktop.md).
In the guest log, `workspace.queue_ready` reports `irq3` when the guest
can use COM2. A true `woke` on `workspace.queue_complete` means that
the handler received data during that wait. A result can arrive before
the guest sleeps, or a timer can wake it first. Neither case needs a byte.
To compare with the original path, pass `--timer-only` to
`scripts/uniscreen-queue.py` with an existing renderer binary. This also
works with a renderer built before the optional `--wake-fd` argument.

Look for `Vesper queue final paint packs RGB8` in the renderer log.
The [last paint pass](adr/0280-use-gpu-packed-rgb-for-uniscreen.md)
packs RGB8 directly in guest row order. The host keeps the alpha bytes
private. The linked renderer and intermediate blur passes keep RGBA.

The guest [copies the complete payload directly into private memory](adr/0293-stage-queued-rgb8-directly.md).
It checks the receipt on both sides of the copy. A changed receipt
discards the frame before the first display write.

On a matching 24-bit Q35 display, the guest
[writes eight pixels in three 64-bit transfers](adr/0359-widen-queued-framebuffer-transfers.md)
when the base and row pitch are eight-byte aligned. Four-byte alignment
keeps the [32-bit transfers](adr/0281-present-queued-rgb8-in-aligned-words.md).
It then reads back the entire frame before reporting
`workspace_service.frame_presented`. CPU replay and other framebuffer
layouts retain the ordinary presenter. If a display comparison fails,
the workspace withdraws with reason `frame_readback`. Its frame count
includes only previously verified frames. A renderer timeout follows
the separate CPU replay path.

The headless commands boot the same image first without the device,
then with the requested renderer. They compare every rendered frame
with CPU rows on the host, check for opaque alpha and compare complete
guest scanouts, including free-card resizing and the palette. The
renderer and transfer values and the transfer icon have separate pixel
checks. Every other pixel must match the CPU frame. Stopping the
renderer as Display opens forces the guest to replay the pending scene.
The test checks the new status before resuming the renderer, observes
its late reply and checks further input, Display and shell recovery.
Set `ANOMALOUS_QEMU_ACCEL=kvm` or `tcg` to choose the CPU backend. Set
`ANOMALOUS_UNISCREEN_CAPTURE` to an existing directory to keep the QMP
captures.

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
with Q35, ivshmem-plain and socket-backed ISA serial. It boots a CPU
reference. A simulated peer supplies two known frames for each of SDM1
and SDM2 with early, duplicate and missing wake bytes. Two more boots
omit COM2. The peer replies with the wrong SDM1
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

Inspect the active EGL device without building a guest or submitting a copy.
The first command checks the cleanup path with simulated EGL. The second
opens a temporary surfaceless context and uses a read-only render descriptor.

```sh
./djinn run -- vesper-sdma-smoke
./djinn run -- vesper-sdma-probe
```

Exit 0 means the profile is eligible for an attempt. Exit 3 means the
profile was refused and resources were released. For example,
`pci_subsystem_unavailable` indicates an all-ones live PCI subsystem word.
An earlier Linux enumeration cannot substitute for that word.

Use `./djinn run -- uniscreen-sdma-prefer-run` for an opt-in launch.
A clean refusal selects ordinary OpenGL readback. Collection and cleanup
errors stop the launch. An eligible result selects SDM1 and the new renderer
rechecks its own device. There is no retry after selection. Both strict
launchers still require their requested SDMA mode.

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
**Settings → Display** shows **Radeon → SDMA → Threshold**. The
transfer detail identifies **SDM1** for host-selected addresses and
**SDM2** for guest-selected addresses. Confirm physical copies in the
renderer log. Unsupported hardware or software GL fails startup. Use
the standard queue or CPU launcher on other machines. Close QEMU and check the copy count and teardown message.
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
For the split framework, run `./djinn setup` from its root to initialize
the pinned units and Execute kit. Check them with
`python3 -I -B scripts/nilf_units.py verify`. A newly built SDK may differ
from the guest pins even when verification succeeds. A shared release label alone cannot identify the exact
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
