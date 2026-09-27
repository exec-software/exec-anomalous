# Native execution and compatibility readiness

Date: 2026-09-26

This audit separates implemented mechanisms from proposed formats and the
remaining execution prerequisites. It does not stabilize an ABI or select wire
fields. The user has selected kernel foundations first, then the native
execution contract, Linux ELF compatibility, and macOS afterward. Windows
remains an independent future veil rather than a prerequisite for that order.

## What exists

| Boundary | Implemented evidence | Limit |
| --- | --- | --- |
| Native rites | `anomalous-abi` has fixed-width 40-byte call/reply prefixes, explicit rights declarations, bounded payload classifications, and little-endian helpers; accepted ADR 0019 proves task-bound admission. | Experimental operation numbers and schema; declaration is not authority, and this is not a stable application or syscall ABI. |
| Semantic invocation | `invocation_header` carries shared human/machine intent and identity fields. | Its documented milestone-0 representation is target-native; canonical serialization and version negotiation remain open. |
| Fixed native execution | Build tooling inspects linked vessel ELF files; feature/development runtimes copy known payloads into owned mappings and construct internal task bounds. | No versioned general launch descriptor, runtime artifact loader, or arbitrary application admission. |
| Scheduling and isolation | Accepted proofs cover private roots, generational identities, two PIT preemptions, exact known faults, restart, copied IPC, and bounded wake paths. | These are fixed experiments, not a production dispatcher or general process lifecycle. |
| Memory planning | Kernel-private, unsafe-free planners validate up to eight user regions, eight exclusions, exact executable membership, and a 32-frame user-tree budget; separate typed physical/high-half virtual geometry supports checked range translation. All 19 new tests and 23 regression targets passed. | Metadata only: no leases, pointers, page-table construction, activation, live low-address mapping, or allocation rollback. |
| Owned inactive construction | A retained stage owns the planned table arena and per-region data leases, populates and validates every entry, and supports cleanup retries after partial failure. A temporary supervisor RW+NX high alias supplies privileged access under the bootstrap root. All 24 regression targets passed, including two-size memory proofs under TCG and KVM. | User-only roots remain inactive and contain no resident kernel mappings. The alias is a temporary BSP proof; no permanent layout, low-root activation, global W^X, or general application launch. |
| Window content | Native immutable RGB8 frames, granted content owners, clipping, and complete-frame publication are implemented. | Producer and compositor share one trusted workspace vessel; no independent application or foreign graphics protocol. |
| Reliquary and Covenant | Proposed architecture describes native entry/segment records, versioned chunks, governed context, provenance, signatures, and immutable generations. | No implemented native artifact encoding, constrained parser/loader, signature policy, package resolver, or transactional artifact store. |
| Compatibility veils | Proposed ADR 0008 separates Linux, Windows, and macOS adapters from native mechanisms. | No Linux ELF execution, Linux syscall personality, Mach-O execution, or Darwin personality. |

The implementation anchors are
[`anomalous-abi`](../../crates/anomalous-abi/src/lib.rs),
[`rite` admission](../../kernel/src/rite.rs),
[`task_bounds`](../../kernel/src/task.rs),
[`workspace_runtime`](../../kernel/src/arch/x86_64/workspace_runtime.rs), and
[`xtask` ELF inspection](../../tools/xtask/src/main.rs). Reliquary's
[package architecture](package-management.md) explicitly labels its design
unimplemented. Accepted [ADR 0019](../adr/0019-define-first-supervised-vessel-rite-abi.md)
explicitly excludes a stable syscall ABI. Therefore a claim that the native
artifact/ABI format is already done would be incorrect.

The existing host ELF inspector requires section and section-name tables and
uses host allocations. Its workspace caller requires exact linked addresses,
two fixed load segments, and no dynamic imports, relocations, or TLS. It is
build validation, not a general runtime ELF loader; it should not become one
by moving the same parser into ring 0.

## Kernel prerequisites still open

