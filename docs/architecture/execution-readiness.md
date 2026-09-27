# Native execution and compatibility readiness

Date: 2026-09-27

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
| Resident activation | Proposed ADR 0043 adds explicit supervisor kernel/stack mappings and a retained activation session for two low-user roots; native evidence covers root switching, physical-alias collisions, exact CPL0 permission faults and complete restoration. | Bounded BSP proof only. No permanent layout, ring-3 launch integration, safe arbitrary user-copy, general fault policy, or global W^X. |
| Owned low-address user execution | Proposed ADR 0044 enters two real GPR-only tasks with owned roots, declared initialized-code membership, guarded stacks, four exact resumed reports, B's contained supervisor-read fault, A's exit, and complete lifetime cleanup. All 24 validation targets passed, including 96-MiB/320-MiB memory proofs under TCG and KVM, on 240 unchanged frozen source/configuration files. | Removable nonscheduled fixture with a private handshake. No general native launcher, syscall ABI, arbitrary user-copy, extended CPU-state ownership, or permanent layout. |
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
| User/kernel address separation | The legacy live mapper reserves all of PML4 slot zero (512 GiB) for a borrowed supervisor branch, although the bootstrap identity map covers only the first 4 GiB. The kernel is linked at physical/virtual 1 MiB, and allocator/table access uses physical addresses as pointers. | ADR 0043 demonstrates a bounded low supervisor island plus an independent high alias under two active low-user roots. Durable placement and migration of the live runtime remain open; raising capacities or clearing a reserved-slot check is insufficient. |
| User mapping geometry | The legacy live address-space manager still admits three extents in one leaf-table branch. ADRs 0042/0043 separately prove retained multi-branch ownership and CPL0 activation; ADR 0044 now exercises that owner with two real ring-3 task/circle lifetimes. | General failure-atomic launch and legacy-runtime migration remain open. The bounded three-region user fixture does not make arbitrary admitted plans runnable. |
| Executable return bounds | `task_bounds` describes one contiguous code interval; fixed scheduler return checks still require their fixture stack top. ADR 0044 separately admits one declared initialized executable interval, validates 16-byte initial/8-byte resumed stack alignment, and resumes two different noninitial RSP values. | Extend general launch and scheduler return admission to every supported executable interval, preserving gaps and complete operation bounds. The new proof does not migrate the fixed scheduler's checks. |
| Execution state | Current fixtures are GPR-only; CR0.TS denies inherited floating-point/SIMD state. ADR 0044 explicitly admits zero FS/GS/KERNEL_GS bases and preserves TS and TSS.RSP0, without providing TLS. | Expand the supported CPU-state profile and isolation across switches; later FPU/SIMD and FS/GS/TLS ownership before workloads requiring them. |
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
user virtual mappings vary. The bounded resident proof now separates user
geometry from privileged physical access and exercises two actual mixed roots.
It retains only explicit 4 KiB supervisor sections and stacks below 2 MiB, plus
a checked high alias of Threshold's reserved physical hierarchy. The permanent
placement decision remains open. This bridge does not migrate the legacy live
mapper, remove its PML4-slot-zero reservation, or provide global W^X: the
supervisor RW+NX alias can still write executable physical storage.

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

## Current owned-user-execution increment

Proposed [ADR 0044](../adr/0044-prove-owned-low-address-user-execution.md) adds a
pure [entry plan](../../kernel/src/arch/x86_64/user_entry_plan.rs), exact
[user exception predicates](../../kernel/src/arch/x86_64/user_fault_gate.rs),
and a [native proof](../../kernel/src/arch/x86_64/user_mapping_test.rs).
Two real task/circle identities retain separate three-region mixed roots: RX
code at 4 MiB, two private RW+NX data pages, and two guarded RW+NX stack pages.
The complete fixture owns ten data frames, eighteen table frames, and eight
leases. Code admission ends at the declared initialized byte count; it does not
admit the rest of the mapped page. Initial and resumed stack alignment are
checked separately, with noninitial stack pointers admitted for normal calls.

The root sequence is bootstrap → B → A → bootstrap. B's two exact UD2 reports
resume at different noninitial stack pointers, the first inside a nested call;
its later read of supervisor kernel text faults with exact error 5. A then runs
two reports and exits, proving continued peer progress and private-data
separation. The private feature handshake has no syscall-ABI status. The retained
activation session outlives user execution, and bootstrap restoration/root
withdrawal precede owner cleanup, child detachment, and identity destruction.

