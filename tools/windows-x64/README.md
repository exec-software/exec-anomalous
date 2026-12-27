# Windows x64 console experiment

The [console client](client.c) calls `KERNEL32.dll!GetStdHandle` and
`WriteFile`. It writes `ny saw the rite succeed` with no newline and
returns the byte count, 23. The same PE32+ file supplies the successful
path for a Wine comparison on Linux and a user-mode test in Anomalous.

The guest runs the client's compiled section inside the supervised Ny
vessel. The build binds two imports before boot. **Anomalous cannot
launch arbitrary Windows executables.** This experiment supplies no DLL
loader, process environment, NT syscalls, CRT, TLS, exception handling,
GUI or 32-bit support.

## Run the checks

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

## Read the evidence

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
