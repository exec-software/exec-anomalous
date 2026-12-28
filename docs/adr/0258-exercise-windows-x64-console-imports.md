# ADR 0258 — Exercise Windows x64 console imports in the Ny vessel

- Status — Accepted for the two opt-in fixtures
- Date — 2026-12-27
- Related decisions — [0008](0008-isolate-foreign-platform-compatibility.md), [0051](0051-prove-userspace-elf-loading-against-native.md), [0183](0183-qualify-ny-link-admission.md) and [0212](0212-start-android-with-the-native-ndk.md)

## Context

A PE file describes placement and imports. It cannot establish whether a
Windows caller can use an Anomalous service. The Linux tests enter the
kernel through Linux syscalls. An x64 Windows console program can instead
call an imported function with a 64-bit handle, a 32-bit count, two
pointers and a fifth argument on the stack. That call exercises a different
boundary without requiring a particular Windows release's syscall numbers.

Start this experiment alongside the other platform work. The Linux,
Android and native application baselines retain their independent gates.

## Decision

Qualify one **binary calling convention and API translation** path inside
the existing ring-3 Ny test vessel. Keep the code in the core verification
suite, like the Android NDK fixture. It adds no installed service, new
process type, kernel operation, grant or public Dimension interface.

Build the [foreign client](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/main/client.c) with Clang's
Windows MSVC target. C supplies independent evidence of the compiler's
LLP64 layout and call sequence. A local import definition gives LLD the
two published names. Neither client uses a CRT or a vendor implementation.
Use Wine as an independent host comparison for the positive case.

The [Ny reader](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/main/inspect.ny) accepts the one-section
AMD64 console profile. Require a file-backed executable entry before the
import descriptor, one readable and executable section, no writable
section, two matching unbound thunk tables, exact names and terminators,
and no directories beyond imports and the IAT. Reject other profiles with
a reason. This analysis yields offsets only. Separately require the exact
SHA-256 and layout of a reviewed build before execution.

In a private build, retain the Ny program, its allowed symbols and the
kernel's console checks. Route the Ny confirmation through the Windows
entry. The two reviewed sections use only relative code and data references.
Copy their initialized bytes at unchanged relative offsets and bind just
the two IAT words to [guest functions](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/main/bridge.S).
The resulting user image is RX throughout execution. The guest does not
map the complete PE at its preferred base or perform general relocation.

The bridge provides 32 bytes of home space and checks call alignment.
It translates the standard output selector to a private 64-bit token.
Only the exact token, the pinned 23-byte string, the reviewed stack
out-parameter and a null fifth argument can reach the native console
binding. Reject a different output address before writing through it.
Clear a valid count before other checks. Preserve RDI and RSI across
the integer-only native call, return a Windows BOOL and write back a
DWORD count. The PE returns its count to Ny. Ny continues its input,
yield and Matrix reply sequence and exits 42.

## Alternatives

A host parser alone leaves the calling convention untested. A mock written
on both sides in assembly could agree on the wrong register or stack slot.
Embedding a Windows runtime would couple this proof to a much larger set
of dependencies. The small guest binding leaves the kernel's existing
ownership and service checks in control.

## Consequences

The client shares the vessel's address space and authority. The private
token is a routing value. The native task and its grant determine whether
a write can commit. A general loader will need isolated image ownership,
per-caller handles, checked buffer copies and an explicit process contract.
These fixtures cannot admit untrusted code. They cover no other handles,
dynamic binding, asynchronous I/O, last-error state, arbitrary buffers,
unwinding, SIMD context, IA-32 or GUI behavior.

The compiler pins deliberately make toolchain changes visible. Review the
instructions, stack slot, message and import locations again before changing
them. A future independently delivered veil needs its own package and a
separate admission decision.

## Verification

Follow the [Windows x64 guide](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/main/README.md).
Use the same console PE digest for Wine and the guest. Check the linked
section against the original, including the destinations of both IAT slots.
At 96 and 320 MiB require execution traces for the PE entry, both imports
and one native write return, plus the full Ny transcript and restored
resource counts. A second build must refuse a handle with a changed high
bit, a non-null fifth argument, a null output pointer, a short count and
a shifted input pointer before the successful call. Keep the ordinary
Ny and normal-image exclusion tests independent.