The shared exception snapshot now reads actual hardware-saved RSP and SS from
the complete 176-byte long-mode frame, including ordinary CPL0 and IST entry.
Feature predicates additionally check frame residency, exact root, selectors,
flags, instruction, saved stack, and the appropriate error/CR2. The privilege
stack is wiped after each terminal return, its TSS selection preserved, TS
restored, and saved continuations cleared.

All 24 validation targets passed in 1,346.9 seconds of combined target time,
with 240 frozen source/configuration files unchanged. TCG and KVM memory proofs
at 96 MiB and 320 MiB each produced 23 structured records, 20 selected lifecycle
records, and exact restoration of 24,150/81,494 free frames. Focused checks passed
107 x86 tests, eight memory-transcript tests, and freestanding Clippy; full suites
passed 398 default kernel, 441 all-feature kernel, and 92 xtask tests. The
[Owned User Execution Log](../../notebook/Development/2026-09-27%20Owned%20User%20Execution%20Log.md)
records matching initial/TCG/KVM memory images. Normal, dispatcher, and workspace
image hashes changed with the shared diagnostic correction; direct feature
exclusion and all runtime regressions passed.

The next bounded slice is a retained prepared-launch owner for this same
three-region GPR-only profile. It should retain mapping build/population and
real task/circle attachment, distinguish preparation from an explicit commit,
and support retryable cancellation, including an unstarted ready task. Inject
each preparation failure, verify no runnable task escapes and all resources
are restored, then run the same successful ring-3 exit fixture. Its input stays
inert and format-neutral; authority is supplied separately. This precedes a
serialized native ABI or ELF parser. General user-copy/fault policy, scheduler
integration, TLS/FPU ownership, permanent layout, and global W^X remain further
gates.

## Previous resident-activation increment

Proposed [ADR 0043](../adr/0043-prove-resident-mapping-activation.md) adds
[checked resident geometry](../../kernel/src/arch/x86_64/resident_plan.rs),
[exact fault probes](../../kernel/src/arch/x86_64/resident_probe.rs), and a
[separate activation session/native proof](../../kernel/src/arch/x86_64/active_mapping_test.rs).
Each root owns ten table frames and seven data frames. Explicit supervisor
4 KiB leaves map kernel text RX, constants R+NX, and data/BSS plus the complete
Threshold stack RW+NX. All other pages in the reserved low island are absent.
Admission checks actual GDTR, IDTR, TR, TSS/IST state and resident stack bounds.

A retained session borrows both stages and the shared physical-access owner
through A → B → A → bootstrap. The low user code address and a separate physical
probe both equal 4 MiB; reading the physical marker through the high alias
proves it is independent of the active low virtual mapping. Six exact CPL0
faults test read-only stores, guard reads, and NX fetches. Their single-use
predicates check root, RIP, CR2, error, selectors, flags and the complete saved
stack frame before changing only the fixed continuation RIP. SMAP, SMEP and
other unsupported CPU controls are excluded. Post-hardware validation permits
only A and, on writable 4 KiB leaves, D. Bootstrap restoration and borrower
withdrawal precede clearing and releasing every owned frame.

See the [Resident Mapping Activation Log](../../notebook/Development/2026-09-26%20Resident%20Mapping%20Activation%20Log.md)
for validation evidence: 94 focused x86 tests, eight strict memory-transcript
tests, freestanding Clippy, and all 24 regression targets passed. Native memory
proofs at 96 MiB and 320 MiB under TCG and KVM each verified twenty exact records
and restored all resources. All 236 frozen source files remained unchanged;
normal, dispatcher, and workspace images match the preceding checkpoint.

The separate owned-user increment above now exercises bounded ring-3 entry,
resumed stacks, and terminal task ownership using this residency. The CPL0
probes remain distinct evidence and establish neither general fault recovery
nor production user-copy. At the resident checkpoint they read hardware SS:RSP
independently; ADR 0044 now corrects the shared snapshot contract as well.
Native launch and compatibility adapters remain later steps.

## Previous owned-construction increment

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

This closes a bounded inactive construction/cleanup proof. The resident increment
above adds a separate admission and activation boundary. Original user-only roots
remain ineligible for selection; their readiness flag confers no activation
authority. The retained physical alias still prevents a global W^X claim.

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
