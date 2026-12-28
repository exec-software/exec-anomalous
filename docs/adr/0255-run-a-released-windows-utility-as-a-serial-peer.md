# ADR 0255 — Run a released Windows utility as a serial peer

- Status — Accepted for the pinned GetKey x64 release
- Date — 2026-12-27
- Related decisions — [0008](0008-isolate-foreign-platform-compatibility.md) and [0258](0258-exercise-windows-x64-console-imports.md)

## Context

ADR 0258 exercises two Windows imports with a program written for
Anomalous. That program shares Ny's task, prints a fixed string and
returns to its caller. It leaves three questions open. Can a released
Windows application process input that arrived after boot? Can it run
under its own grant and exit independently? Can we distinguish a genuine
application result from a matching supervisor message?

[LTR Data's GetKey](https://www.ltr-data.se/opencode.html/#CmdUtils)
is a Windows console application for batch files. It accepts one key,
echoes it and uses the process exit status to convey a result. Choose
the publisher's 64-bit distribution dated 2016-02-21. It is small enough
to review every instruction and has observable input-dependent behavior.
The program is an external test input. No executable, extracted section,
derived disk image or Windows runtime enters version control.

## Decision

Keep the experiment in the opt-in core tests. There is no new installed
service, public Dimension interface or compatibility claim for the
normal image. Use the existing Ny vessel's peer entry mechanism to launch
a second ring-3 task while Ny is parked. Each task has a separate address
space, stack, writable state, mailbox and authority. They use the same
prepared RX image. Only the peer enters GetKey.

### Image and calls

Require the exact archive digest on download and the whole PE digest
on every path, including a local copy. A [Ny reader](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/main/getkey.ny)
checks the AMD64 PE32+ headers, entry, three sections, directories, thunk
tables, names and unwind metadata. Validate the certificate extent as
file data. No Authenticode trust decision is inferred from its presence.

Keep all 154 bytes of the released code. The only image addresses it
uses are RIP-relative import references. Retain the original 4,096-byte
distance to the import table. The build places existing native code in
the gap and binds five addresses in a private copy of the read-only
data. Compare both sections against the published file, except for the
five independently checked pointers. The PE headers, padding, certificate
and exception table are not needed at execution. No fixup is applied
to a machine instruction. This reasoning applies only to this binary.

The [user-mode binding](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/main/getkey.S) supplies Win64
home space. GetStdHandle returns private input and output tokens.
SetConsoleMode accepts mode zero on stdin. ReadFile consumes a single
session byte. WriteFile copies one byte into a terminated local buffer for
the native text service. Both check the complete handle, the reviewed
stack slots, a count of one and a null fifth argument. ExitProcess
passes the application's status to the terminal task-exit rite.

### Authority and evidence

The default-off `ny_serial_peer_test` profile reads one printable ASCII
byte from COM1 after announcing readiness and before task entry. Only
the supervisor touches the UART. The serial peer's grant of 37 permits
exactly session input, console output and exit. The ordinary peer still
has only console output and exit. No kernel code interprets a Windows
file, import, handle or character conversion.

The supervisor checks the input delivery, the committed echo and the
submitted byte-sized status. It logs the actual output before the copy
is cleared. The host independently checks the exit value against the
program's behavior. Extend the existing Rust payload selector and strict
48-event verifier in place so the two peer profiles share all lifecycle,
denial and recovery checks. Each profile requires its own entry symbol
and transcript. All new PE parsing lives in Ny. Shell code drives the
existing build and QEMU tools.

## Consequences

A real, separately supervised application can run without a full Windows
runtime. The build still prepares one trusted image for one binary.
This does not implement arbitrary PE loading, a PEB or TEB, dynamic
libraries, general file handles, asynchronous I/O, exception dispatch,
normal Windows process startup, graphical applications or 32-bit code.
An independently packaged Windows veil and general image admission
remain separate decisions.

## Verification

Follow the [GetKey guide](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/main/README.md#run-getkey).
Compare the echoed byte and actual exit status with Wine. Trace entry,
both standard-handle requests, all other imports and the two native
returns under TCG. Require the parked task to resume, every release to
restore the frame count and the ordinary peer to retain its existing
behavior. Reject altered inputs before guest construction. Recheck the
original two-client proof and normal-image exclusion independently.
