# Windows x64 on Anomalous

The opt-in guest runs [LTR Data's GetKey](https://www.ltr-data.se/opencode.html/#CmdUtils),
a Windows console utility for batch files. It echoes one key and exits
with a value the caller can use. Anomalous executes the publisher's
original x64 instructions in a supervised user task. No Windows installation
or Wine runtime is needed in the guest.

## Run GetKey

Start at the [repository root](../../readme.md#boot-in-qemu) on x86-64 Linux.
Use the [hosted NIL SDK](../../docs/optional-runtime.md#choose-an-installed-sdk)
with checked binary readers for the PE inspector. Guest builds also need
the Ny vessel's [pinned freestanding SDK](../xtask/src/ny_vessel_artifact.rs)
in `runtime/`, the pinned Oculus source and QEMU with TCG logging.
The default download uses curl and unzip.

```sh
export NY_RUNTIME_DIR=/absolute/path/to/hosted/sdk
python3 -I -B tools/source_units.py init oculus
./djinn run -- windows-x64-getkey A
```

The final line should read `GetKey (tcg 96M) echoed A and exited 97`.
Omit `A` to enter one printable ASCII character at the prompt. Use a
sample character. The test records its numeric value in a serial log.
Djinn returns success when the observed result passes verification.
The application's exit code appears in the log and the final line.

The [driver](getkey.sh) downloads the
[publisher's archive](https://static.ltr-data.se/files/win64/getkey64.zip)
into a fresh directory under `build/windows-x64/`. To use a local copy,
set `ANOMALOUS_GETKEY_EXE` to the path of the extracted x64 `getkey.exe`.
The driver checks the entire file against the
[recorded digest](../../notebook/Development/2026-12-27%20GetKey%20x64.md)
in both cases. A different build stops before execution. Keep the program
and images containing its code local. See the [notices](../../notice.md).

## Check the application

```sh
./djinn run -- windows-x64-getkey-inspect
./djinn run -- windows-x64-getkey-smoke
./djinn run -- windows-x64-getkey-wine
```

The [Ny reader](getkey.ny) checks the sections, directories, import names,
thunks and metadata. Inspection needs only the hosted SDK and the input.
The smoke test boots the same image five times with different keys,
then checks two expected refusals using private copies of the file.
The optional Wine command runs the executable on Linux with
redirected input and output in a temporary prefix.

| Key | Echo | Application exit |
| --- | --- | ---: |
| `A` | `A` | 97 |
| `a` | `a` | 97 |
| `Z` | `Z` | 122 |
| `7` | `7` | 55 |
| `@` | `@` | 96 |

For all 95 printable characters, the guest sweep requires KVM access.
It keeps the five TCG instruction traces and adds 95 KVM boots. The
Wine sweep checks the same characters on the host.

```sh
ANOMALOUS_GETKEY_SWEEP=1 ./djinn run -- windows-x64-getkey-smoke
ANOMALOUS_GETKEY_SWEEP=1 ./djinn run -- windows-x64-getkey-wine
```

Each invocation prints the evidence directory. Look in `results.txt`
for the observed outcomes. The guest run also retains `visits.txt`, the
traces and one serial log per input. A serial log records the committed
echo, the peer's exit, Ny's continuation and resource recovery. Replay
the log for `A` with the expected decimal input and exit values.

```sh
cargo xtask verify-ny-planned-peer-transcript /absolute/path/to/serial-tcg-96M-65.log 65 97
```

## How the guest loads the file

The build checks the entire executable, then carries it alongside an
independent [Ny planner](plan/getkey.ny) and a native template with empty
code and import ranges. In the guest, the planner reads a private copy of
the PE, looks up each KERNEL32 name and submits seven copy requests. It
can only exit. After it retires, the kernel checks the requests against
the reviewed policy and populates private pages for GetKey. The original
instructions call the [five user-mode bindings](getkey.S). GetKey can
read one key, echo one byte and exit.

In a successful serial log, look for `kernel.ny_vessel.image.prepared`
immediately after readiness. It records 9,864 input bytes, 384 bytes
copied, five bindings and a retired planner. The two address spaces
reuse virtual addresses. Check `plan/visits.txt` for the planner and
`visits.txt` for application visits after the planner's submission.
The full QEMU traces and both slices are retained.

| Change in the refusal test | Expected guest result | GetKey entries |
| --- | --- | ---: |
| Unknown import name | `ny_plan_declined` before any transfer | 0 |
| ReadFile and WriteFile swapped in both tables | Seven transfers, then `ny_plan_policy_mismatch` | 0 |

[ADR 0256](../../docs/adr/0256-plan-a-windows-image-in-a-ny-user-task.md) records the
boundary. See the [guest results](../../notebook/Development/2026-12-27%20GetKey%20guest%20loading.md)
for the comparison with the [previous prebound image](../../docs/adr/0255-run-a-released-windows-utility-as-a-serial-peer.md).
This proof still requires the exact release at build time. It cannot
open arbitrary files, load DLLs or run GUI or 32-bit programs. The
ordinary boot image contains no GetKey code.

## Original two-import console experiment

The [console client](client.c) calls `KERNEL32.dll!GetStdHandle` and
`WriteFile`. It writes `ny saw the rite succeed` with no newline and
returns the byte count, 23. The same PE32+ file supplies the successful
path for a Wine comparison on Linux and a user-mode test in Anomalous.

The guest runs the client's compiled section inside the supervised Ny
vessel. The build binds two imports before boot. **Anomalous cannot
launch arbitrary Windows executables.** This experiment supplies no DLL
loader, process environment, NT syscalls, CRT, TLS, exception handling,
GUI or 32-bit support.

### Run the two clients

Start at the [Anomalous root](../../readme.md#boot-in-qemu) on x86-64
Linux. Install Clang, LLD and LLVM tools with their `-18` command names.
The reviewed build used Ubuntu LLVM 18.1.3. Set `NY_RUNTIME_DIR` to a
[hosted NIL SDK](../../docs/optional-runtime.md#choose-an-installed-sdk)
containing `nilcompiler`, `nilinterpreter` and `nilstd/` with the checked
binary readers and `read_regular_bytes`.

```sh
export NY_RUNTIME_DIR=/absolute/path/to/hosted/sdk
./djinn run -- windows-x64-inspect
```

The [Ny inspector](inspect.ny) checks the headers, section, directories,
lookup table, import address table (IAT) and names. It tests rejection
of malformed inputs in memory. Each successful line gives the section's
file offset, its virtual size and three section-relative offsets for the
entry point, `GetStdHandle` slot and `WriteFile` slot. The build checks
the layout and SHA-256 of each locally built program. A mismatch stops
the run. Inspect the tool versions, headers and disassembly before
considering a different compiler build.

| Client | Expected layout | Guest behavior |
| --- | --- | --- |
| `console` | `512 264 0 168 176` | One successful write |
| `refusals` | `512 504 0 400 408` | Five refused requests followed by one successful write |

The guest needs QEMU with TCG execution logging, the pinned Oculus
source and the [Ny vessel's exact freestanding SDK](../../tools/xtask/src/ny_vessel_artifact.rs)
in `runtime/` at the repository root. Its manifest hash starts with
`7292b787e330`. Keep `NY_RUNTIME_DIR` pointed at the hosted SDK.
The two SDKs serve different stages.

```sh
python3 -I -B tools/source_units.py init oculus
./djinn run -- windows-x64-guest-smoke
```

For a separate host comparison, install Wine with x86-64 support and run
the following command. It creates a temporary Wine prefix under the run
directory and removes the prefix afterward. The comparison requires
exact stdout and a process status of 23. Only the ordinary console
client runs in Wine. The refusal cases test Anomalous-specific limits.

```sh
./djinn run -- windows-x64-wine-reference
```

### Read the evidence

Each invocation prints its new directory under `build/windows-x64/`.
The [driver](proof.sh) records tool and source identities, PE headers,
disassembly, layout and executable hashes. A guest run retains the Ny
ELF, its RX bytes, disk image, linked symbols, hashes, per-boot traces
and serial logs under each client. A Wine run retains `console/stdout.bin`.

The [bridge](bridge.S) replaces the two IAT slots at link time. The
driver compares every other byte of the admitted section with the PE,
checks both linked addresses and boots both images at 96 and 320 MiB.
Each `visits.txt` row gives the memory size, symbol, address and observed
execution count. Both builds must reach the PE entry, obtain stdout and
return from one native write. The refusal build must enter `WriteFile`
six times. The normal Ny serial transcript alone cannot prove those visits.

The supervisor checks exact console bytes, the native continuation,
denials and cleanup. Replay a retained serial log with
`cargo xtask verify-ny-vessel-transcript /absolute/path/to/serial-96M.log`.
The trace is separate evidence of which code produced the second write.

[ADR 0243](../../docs/adr/0243-exercise-windows-x64-console-imports.md)
defines the boundary. The [qualification log](../../notebook/Development/2026-12-27%20Windows%20x64%20Console.md)
records the tested versions and results.
