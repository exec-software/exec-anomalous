# Windows x64 on Anomalous

Anomalous runs two published [LTR Data command-line utilities](https://www.ltr-data.se/opencode.html/#CmdUtils)
in separate opt-in images. GetKey echoes one key and sets an exit code.
ROT13 changes text in a writable buffer and reads again until EOF.
Both run the publisher's original x64 instructions in a supervised
user task. Neither image needs Windows or Wine in the guest.

## Run ROT13

From the repository root on x86-64 Linux, initialize Oculus and install
the [freestanding Ny vessel SDK](../../docs/optional-runtime.md#uniscreen-guest).
The build uses Rust, GNU binutils and QEMU with TCG logging. The driver
accepts `ANOMALOUS_ROT13_EXE` pointing to the [reviewed release](../../notebook/Development/2026-12-28%20Windows%20x64%20text%20filter.md).
Otherwise it uses curl and unzip to extract only `rot13.exe` from the
[publisher's x64 archive](https://static.ltr-data.se/files/win64/exefiles.zip).
Both paths verify the file digest. A hosted NIL SDK is optional for this profile.

```sh
python3 -I -B tools/source_units.py init oculus
./djinn run -- windows-x64-rot13 'Hello, Ny!'
```

Expect `ROT13 (tcg 96M) printed Uryyb, Al! and exited 0`. The default is
`Hello, Ny!`. Quote a single string of 1–16 printable ASCII characters.
The driver sends the length and text after the guest accepts the PE.
The [Ny planner](plan/rot13.ny) checks four sections and resolves five
imports. The guest verifies 524 prepared bytes and 8,192 zeroed bytes.
The application receives a short read, modifies the data, writes the
counted result, receives a successful zero-byte read and exits.

Build a disk without the publisher file and reuse it with an external
copy. Set `image` to the printed ROT13 image directory. Launch uses
the host verifier and QEMU, with no SDK or source units required.

```sh
./djinn run -- windows-x64-rot13-image
image=/absolute/path/to/rot13-image-directory
exe=/absolute/path/to/rot13.exe
./djinn run -- windows-x64-rot13-launch "$image" "$exe" 'Hello, Ny!'
```

### Check the filter

```sh
./djinn run -- windows-x64-rot13-smoke
./djinn run -- windows-x64-rot13-wine
```

Both commands use ten samples covering every printable ASCII byte.
The guest test traces every launch at 96 or 320 MiB. It also repeats
the seven file refusal cases below, swapping WriteFile and Sleep for
the import-order test, then checks oversized, nonprintable and truncated
input after file acceptance. All refusals must precede application entry.
The optional Wine command runs only on the host.

In the printed evidence directory, `stdout-*.bin` holds bytes decoded
from the verified guest output. The 51 serial records include the
observed input and output in lowercase hexadecimal. To check the
second smoke sample from the repository root, use the following command.

```sh
cargo xtask verify-ny-filter-peer-transcript /absolute/path/to/serial-tcg-320M-48656c6c6f2c204e7921.log 'Hello, Ny!' 'Uryyb, Al!'
```

[ADR 0261](../../docs/adr/0261-run-a-windows-text-filter.md) describes
the single-chunk limit, the `Sleep(0)` behavior and the separate disk
for each reviewed application.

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

## Build once and launch a separate file

Build a loader disk with the freestanding SDK, Oculus and QEMU. This
command never downloads or opens GetKey. It also works with
`NY_RUNTIME_DIR` unset.

```sh
./djinn run -- windows-x64-getkey-image
```

Copy the printed `GetKey image directory` path into `image` below. Supply
the extracted publisher file as a separate argument. Launch uses the
hosted SDK for the Ny file checks and Cargo for the host transcript
verifier. It needs QEMU with TCG tracing. It does not rebuild the guest.

```sh
export NY_RUNTIME_DIR=/absolute/path/to/hosted/sdk
image=/absolute/path/to/the/printed/directory
exe=/absolute/path/to/getkey.exe
./djinn run -- windows-x64-getkey-launch "$image" "$exe" A
./djinn run -- windows-x64-getkey-launch "$image" "$exe" x
(cd "$image" && sha256sum -c verified.sha256)
```

The first run should echo `A` and exit 97. The second should echo `x`
and exit 120. Omit the key to use the prompt. Each launch checks the
seven files listed in `verified.sha256`, boots a private copy in snapshot
mode and saves fresh evidence. Use a loader you trust. These checksums
detect changes to files but do not authenticate the bundle.

## Check the application

```sh
./djinn run -- windows-x64-getkey-inspect
./djinn run -- windows-x64-getkey-smoke
./djinn run -- windows-x64-getkey-wine
```

The [Ny reader](getkey.ny) checks the sections, directories, import names,
thunks and metadata. Inspection needs only the hosted SDK and the input.
The smoke test boots the same image five times with different keys,
then checks seven expected refusals on that same disk.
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
cargo xtask verify-ny-sectioned-peer-transcript /absolute/path/to/serial-tcg-96M-65.log 65 97
```

## How the guest loads the file

The disk contains the [Ny planner](plan/getkey.ny), a digest, a placement
policy and a native template with empty code and import ranges. Look for
these events in a successful 51-record serial log.

1. `kernel.ny_vessel.ready` tells the driver to send the complete 9,864-byte
   file over COM1. The kernel checks the header, length and trailer.
2. The planner reads a private, non-executable copy, resolves five KERNEL32
   imports by name and submits seven transfers. After retiring the planner,
   the kernel checks the transfers against policy and hashes the original.
   `kernel.ny_vessel.image.accepted` reports the matching digest. Only then
   does the driver send the key.
3. `kernel.ny_vessel.image.prepared` accounts for 384 copied bytes and
   five bindings. The peer has its own checked image. The planner and
   original receive buffer have both been released.
   `kernel.ny_vessel.image.sections` confirms a read-only executable code
   page and a read-only, non-executable import page in the peer's page tables.
4. The original instructions call the [five user-mode bindings](getkey.S).
   `kernel.ny_vessel.peer.committed` records the input and echo. The next
   record gives the process exit code for the `peering` run.

GetKey's one-byte console calls use separate byte and DWORD locations in
the caller's live stack. A write may also read from the initialized data
after the five bound import addresses. [ADR 0260](../../docs/adr/0260-separate-windows-code-and-imports.md)
describes the range checks and the runtime placement on the code page.

The two user tasks reuse virtual addresses. Check `plan/visits.txt` for
the planner and `visits.txt` for application visits after its submission.
The driver retains the QEMU traces. Framing failures leave the traced
user address range empty.

| Change in the refusal test | Expected guest result | GetKey entries |
| --- | --- | ---: |
| Unknown frame version | `ny_plan_frame_invalid` | 0 |
| Length off by one | `ny_plan_length_invalid` | 0 |
| Stop after 200 file bytes | `ny_plan_transfer_failed` | 0 |
| Wrong trailer | `ny_plan_trailer_invalid` | 0 |
| Unknown import name | `ny_plan_declined` before any transfer | 0 |
| ReadFile and WriteFile swapped in both tables | Seven transfers, then `ny_plan_policy_mismatch` | 0 |
| First code byte changed | Seven transfers, then `ny_plan_digest_mismatch` | 0 |

[ADR 0256](../../docs/adr/0256-plan-a-windows-image-in-a-ny-user-task.md)
covers planning. [ADR 0257](../../docs/adr/0257-deliver-a-windows-image-after-boot.md)
covers delivery and identity. The [measurements](../../notebook/Development/2026-12-27%20GetKey%20external%20image.md)
compare the separate file with the previous guest and Wine.

The guest accepts one pinned release per boot. It cannot open arbitrary
files, load DLLs or run GUI or 32-bit programs.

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
`5ce04b9c771b`. Keep `NY_RUNTIME_DIR` pointed at the hosted SDK.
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

[ADR 0258](../../docs/adr/0258-exercise-windows-x64-console-imports.md)
defines the boundary. The [qualification log](../../notebook/Development/2026-12-27%20Windows%20x64%20Console.md)
records the tested versions and results.