| Gap | Current restriction | Required later evidence |
| --- | --- | --- |
| Sustained dispatch | ADR 0015 proves two switches; proposed ADR 0039 now proves 64 switches, one exact fault, and 16 sole-runnable ticks under TCG/KVM, with all 23 validation targets passing. | The proof remains bounded, GPR-only, and feature-local rather than a production dispatcher; VirtualBox guest execution was blocked by host KVM ownership of AMD-V. |
| User/kernel address separation | The owned mapper reserves all of PML4 slot zero (512 GiB) for a borrowed supervisor branch, although the bootstrap identity map covers only the first 4 GiB. The kernel is linked at physical/virtual 1 MiB, and allocator/table access uses physical addresses as pointers. | A durable kernel/direct-map separation before ordinary low user mappings. Raising capacities or clearing a reserved-slot check alone would not preserve kernel execution and physical-memory access. |
| User mapping geometry | The live address-space manager still admits three extents in one leaf-table branch. Proposed ADR 0042 separately builds inactive multi-branch trees with retained ownership and retryable cleanup. | Integrate admitted user geometry with resident supervisor mappings and a valid privileged access path, then prove safe root activation and exact teardown. |
| Executable return bounds | `task_bounds` describes one contiguous code interval; fixed scheduler return checks also require the fixture stack top. | Exact membership in admitted executable intervals so gaps stay non-executable, plus valid in-bounds resumed RSP values for ordinary calls and stack frames. Entry-stack alignment and resumed-stack validation are distinct contracts. |
| Execution state | Current fixtures are GPR-only; CR0.TS denies inherited floating-point/SIMD state, and there is no TLS-base contract. | Explicit supported CPU-state profile, initialization and isolation across switches; later FPU/SIMD and FS/GS/TLS preservation before workloads requiring them. |
| User memory access | Existing rites use fixed inspected mailboxes and bounded copies. | Permission-checked arbitrary-range access, overflow/page-boundary handling, safe copy failure, and task-generation binding before a foreign pointer ABI. |
| Fault and lifecycle policy | Current containment accepts exact known fixture or development faults. | Task-local handling of the selected application fault classes, safe termination/observation, general launch teardown, and stale-authority rejection. |
| General launch | Native payload locations, resource profiles, entry points, and grants are selected by the fixed runtime. | Failure-atomic creation from an inert immutable load plan, explicit budgets, initialized storage, exact task ownership, and authority supplied separately from the parsed plan. |

