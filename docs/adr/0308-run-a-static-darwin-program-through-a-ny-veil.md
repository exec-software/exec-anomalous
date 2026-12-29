# ADR 0308 — Run a static Darwin program through a Ny veil

- Status — Proposed
- Date — 2026-12-28
- Related decisions — [0053](0053-prove-a-supervised-userspace-syscall-veil.md), [0240](0240-implement-restricted-foreign-abis-ourselves.md), [0241](0241-admit-a-bounded-thin-mach-o-subset.md), [0242](0242-widen-the-caller-return-to-carry-a-darwin-failure.md) and [0259](0259-run-darwin-as-a-sibling-personality.md)

## Context

The host can describe a Mach-O image and exercise a Ny call policy. Neither
check shows that a program entered ring three, that its pointer survived a
64-bit trap, or that it resumed at the right instruction after a reply. The
smallest existing program that can demonstrate all three is the project's
403-byte x86-64 image. It makes a raw BSD write and then exits. It needs no
Apple code, libraries, dynamic linker or SDK.

## Decision

Use an opt-in kernel configuration, `darwin_application_test`, for exactly
this caller and one native Ny service. Share the existing long-mode SYSCALL
entry, register and floating-point capture, task ownership and sealed scheduler
handoff with the Linux proofs. Keep the two dispatchers mutually exclusive.
The combined presentation build selects neither dispatcher and packages
neither Darwin payload.

The kernel checks the image geometry, thread entry, code and message. Only
the host-built fixture can enter this path. Leave the first 4 GiB inaccessible
to the caller while retaining the supervisor mappings the kernel needs.
Place one read-execute page at `0x100000000`, enter at `0x100000168` and
supply a guarded two-page writable, non-executable stack ending at
`0x7ffefff00000`. The service has its own page tables, stack and heap.
Only the caller has SYSCALL enabled. Only the service can use the three
admitted native gate sites.

Capture the selector and six argument registers as 56 little-endian bytes.
Copy the message through the checked current-task path before switching
roots. Block the caller, bind the invocation to both task identities and
its sequence, and copy the record into the service's private Ny allocation.
The Ny policy decides the response. The controller checks the two expected
calls and results as assertions specific to this program.

On write, allow changes only to RAX, RDX and the carry bit of saved RFLAGS.
Check every word of the returned frame before IRETQ. On exit, consume the
second invocation, retire both tasks without returning to the caller, restore
the bootstrap CPU state and release all leases. Publish the captured bytes
only after checking the final accounting.

The service stays in Ny. A small assembly entry installs its heap and binds
the native gates. The existing Rust xtask owns the kernel link, ELF reader,
Ny SDK pins and QEMU transcript checks. Extend that same build and test path
so both embedded payloads can be compared byte for byte with their inputs
and checked for exclusion from the normal kernel. This adds no public rite,
file loader or application kit contract.

Under [ADR 0265](0265-assemble-the-public-workspace-during-setup.md),
the Ny service lives in `vessels/darwin-veil` and the policy and inspection
tests live in `tools/darwin`. Each is independently versioned and pinned
in the parent. Keep the existing `crates/macho-adapter` revision. Setup
checks out these public units. The SDK generation is an independent input.

## Alternatives

- Stopping at the first trap would establish arrival but leave the reply,
  second trap and terminal cleanup untested.
- Answering the call directly in the kernel would omit the service boundary
  and duplicate the policy already exercised in Ny.
- Accepting a host-supplied program would need a separate delivery and
  admission contract. The inspection command remains a read-only operation.

## Consequences

The guest proves one successful write and a terminal exit. The program itself
does not branch on the return value. The kernel checks the reply, and the
second syscall verifies that execution continued. Carry-set failures are
host-tested only. Dynamic loading, Mach IPC, arm64, arbitrary executables
and macOS applications remain outside this decision.

## Verification

With the [pinned guest SDK](../optional-runtime.md#pinned-guest-sdk), run
`./djinn run -- darwin-application-smoke`. It checks normal-image exclusion,
the linked payloads and trusted stack switch, then boots at 96 and 320 MiB.
Both logs must show the same ten bytes, one reply, two traps, status zero
and restored resources. The free-frame counts must differ by 57,344.
[The Darwin guide](https://github.com/exec-software/exec-anomalous-tools-darwin/blob/5601f48409804957a52a29b979b703dd69673153/README.md) covers independent file
inspection, host policy tests and replay of either serial log.
