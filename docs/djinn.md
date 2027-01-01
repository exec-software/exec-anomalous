# Building and testing Anomalous with Djinn

Run commands from the root of a Git checkout. The [Djinn launcher](../djinn)
starts the bundled Matrix program and connects the terminal or pipes to
the host tools. You can test the Rust code, build a boot image and run it
in QEMU after setup without installing a NIL SDK.

## Set up a checkout

Use x86-64 Linux with `/proc` mounted, Git, Bash, Python 3.11 or newer,
`sha256sum`, GNU binutils, a host linker and rustup. On Ubuntu 24.04, install `libz3-4` for the
bundled executable. The
[Rust toolchain file](../rust-toolchain.toml) selects the pinned nightly,
components and `x86_64-unknown-none` target. Allow rustup and Cargo to
fetch any missing toolchains and dependencies on the first run.

```sh
./setup.sh
./djinn inspect
./djinn run -- list
./djinn test
```

[Setup](../setup.sh) creates local working directories, verifies the bundled
executable against its recorded checksum, runs `inspect` and initializes
the [public workspace](source-units.md) at the exact reviewed commits.
Use a normal clone. Recursive initialization also requests private sources.
You can repeat
`inspect` after changing the [project manifest](../djinn.anomalous.nildata).
`list` prints the available target names and their descriptions.

The image build also runs a source and history scan. If you already have
Gitleaks 8.30.1 on `PATH` or have set `GITLEAKS` to its executable, the
default setup is sufficient. Otherwise install it locally with
`./setup.sh --scanner`, which needs `curl` and `tar`. Use `./setup.sh --tools`
to install both the scanner and the formatter. The formatter requires pip.

```sh
./djinn build
./djinn run -- smoke
```

The first command writes `build/anomalous.img`. The second requires
`qemu-system-x86_64` and builds its own headless test configuration.
Keep these images on virtual disks.

## Choose a check

| Command | What it exercises |
| --- | --- |
| `./djinn test` | Rust tests for the ABI, ELF adapter, kernel library and `xtask`. No guest is started. |
| `./djinn run -- eidolon-test-reference` | The Python framebuffer codec and its input validation, without an SDK. |
| `./djinn check` | Rust formatting, host tests, freestanding configurations, artifact and image checks, Clippy, script tests and standalone Oculus proofs. |
| `./djinn ci` | Scan, format check, project inspection, audit tests, manual build and verification, provider tests, `test`, `check`, the normal image and the QEMU boot smoke test, stopping at the first failure. |