The mapper restrictions are visible in
[`address_space`](../../kernel/src/arch/x86_64/address_space.rs), the kernel
placement in [Threshold's kernel linker script](../../boot/threshold/x86_64/kernel.ld),
and fixed return checks in
[`scheduler_test`](../../kernel/src/arch/x86_64/scheduler_test.rs). Current context
limits and generic-runtime exclusions are recorded in the
[kernel architecture](kernel.md). Removing one restriction does not remove the
others. A deliberately small GPR-only static fixture may precede broader CPU
state support, but its coverage must remain explicit. No single proof can mark
the whole kernel ready for arbitrary Linux programs.

The low-address issue is an ownership hazard, not only an address-range
restriction. While a user root is active, remapping a low virtual page can
redirect a kernel access that casts the same physical address to a pointer.
The kernel, page-table walker, allocator clearing/copy paths, interrupt/fault
entry, and saved transition state must retain valid privileged access while
user virtual mappings vary. The next mapping proof should separate user
geometry from privileged physical access, then demonstrate multiple owned
page-table branches, independent permissions, failure-atomic rollback, and
complete teardown. A temporary supervisor-alias bridge would itself need
explicit resident-range and collision rules; a durable high-half layout is
another design choice. This audit selects neither layout and does not permit
simply removing the PML4-slot-zero reservation.

## Modular implementation order

1. **Complete the selected kernel foundation gates.** Start with sustained
   dispatch and the sole-runnable timer path. Then resolve launch address
   geometry, ownership/rollback, context profiles, user-copy, and task-local
   fault handling for the first promised executable tier.
2. **Define a versioned native launch contract.** Keep it independent of ELF,
   Mach-O, PE, and foreign syscall numbers. It should describe bounded execution
   segments, entry/stack state, resource limits, and requested rights, with
   checked extents, zero-fill, non-W+X mappings, and failure-atomic ownership.
   Start with an immutable in-memory plan and tested native admission before
   selecting a serialized wire representation. The kernel independently
   validates the compact description and receives authority separately;
   untrusted requested rights never grant themselves.
3. **Implement native Reliquary execution framing.** A constrained parser can
   validate a versioned execution envelope and produce the same native launch
   description. Document required/optional records, unknown-version handling,
   bounded parsing, and trust/provenance boundaries. This is distinct from
   completing signatures, governed context, packaging, and Covenant activation.
   These fields and encodings need their own ADR and tests; none are invented
   or frozen by this audit.
4. **Add a separate Linux ELF adapter.** Begin with a published bounded static
   x86-64 profile. ELF admission validates a borrowed image and produces an
   inert load plan; it grants no memory, task, or execution authority. Reject
   unsupported interpreter, dynamic-linking, relocation, TLS, and executable
   stack requirements explicitly. Kernel launch consumes only the native
   contract, not an ELF parser.
5. **Prove a Linux execution personality.** Define the initial process stack,
   argument/environment/auxiliary-vector state, trap routing, user-copy,
   supported syscalls and errors, and terminal cleanup. A static fixture with a
   very small published syscall set is the first evidence, not general Linux
   compatibility. Memory, files, signals, threads, libraries, and graphics
   protocols need further tiers and separate proofs.
6. **Develop macOS independently after the Linux target.** Reuse native launch,
   ownership, task, and rendering mechanisms while providing a separate Mach-O
   loader and Darwin/Mach/BSD behavior. macOS uses Darwin/XNU, whose
   [official source](https://github.com/apple-oss-distributions/xnu) describes its
   Mach and BSD foundation. It does not inherit Linux's syscall or executable
   contracts. ADR 0008's independent feasibility gate still applies.

“Final stop” describes the intended common native boundary for adapters here;
it is not the name of an implemented protocol. Linux-specific and Darwin-specific
structures must not leak into the common kernel contract. The existing native
rite and semantic invocation contracts must also state their own serialization,
versioning, authority, and compatibility policies before any stable-ABI claim.

Proposed [ADR 0040](../adr/0040-separate-entity-identity-authentication-and-authority.md)
and the [identity design](identity-and-authority.md) add an authentication
constraint on that launch boundary: an entity name, credential assertion,
artifact signature, or foreign UID must not manufacture execution authority.
An authenticated user-space service must bind admitted authority to the exact
live native task/channel and retain its revocation semantics. Future biometrics
verify a human locally for key use; they add no biometric fields or special
administrator identity to the kernel ABI. This binding remains unimplemented.

## Current owned-construction increment

Proposed [ADR 0042](../adr/0042-prove-inactive-owned-user-mapping-construction.md)
implements [retained staged ownership](../../kernel/src/arch/x86_64/owned_mapping.rs),
[temporary privileged physical access](../../kernel/src/arch/x86_64/physical_access.rs),
and a [native construction proof](../../kernel/src/arch/x86_64/owned_mapping_test.rs).
Four regions use seven data frames, nine table frames, and five noncopyable leases.
The proof checks every mapping and guard, injects five allocation-clear failures,
one population-write failure, and six cleanup-clear failures, then verifies exact
resource restoration and high-alias removal. The original root remains selected.
Host tests additionally cover all population writes and every readback position
of a four-table fixture. Focused checks and all 24 regression targets passed,
including the 96-MiB/320-MiB memory proof under both TCG and KVM. Evidence is in the
[Owned Mapping Construction Log](../../notebook/Development/2026-09-26%20Owned%20Mapping%20Construction%20Log.md).

This closes a bounded inactive construction/cleanup proof. The next native gate
must preserve executing kernel code, stacks, descriptors, and physical access
under a root containing admitted user mappings. These user-only roots cannot be
selected safely. Their readiness flag does not confer activation authority, and
the retained bootstrap identity alias still prevents a global W^X claim.

## Previous memory-planning increment

Proposed [ADR 0041](../adr/0041-plan-bounded-user-mappings-and-physical-access.md)
implements inert [user mapping plans](../../kernel/src/arch/x86_64/mapping_plan.rs)
and [physical-window geometry](../../kernel/src/arch/x86_64/physical_window.rs).
The four-region host example includes code at 4 MiB, read-only data crossing a
2-MiB table boundary, separate writable data, and a distant guarded stack. Its
seven data pages need nine user-tree table frames. Independent page enumeration
checks the branch counts. These are planned addresses, not active translations;
the existing bootstrap PML4-zero reservation still applies to the live mapper.
Focused checks and all 23 regression targets passed; the normal, dispatcher,
and workspace images remain byte-identical to the preceding checkpoint. See the
[User Mapping Plan Log](../../notebook/Development/2026-09-26%20User%20Mapping%20Plan%20Log.md).

ADR 0042 consumes these plans for owned inactive construction. Planning itself
remains side-effect-free and proves neither allocation cleanup nor activation.

## Previous sustained-dispatch checkpoint

Proposed [ADR 0039](../adr/0039-prove-bounded-sustained-native-dispatch.md) selects
the sustained-dispatch proof. It introduces no artifact format or foreign
personality and leaves the existing desktop available for development. See the
[Sustained Native Dispatch Log](../../notebook/Development/2026-09-26%20Sustained%20Native%20Dispatch%20Log.md)
for implementation and validation evidence. All 23 validation targets passed,
including final TCG/KVM proofs and retained desktop regressions. A separate
VirtualBox attempt was blocked by host KVM ownership of AMD-V and its isolated
VM was cleaned up. These results close this bounded proof, not the remaining
execution prerequisites above.
