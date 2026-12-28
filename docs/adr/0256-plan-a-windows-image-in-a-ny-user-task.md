# ADR 0256 — Plan a Windows image in a Ny user task

- Status — Accepted for the GetKey x64 proof
- Date — 2026-12-27
- Related decisions — [0008](0008-isolate-foreign-platform-compatibility.md), [0051](0051-prove-userspace-elf-loading-against-native.md) and [0255](0255-run-a-released-windows-utility-as-a-serial-peer.md)

## Context

[ADR 0255](0255-run-a-released-windows-utility-as-a-serial-peer.md)
ran a released program, but its private host build placed GetKey's code
and five resolved import addresses in the same template as the native Ny
program. Every task received those bytes. The run could prove the Win64
calls and their effects without ever reading a PE in Anomalous.

We need to observe the guest interpreting the file, resolving the imports
and constructing the application's image. Keep the parser outside the
kernel and keep control of executable memory with the existing owner.

## Decision

Retain the host digest pin, independent hosted Ny inspection and
one-byte serial test. Replace the prebound GetKey image in that test.
The isolated build carries three distinct inputs in kernel read-only
data. They are the complete publisher file, a freestanding Ny planner
and a native task template with two zero-filled ranges. The template's
fixed policy records the linked destinations, five allowed binding
addresses in alphabetical order and seven approved transfers.

### Plan in user space

The default-off `ny_planned_peer_test` starts a separate task before
creating the application. Grant only `task_exit`. The [Ny planner](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/main/plan/getkey.ny)
reads the full 9,864-byte file in a private non-executable copy. The
three added pages extend its writable extent, keeping the three-mapping
limit and the stack guard. Native tasks and the peer keep their original
stack addresses. The [assembly boundary](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/main/plan/entry.S)
implements freestanding entry, bounded reads, literal comparisons,
fixed-width record stores and the existing terminal rite.

Check the PE32+ layout, directories, section attributes, entry point,
unwind record, import descriptor, lookup and address tables, names and
terminators. Resolve the five imports by name. A successful offer has
seven records of four little-endian 32-bit integers each.

| Field | Meaning |
| --- | --- |
| Source | 0 selects the file, 1 selects the approved binding table |
| Source offset | Byte offset within the selected source |
| Destination offset | Byte offset relative to the first empty range |
| Length | Number of bytes to copy |

The first record selects all 154 machine-code bytes. Five records
select eight-byte binding words in the order discovered in the file.
The last record selects the remaining 190 bytes of read-only data.
Preserve the original 4,096-byte distance between code and imports.
This reviewed program only uses RIP-relative references to those slots.

### Admit and populate

After the sole terminal rite, restore the kernel root, check the planner's
status and input, and snapshot the 112-byte offer. Retire the task, clear
its leases and check accounting before deciding whether to launch. A
declined file and a valid plan that disagrees with policy have distinct
failure reasons. Neither path creates a peer.

The [admission check](../../kernel/src/arch/x86_64/ny_peer_plan.rs)
requires byte-for-byte agreement with the independent policy and verifies
source bounds, placement, disjointness, zero-filled destinations and
one use of every approved binding. The kernel receives no user pointer,
entry address, page permission, grant or Win32 operation from the offer.
Only the immutable original file and linked table supply copied bytes.

Populate the peer's private code lease before creating its user mappings.
Check every byte after mapping, including the gaps and policy. Only the
peer receives the loaded image. No user mapping is both writable and
executable. The existing supervisor identity alias remains writable.
This proof makes no system-wide W^X claim.

### Evidence and tradeoffs

Emit one preparation record after checking the sealed peer image.
It accounts for the planner's exit and retirement separately from the
six existing native runs and their peer. Extend the existing Rust xtask
image selector and strict transcript checker in place to share the same
boot, grant, delivery, exit and cleanup checks across profiles. This
avoids introducing a second host verifier. PE interpretation is in Ny.
The shell drives the existing SDK, linker, QEMU and trace tools.

The extra task and complete input increase the proof's memory and build
cost. Keeping an independent policy limits the loader to this exact
release and detects an unexpected result even from a successful parser.
The file is still supplied at image build time. Both live ranges use
the existing RX extent. There is no general section mapper, DLL loader,
relocation support, process environment, exception dispatcher or new
public Dimension interface. The normal image is unchanged.

## Verification

Follow the [GetKey guide](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/main/README.md#check-the-application).
Run `cargo test --locked -p kernel --lib ny_peer_plan` and
`cargo test --locked -p xtask ny_vessel`. The guest smoke test
checks empty template slots and traces the Ny planner before the original
program. A changed import name must be declined with zero transfers.
Swapping two paired imports must produce seven transfers and a policy
mismatch. Neither refusal may reach application entry. Compare the
printable-key sweep with Wine and rerun the ordinary Ny vessel proof.

Run `./djinn run -- normal-exclusion` without a publisher file. The
existing xtask normal-image audit checks linked task and carrier symbols,
the native payload header, test messages and the combination of three
NUL-terminated import names shared by the PE and planner. The checks
also cover a detached input without the wrapper's symbol names. These
markers detect accidental inclusion of the reviewed artifacts. They
do not identify every possible executable.