Run `./setup.sh --components` to add the Vesper drivers, Atoma, Cleanup
and the [Covenant units](source-units.md#covenant).
For an individual mounted library, use `./djinn run -- crate-build abi`
or `./djinn run -- crate-test abi`. These use the root lockfile and require
cached dependencies. Use `./djinn run -- frame-assets-check` to verify the
generated frame references against the pinned theme exporter.
The reference codec uses Eidolon, `check` uses Oculus and `ci` requires both.
Before running `check`, provide the [pinned Linux loader inputs](../readme.md#pinned-linux-regression-inputs)
and a [compatible standalone SDK](optional-runtime.md#choose-an-installed-sdk)
for Oculus. The loader checks validate file contents, so a newer host
distribution may need paths to retained copies. For `ci`, also install
the scanner, formatter, QEMU and Python Markdown (`python3-markdown` on
Ubuntu) for the documentation tests. Run a guest check to verify a boot.

## Check Storage Cleanup

For the hosted desktop, set `NIL_SDK` to the directory containing the host compiler,
interpreter and `nilstd/`. For the agent provider, set `DIMENSION_DIR`
to an absolute checkout of [Dimension with cleanup](https://github.com/exec-software/exec-anomalous-dimension/tree/32f0cb08b462cec2c805fa4675911dc7cc3e1211).

```sh
./setup.sh --components
./djinn run -- cleanup-smoke
./djinn run -- cleanup-atoma-smoke
```

Both commands create disposable private profiles. The
[desktop guide](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#dependencies) lists the additional
Lambda and display inputs for the hosted Settings checks. The boot image
does not require the cleanup package.

## Format code

Install Ruff 0.14.10 with `./setup.sh --formatter` or point `RUFF` to an
existing copy. Rustfmt comes from the pinned Rust toolchain. Review the
resulting Git diff before committing.

| Command | Scope |
| --- | --- |
| `./djinn format` | Format the Rust workspace and Djinn Python providers and tests. |
| `./djinn format --check` | Check that same scope without writing files. Required by the portable workflow. |
| `./djinn format --all-python` | Extend the formatting pass to all tracked Python files. Add `--check` to preview migration work. |
| `./djinn format path/to/file.mat` | Apply the starter kit’s Matrix or Ny rules to a selected `.mat`, `.matrix` or `.ny` file. |

## Scan source and history

`./djinn scan` verifies the bundled executable against its recorded SHA-256
digest and checks the Git object store. Gitleaks 8.30.1 then scans three
inputs separately. These are the tracked and non-ignored working files,
staged changes and history reachable from local refs. The image build
and `ci` stop on any failure. Guest development targets can run independently.

The [source audit workflow](../.github/workflows/source-audit.yml) checks
pushes and pull requests and requests the same checks on the default
branch at minutes 13 and 43 of every UTC hour. GitHub may delay a run.
The workflow uses a full fetch and read-only repository access. Check
[scheduled runs](https://github.com/exec-software/exec-anomalous/actions/workflows/source-audit.yml?query=event%3Aschedule)
for the actual start time and result. To rerun manually, select **Run workflow**
in the source audit. Manual runs and push checks have different event labels.

A bare source audit can inspect the root history, `.gitmodules` and the
reviewed gitlinks before setup. To include all public component sources,
run `./setup.sh --tools --components` before `./djinn scan`, as in CI.
The audit checks each populated mount against its reviewed commit and
exports its tracked files. Unexpected pins, unrecognized mounts, changed
files and mismatched versions stop the scan. Leave Effigy and Matrix
uninitialized in the image checkout. Audit each child history separately.
Detailed reports remain private and temporary. To retain local evidence,
follow the [contributor instructions](../CONTRIBUTING.md).

The parent uses one scanner configuration across mounted sources.
Beholdd records a public HIP runtime header checksum in two September
2026 qualification reports. Its [own audit configuration](https://github.com/exec-software/exec-beholdd/blob/acd1a7b4a129d28fe6f8891eb4c7cff2a9e0173e/.gitleaks.toml)
identifies that checksum. The parent matches only the exact record in
those two files under the Beholdd mount. To test the scope with the
pinned scanner, run the following after setup.

```sh
ANOMALOUS_TEST_GITLEAKS="$PWD/.execute/djinn-runtime/tools/gitleaks" python3 -B tools/test_audit_secrets.py
```

## Read the local manual

Install `python3-markdown` for `/usr/bin/python3` on Ubuntu. Run
`./djinn doc`, then open `.execute/djinn-void/doc/v1/index.html` in a
browser. Search, the guides, decisions, specifications and screenshots
work offline. The Rust workspace index links to crate sources on GitHub.
`./djinn doc check` renders in memory and fails on missing, extra or
changed output. Only the current version’s generated directory is replaced.

## Guest checks

Choose the boot that matches your change. Each command builds the
configuration it exercises.

```sh
./djinn run -- smoke                   # require boot.ready and kernel.interrupts.ready
./djinn run -- fault-smoke             # check attribution of an invalid opcode
./djinn run -- threshold-stream-smoke  # exercise BIOS transfer sizes and rejection paths
./djinn run -- darwin-application-smoke # raw BSD traps with the pinned Ny SDK
./djinn run -- darwin-runtime-smoke # static Ny library with the additional assembler
./djinn run -- verify-darwin-runtime-log build/qemu_darwin_runtime_96M.log
./djinn run -- darwin-c-smoke          # compile and boot the Dimension C11 consumer
./djinn run -- verify-darwin-c-log build/qemu_darwin_c_96M.log
./djinn run -- darwin-dynamic-smoke    # bind the C client's three imports in the guest
./djinn run -- verify-darwin-dynamic-log build/qemu_darwin_dynamic_96M.log
./djinn run -- darwin-startup-smoke    # initialize two dependent libraries before C
./djinn run -- verify-darwin-startup-log build/qemu_darwin_startup_96M.log
./djinn run -- darwin-discovery-image  # package only the two runtime libraries
./djinn run -- darwin-discovery-smoke  # run both external clients at two placements
./djinn run -- darwin-discovery-run /absolute/path/to/consumer.macho
./djinn run -- verify-darwin-discovery-log build/darwin-discovery/consumer.macho build/qemu_darwin_discovery_transitive_96M.log
./djinn run -- darwin-process-run PROGRAM INPUT  # explicit argv and envp for a returning main
./djinn run -- verify-darwin-process-log PROGRAM INPUT LOG
./djinn run -- desktop-smoke           # verify desktop rendering and shell handoff
./djinn run -- workspace-smoke         # test the workspace in QEMU
```

Use `./djinn run` for an interactive boot. For the graphical workspace,
`./djinn run -- workspace-image` builds `build/workspace-dev.img` without
launching the VM. To build and launch it on a graphical host, run
`./djinn run -- workspace-run`. To force software emulation, use
`ANOMALOUS_QEMU_ACCEL=tcg ./djinn run -- workspace-run`.

The `virtualbox`, `desktop-virtualbox` and `workspace-virtualbox` targets
require VirtualBox 7 and `VBoxManage`. They create or update a development
VM and start it. See the [development guide](development-guide.md#build-and-boot)
for additional image, inspection and boot targets.

## Check the unit pins

```sh
./djinn run -- pins
```

This compares each pin with the default branch of its repository. A
difference may mean a newer release is available, or the parent may
already be testing a child commit under review. The comparison alone
does not tell which commit came first.

```
oculus pin differs from its default branch
  pinned 4768a9c09298580593332edfb90fa38c205d9746
  tip    136cb50877216910a5dd9e24ee05733b27f60eb0
```

Only an explicit request contacts the repositories. A difference is
informational. An unreachable remote makes the report incomplete and
the command fails.

Advancing a pin means changing its record in `tools/source_units.py` and its
gitlink together. Commit and push in the unit first.

## Find unpublished work

```sh
./djinn run -- branches
```

Reports local branches holding commits that no remote-tracking ref can
reach, with the count at risk for each. It is advisory and always succeeds:
work in progress on one machine is ordinary. It is not part of `./djinn ci`,
where a fresh checkout has no local branches to report on.

Counting against every remote at once means a branch pushed to a second
remote, or under a different name, counts as published. Nine commits of the
Darwin adapter once sat unpublished on a single disk while every other check
stayed green, because nothing asked the question.

## Optional components

Plain `./setup.sh` initializes Oculus and Eidolon. See
[source units](source-units.md) for a selective checkout or a standalone package.
Pass a target and its arguments after `./djinn run --`. Use absolute
paths for inputs shared across components. The Oculus and Eidolon
commands run in their respective directories.

```sh
export NY_RUNTIME_DIR=/absolute/path/to/sdk
./djinn run -- oculus-all-smoke
./djinn run -- eidolon-test
```

The default SDK directory is `runtime/`. The [runtime guide](optional-runtime.md)
lists current NIL and legacy Ny tool names, native library requirements
and separate pins for the Ny object and vessel. [Eidolon](https://github.com/exec-software/exec-anomalous-grimoire-eidolon/blob/main/readme.md)
needs an LLVM-enabled SDK for native tests. [Oculus](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#dependencies)
uses a separate `NIL_SDK` selection for its Linux host controller.

The project targets run directly through Djinn. GNU Make is needed only
when invoking an external build, such as the [Matrix submodule](../.gitmodules)
for `archon-check` or `archon-smoke`, or the Linux display provider for
the Oculus canvas. The [Android guest tests](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md)
require their own NDK and runtime inputs.

The [Windows x64 tests](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/c75e0d6f3402d9a81bcfb79f66c1cfda550f2475/README.md) use LLVM 18
and a hosted NIL SDK. Run `./djinn run -- windows-x64-inspect` to check
all four PE fixtures. The optional `windows-x64-wine-reference` checks
the original console writer and both orders of closing stdout and stderr
with separate host output files. The `windows-x64-guest-smoke` target
also needs Oculus and the pinned Ny vessel SDK. It boots all four
clients in QEMU at 96 and 320 MiB, checks each linked import and counts
successful closes, invalid handles and native writes in the trace.
See [ADR 0302](adr/0302-close-windows-console-handles-independently.md)
for the private handle model and its limits.

### Choose either Windows program on one disk

Run `./djinn run -- windows-x64-selectable-image` with the freestanding
SDK, Oculus and QEMU. The build needs no Windows executable. Set `image`
to the printed directory and pass the original x64 program as a separate
file. Each command boots that same disk. The host can verify a launch
without a guest SDK.

```sh
./djinn run -- windows-x64-selectable-launch "$image" getkey /path/to/getkey.exe A
./djinn run -- windows-x64-selectable-launch "$image" rot13 /path/to/rot13.exe 'Hello, Ny!'
./djinn run -- windows-x64-selectable-launch "$image" live /path/to/rot13.exe 'Hello, '
```

Expect the echo `A` and status 97, or `Uryyb, Al!` and status 0. For
the live run type `Ny!` after the first write. Supply one printable
ASCII byte for GetKey, 1–32 for buffered ROT13 or 1–16 to start live
ROT13. See [ADR 0304](adr/0304-select-a-windows-program-after-boot.md)
for the selection and layout rules.

Use `./djinn run -- windows-x64-selectable-smoke` to build and exercise
both programs. Set `ANOMALOUS_GETKEY_EXE` and `ANOMALOUS_ROT13_EXE` to
use local pinned copies. Otherwise the driver fetches each published
archive. Inspect `verified.sha256` for the disk and both profile manifests,
then `getkey` and `rot13` for their respective transcripts and traces.

### Run two programs without rebooting

Build the selectable image above with this revision. Pass both original
files in GetKey then ROT13 order, followed by two mode and input pairs.
The modes can repeat. The driver checks both local files before booting.

```sh
./djinn run -- windows-x64-pair "$image" /path/to/getkey.exe /path/to/rot13.exe getkey A rot13 'Hello, Ny!'
./djinn run -- windows-x64-pair "$image" /path/to/getkey.exe /path/to/rot13.exe live 'Hello, ' getkey Z
```

The first example echoes `A` and exits 97, then prints `Uryyb, Al!` and
exits zero. For the second, enter `Ny!` after the first write. GetKey
then echoes `Z` and exits 122. The host displays both final results
after verifying the whole boot. [ADR 0305](adr/0305-relaunch-windows-programs-in-one-boot.md)
describes when the second selection is legal.

Use `./djinn run -- windows-x64-pair-smoke` for both orders, repeated
programs and refusal cases. The same executable environment variables
apply. Set `evidence` to the printed directory to replay a pair. Supply
one extra argument per launch for the live reply, empty for all other
cases or live EOF.

```sh
cargo xtask verify-ny-pair-transcript "$evidence/serial-tcg-96M-key-filter.log" getkey A '' rot13 'Hello, Ny!' ''
```

### Replace a refused Windows image

Use a selectable image built with this revision. Supply the two original
files, the first profile (`getkey` or `rot13`), the replacement mode
(`getkey`, `rot13` or `live`) and the replacement input.

```sh
./djinn run -- windows-x64-recover "$image" /path/to/getkey.exe /path/to/rot13.exe getkey rot13 'Hello, Ny!'
```

The driver checks both files locally and sends ROT13 to the GetKey
planner. The guest refuses it and clears the planner and file buffer.
After checking the release record and retry prompt, the driver selects
ROT13 and sends the complete file again. Only ROT13 runs. It prints
`Uryyb, Al!` and exits zero. [ADR 0306](adr/0306-replace-a-refused-windows-image.md)
lists the three decisions that allow a replacement.

Run the following with the same local files or archive defaults as the
selectable smoke test. Set `evidence` to the printed directory. Replay
takes the initial profile, refusal reason, replacement mode, initial
input and live reply. Use an empty reply for buffered input or EOF.

```sh
./djinn run -- windows-x64-recover-smoke
cargo xtask verify-ny-recovery-transcript "$evidence/serial-tcg-96M-key-filter.log" getkey ny_plan_declined rot13 'Hello, Ny!' ''
```

### Launch another program after a failed read

Build the selectable image with this revision. Supply both original files
in GetKey then ROT13 order, the first live ROT13 input (1–16 printable
ASCII bytes), then the second mode and its input.

```sh
./djinn run -- windows-x64-failover "$image" /path/to/getkey.exe /path/to/rot13.exe AB getkey Z
./djinn run -- windows-x64-failover "$image" /path/to/getkey.exe /path/to/rot13.exe 'Hello, ' live Reset
```

The first example prints `NO` before the driver simulates a failed
second read. ROT13 exits 1. After both tasks retire, GetKey echoes `Z`
and exits 122. The second example runs ROT13 twice. Type `Again` after
the new instance writes `Erfrg`. It prints `Ntnva` and exits zero.

The [supervised pair](adr/0307-relaunch-after-a-windows-read-failure.md)
requires a live first launch. The second application uses ordinary
`getkey`, `rot13` or `live` rules. To replay a result, set `evidence`
to the directory printed by the smoke test. The last argument is the
second application's live reply, empty for GetKey, buffered input or EOF.

```sh
./djinn run -- windows-x64-failover-smoke
cargo xtask verify-ny-failover-transcript "$evidence/serial-tcg-96M-key.log" AB getkey Z ''
```

### Launch another program after a failed write

Use the selectable disk built with this revision. The first program
needs two nonempty printable ASCII inputs. Supply 1–16 bytes followed
by a reply no longer than the first input. The last two arguments
choose the next program and its input.

```sh
./djinn run -- windows-x64-write-failure "$image" /path/to/getkey.exe /path/to/rot13.exe AB CD getkey Z
./djinn run -- windows-x64-write-failure "$image" /path/to/getkey.exe /path/to/rot13.exe 'Hello, ' 'Ny!' live Reset
```

The first example prints `NO` for `AB`. ROT13 reads `CD` and attempts to
write `PQ`. The [interrupted write](adr/0380-interrupt-a-windows-write-before-commit.md)
commits zero bytes. ROT13 exits 1. After cleanup GetKey echoes `Z` and
exits 122. In the second example, type `Again` when the fresh ROT13
instance prints `Erfrg`. Its full output is `ErfrgNtnva`.

Set `evidence` to the smoke test's printed directory for offline replay.
The final argument is the replacement program's live reply, empty for
GetKey, buffered input or EOF.

```sh
./djinn run -- windows-x64-write-failure-smoke
cargo xtask verify-ny-write-failure-transcript "$evidence/serial-tcg-96M-key.log" AB CD getkey Z ''
```

### Return a short write

Build a selectable disk with this revision. Supply two printable ASCII
inputs for ROT13, a decimal count, then the next program and its input.
Use 2–16 bytes for the first input and 2 bytes up to that length for
the reply. The count must be positive, smaller than the reply length
and written without a sign or leading zeros.

```sh
./djinn run -- windows-x64-short-write "$image" /path/to/getkey.exe /path/to/rot13.exe AB CD 1 getkey Z
./djinn run -- windows-x64-short-write "$image" /path/to/getkey.exe /path/to/rot13.exe 'Hello, ' 'Ny!' 2 live Reset
```

The first example prints `NOP`. ROT13 tries to write `PQ` on its second
call. The [limited device](adr/0381-return-a-short-windows-write.md)
accepts only `P`. ROT13 uses the returned count of 1 for its next read,
observes EOF and exits 0. GetKey then echoes `Z` and exits 122. In the
second example the first program prints `Uryyb, Al`. Type `Again` after
the fresh program prints `Erfrg` to get `ErfrgNtnva` in total.

Set `evidence` to the directory printed by the smoke test. Replay takes
the replacement's live reply last. Use an empty string for EOF, a key
or buffered input.

```sh
./djinn run -- windows-x64-short-write-smoke
cargo xtask verify-ny-short-write-transcript "$evidence/serial-tcg-96M-key.log" AB CD 1 getkey Z ''
```

### Read after a short write

Use the same selectable image and arguments as [the short write](#return-a-short-write).
After the accepted count, add a final input of 1 through that many
printable ASCII bytes. The driver sends this chunk only after the guest
confirms the committed prefix. Standard input remains available to a
live replacement program.

```sh
./djinn run -- windows-x64-short-continue "$image" /path/to/getkey.exe /path/to/rot13.exe AB CD 1 E getkey Z
./djinn run -- windows-x64-short-continue "$image" /path/to/getkey.exe /path/to/rot13.exe 'Hello, ' 'Ny!' 2 '?' live Reset
```

ROT13 transforms `AB` into `NO` and attempts `PQ` for `CD`. The guest
commits `P` and asks for one byte. ROT13 reads `E`, prints `R` and exits
0 on EOF. GetKey then echoes `Z` and exits 122. The second example
prints `Uryyb, Al?`. Its last write takes one byte, so ROT13 must reduce
its [final read capacity](adr/0382-read-after-a-short-windows-write.md)
again. The next program starts with the full `Reset` input.

Set `evidence` to the directory printed by the smoke test. Pass the
replacement program's live reply last, or an empty string for EOF,
GetKey or buffered input.

```sh
./djinn run -- windows-x64-short-continue-smoke
cargo xtask verify-ny-short-continue-transcript "$evidence/serial-tcg-96M-key.log" AB CD 1 E getkey Z ''
```

### Stream ROT13 until EOF

Use the [selectable image](#choose-either-windows-program-on-one-disk)
and a local copy of the reviewed ROT13 executable. The first chunk
must contain 1 to 16 printable ASCII bytes. After each write, type or
pipe a line no longer than the preceding write. The driver preserves
spaces and consumes the line ending. A blank line or end of input
closes the stream. Each reply has a 30-second deadline.

```sh
./djinn run -- windows-x64-stream "$image" /path/to/rot13.exe 'Hello, '
printf 'Ny!\nAB\nC\n' | ./djinn run -- windows-x64-stream "$image" /path/to/rot13.exe 'Hello, '
```

The piped example writes `Uryyb, Al!NOP` to `stdout-stream.bin` in
the printed directory. ROT13 requests 7, 3, 2 and 1 bytes after its
successive writes and exits 0 on EOF. Invalid local replies close
input and fail the command. [Stream mode](adr/0383-stream-windows-console-input.md)
runs a single program. The number of deliveries is determined during
the session. The guest keeps fixed storage while host traces grow.
The transcript verifier accepts up to 16 MiB per file.

Set `ANOMALOUS_ROT13_EXE` to use a local executable for the smoke test.
Set `evidence` to its printed directory for the replay. The input file
records the first chunk and every accepted reply, each followed by LF.

```sh
./djinn run -- windows-x64-stream-smoke
cargo xtask verify-ny-stream-transcript "$evidence/serial-tcg-96M-shrink.log" "$evidence/input-tcg-96M-shrink.txt"
```

### Launch another program after stream EOF

Use the [selectable image](#choose-either-windows-program-on-one-disk)
and local copies of both published x64 executables. Supply the first
ROT13 chunk, then the second program's mode and initial input. Send the
rest of the stream as in [stream mode](#stream-rot13-until-eof).
A blank line or end of input closes the first program's input.

```sh
printf 'Ny!\nAB\nC\n' | ./djinn run -- windows-x64-stream-relaunch "$image" /path/to/getkey.exe /path/to/rot13.exe 'Hello, ' getkey Z
printf 'Ny!\nAB\nC\n\nZYXWVUTSRQPONMLK\n' | ./djinn run -- windows-x64-stream-relaunch "$image" /path/to/getkey.exe /path/to/rot13.exe 'Hello, ' live 0123456789ABCDef
```

Both examples print `Uryyb, Al!NOP` before ROT13 exits 0. The driver
waits for the guest to release the first tasks and request a new
selection before sending the next executable. The first example runs
GetKey, which echoes `Z` and exits 122.

In the second example the blank line separates the two programs.
The first ROT13 finishes with a one-byte read limit. The fresh ROT13
takes a full 16-byte chunk, writes its result and accepts a separate
16-byte reply. Its output is `0123456789NOPQrsMLKJIHGFEDCBAZYX`.
Use `rot13` in place of `live` for up to 32 buffered bytes and no reply.
Use `getkey` with one printable ASCII byte. A failed first stream or
premature selection ends the session without starting another program.

Set `ANOMALOUS_GETKEY_EXE` and `ANOMALOUS_ROT13_EXE` to use local
executables for the smoke test. Set `evidence` to the directory it
prints. The verifier reads the first stream's input history. Its final
three arguments describe the second launch, with an empty reply for
GetKey, buffered input or immediate EOF.

```sh
./djinn run -- windows-x64-stream-relaunch-smoke
cargo xtask verify-ny-stream-relaunch-transcript "$evidence/serial-tcg-96M-key.log" "$evidence/input-tcg-96M-key.txt" getkey Z ''
cargo xtask verify-ny-stream-relaunch-transcript "$evidence/serial-tcg-320M-live.log" "$evidence/input-tcg-320M-live.txt" live 0123456789ABCDef ZYXWVUTSRQPONMLK
```

### Run two ROT13 streams in one boot

Select `stream` as the second mode. Give each process its first chunk
as an argument. A blank line in the pipe ends the first stream. Further
lines go to the new process after it writes its initial result.

```sh
printf 'Ny!\nAB\nC\n\nZYXWVUTSRQPONMLK\nNy!\nA\n' |
  ./djinn run -- windows-x64-stream-relaunch "$image" /path/to/getkey.exe /path/to/rot13.exe 'Hello, ' stream 0123456789ABCDef
```

The first ROT13 prints `Uryyb, Al!NOP` and finishes with a one-byte
read limit. The new ROT13 accepts two 16-byte chunks and two shorter
ones. Its output is `0123456789NOPQrsMLKJIHGFEDCBAZYXAl!N`. Both exit 0.
Each first chunk takes 1–16 printable ASCII bytes. Later chunks must
fit within the preceding write count for that process. A blank line
or end of input closes the current stream. With empty stdin each
program processes only its command-line chunk.

The [relaunch smoke test](#launch-another-program-after-stream-eof)
also records both histories. Each file contains only accepted inputs,
one per line, including the initial chunk. Preserve trailing spaces
and the final LF. Check the saved guest session without QEMU using

```sh
cargo xtask verify-ny-stream-pair-transcript \
  "$evidence/serial-tcg-96M-dual.log" \
  "$evidence/input-tcg-96M-dual-1.txt" \
  "$evidence/input-tcg-96M-dual-2.txt"
```

### Dedicated Windows images

Run `./djinn run -- windows-x64-getkey A` to boot the
[released GetKey application](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/c75e0d6f3402d9a81bcfb79f66c1cfda550f2475/README.md#run-getkey).
Omit the key for an interactive prompt. The driver checks a local
`ANOMALOUS_GETKEY_EXE` or downloads the pinned archive from LTR Data.
Use `windows-x64-getkey-inspect` for the PE reader,
`windows-x64-getkey-smoke` for five traced loads and nine expected refusals,
and `windows-x64-getkey-wine` for the optional comparison.

To [reuse a loader](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/c75e0d6f3402d9a81bcfb79f66c1cfda550f2475/README.md#build-once-and-launch-a-separate-file),
run `./djinn run -- windows-x64-getkey-image` with the freestanding SDK,
Oculus and QEMU. This step needs no publisher file or hosted SDK.
Then use `./djinn run -- windows-x64-getkey-launch IMAGE_DIR EXE [KEY]`.
Launch requires the hosted SDK, QEMU and the Rust host verifier. It
sends the file after the guest signals readiness and reuses the disk.

Run `./djinn run -- windows-x64-rot13 'Hello, Ny!'` for the
[released Windows text filter](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/c75e0d6f3402d9a81bcfb79f66c1cfda550f2475/README.md#run-rot13).
Use `ANOMALOUS_ROT13_EXE` for a local copy. The driver otherwise selects
the pinned x64 archive. Use `windows-x64-rot13-image` to build without the
file, then `windows-x64-rot13-launch IMAGE_DIR EXE [TEXT]` to reuse it.
The input accepts 1–32 printable ASCII bytes. For example,
`./djinn run -- windows-x64-rot13 'Hello from the second delivery!'`
returns `Uryyb sebz gur frpbaq qryvirel!` in two writes.
`windows-x64-rot13-smoke` traces 13 samples and checks the refusal paths.
`windows-x64-rot13-wine` runs the same samples on the host.

Both disks compile the [same Ny placement code](adr/0303-share-windows-image-placement.md)
with separate profiles. Their smoke tests also check that overlapping
sections and out-of-range 64-bit thunk values produce no transfers.
In the evidence directory, compare `plan/expected-spans.txt` with
`plan/linked-spans.txt` and inspect `plan/visits.txt` for each refusal.

### Interactive ROT13

To supply more text while the utility runs, start with 1–16 printable
ASCII bytes. Keep the trailing space in the example below.

```sh
./djinn run -- windows-x64-rot13-live 'Hello, '
```

Wait for `ROT13 first write: Uryyb, `, type `Ny!` and press Enter. The
combined result is `Uryyb, Al!`. The program asks for up to the previous
write count on its next read. A blank line or closed stdin ends input.
You have 30 seconds to respond. The host reports invalid input or timeout
after closing the guest's input and checking its exit.

Reuse a disk built with the live protocol through
`windows-x64-rot13-live-launch IMAGE_DIR EXE FIRST`. The
`windows-x64-rot13-live-smoke` target tests early EOF, short and full
responses and three invalid serial frames after the first write.
See [ADR 0301](adr/0301-accept-windows-input-after-a-write.md) for replay
and the limits of this interactive mode.

## Maintain the build commands

The [Matrix entry point](../.execute/djinn/code/src/main.matrix) checks
the project manifest. A [Python adapter](../.execute/djinn/code/scripts/anomalous.py)
dispatches [system](../.execute/djinn/code/scripts/anomalous_targets.py)
and [component](../.execute/djinn/code/scripts/anomalous_components.py)
targets. The Rust [image builder](../tools/xtask/) still controls linking,
image layout and boot assertions. A workspace-wide Cargo build would
select the host linker for freestanding vessels. Use the named targets
to preserve their individual build settings.

The provider tests use the assembled workspace and Python Markdown.
To run the tests and inspect the underlying image builder's commands, use
the following from the repository root.

```sh
./setup.sh --components
python3 -B -m unittest discover -s tools -p 'test_djinn*.py'
cargo run --locked --package xtask -- --help
```

When changing the Matrix sources, rebuild the bundled executable with
a [compatible compiler](optional-runtime.md#other-sdk-consumers) using
`NIL_SDK=/absolute/path/to/sdk sh .execute/djinn/code/scripts/build.sh`.
After reviewing the changes, run
`sha256sum .execute/djinn.an > .execute/djinn.sha256` and commit the
source, executable and checksum together. The
[architecture decision](adr/0230-use-djinn-for-anomalous-builds.md)
records the rationale and the division of responsibilities.

Djinn keeps Cargo output in `target/` and image artifacts in `build/`.
Use real directories for both. `./djinn clean` runs Cargo cleanup and
removes top-level `.bin`, `.debug`, `.elf`, `.img`, `.log`, `.o`, `.png` and
`.ppm` files in `build/`. Copy any captures you intend to keep first.
Use `./djinn run -- oculus-clean` for Oculus build output and
`./djinn run -- eidolon-clean` for reference and test Python caches.
