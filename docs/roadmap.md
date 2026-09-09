# Capability roadmap

Anomalous advances when a capability has evidence, not when a date arrives.
Each milestone must preserve boot diagnostics, document its invariants and
failure modes, and expose equivalent truth to human and machine clients.

## Milestone 0 — Threshold

**Status: implemented seed**

- Pin a reproducible Rust toolchain.
- Build an Anomalous-owned BIOS boot path without GRUB.
- Enter a `no_std` Rust kernel in x86-64 long mode.
- Hand off a versioned memory map and framebuffer description.
- Emit structured COM1 boot events and render an accessible neumorphic surface.
- Prove the path with an automated QEMU smoke test and a VirtualBox workflow.

Gate: a clean checkout can build a 16 MiB disk and report `boot.ready`.

## Milestone 1 — Kernel foundations

**Bring-up instrument implemented:** normal images now enter a bounded,
allocation-free bootstrap shell after `boot.ready`. It consumes interrupt-fed
physical PS/2 transitions through a separate provisional US ASCII adapter,
provides framebuffer and VGA-text consoles, five read-only local commands, safe
command-class telemetry, host parser/editor tests, and injected-keyboard QEMU
and VirtualBox evidence. This ring-0 loop is neither Canticle nor a security
boundary; it exists to shorten development feedback until an unprivileged shell
vessel is possible.

**Diagnostic slice implemented:** the x86-64 kernel now owns its GDT and TSS,
provides dedicated double-fault and NMI stacks, installs gates for all CPU
exception vectors, and emits structured fatal attribution. A test-only image
proves exact invalid-opcode delivery through this path. NMI and maskable
interrupts initially remain disabled until their independently tested paths are
ready.

**Fixed isolation experiment implemented:** ADR 0011 accepts a feature-only,
three-generation x86-64 proof using a private CR3. QEMU and VirtualBox enter
ring 3, produce exact faults for a present supervisor-only read and a present
NX stack fetch, clear private state with verified volatile teardown, and launch
a final clean generation. The strict `circle-smoke` trace, normal-image
exclusion, and existing regressions pass. This does not satisfy the milestone-2
requirements for general circles, vessels, tasks, scheduling, syscalls, IPC,
allocation, or supervision.

**Bounded memory ownership slice implemented and accepted:** ADR 0012 requires
a complete version-2 firmware map, copies and conservatively normalizes it into
a fixed frame ledger, reserves bootstrap, kernel, and display memory, and
grants allocator- and generation-bound data or page-table leases with verified
clearing. Feature-only QEMU proofs at 96 MiB and 320 MiB and a dedicated
512 MiB VirtualBox run map distinct RW+NX frames at one virtual address across
an A-to-B-to-A switch, reject overlap, duplicate binding, and active-root
destruction, restore CR3, withdraw both mappings, and prove zeroed same-frame
reuse with exact free-count restoration. At that checkpoint, the normal
VirtualBox image was restored and observed running at the bootstrap shell. This
is still a BSP-only, fixed-capacity ownership proof below four GiB, not a heap or
general process isolation.

**Bounded interrupt, time, and input slice implemented and accepted:** ADR 0013
adds BSP-only returning IRQ entry, a replaceable legacy PC PIC/PIT/8042 backend,
an immutable boot-time generation with same-timebase monotonic ticks, fixed
typed records with exact loss, and physical key transitions separate from
layout. Loss contains IRQ1 until bounded 8042/device reinitialization advances
the source generation and restarts its sequence. QEMU and VirtualBox both prove
real timer and keyboard return, 24 ordered private transitions, deterministic
loss and resynchronization, final masking, and privacy-safe diagnostics. The
normal shell now idles with `hlt` and drains the interrupt-fed input channel.
COM1 remains output-only, while AI control remains reserved for future
authenticated IPC and versioned invocations rather than synthetic input.

- Validate CPU features and firmware input before use.
- Establish physical and virtual memory management, a diagnostic exception path,
  IDT, APIC timer, symbolized panic records, and deterministic test entry points;
  then safely unmask NMI.
- Split Threshold into testable storage, platform, display, verification, and
  architecture modules; add a UEFI frontend that produces the same `boot_omen`.
- Define boot recovery and a measured/verified artifact path.

Gate: malformed boot input fails safely, exceptions are attributable, and both
BIOS and UEFI frontends pass the same handoff conformance suite.

## Milestone 2 — Circles, sigils, and vessels

**Next bounded slice proposed:** ADR 0014 specifies a feature-only,
nonpreemptive proof that allocator-backed one-task circles can use task-local
sigil bindings and a copied two-slot endpoint with kernel-authored provenance.
Its synthetic human and machine fixtures exercise the same mechanism but are not
authenticated principals. The proposal deliberately does not claim a scheduler,
general process or vessel, stable syscall/IPC ABI, or semantic control plane.

- Create user address spaces, threads, preemption, and bounded IPC.
- Define unforgeable sigil creation, transfer, attenuation, and revocation.
- Launch, supervise, crash, and restart an unprivileged vessel.
- Move the first device familiar out of ring 0.
- Make service and authority graphs inspectable.

Gate: a hostile vessel cannot read kernel or peer memory, and its failure does
not prevent supervised recovery.

## Milestone 3 — Shared semantic control plane

- Stabilize a canonical encoding and version negotiation for objects, rites,
  invocations, plans, progress, results, and audit events.
- Implement discovery, preview, authorization, cancellation, idempotency, and
  compensation semantics.
- Deliver a command client, an accessible shell projection, and an exec-hag
  prototype over the same API and policy path.
- Establish the oracle trace and crash-artifact pipeline.

Gate: the same state-changing rite yields the same plan digest, sigil decision,
trace, and result regardless of which client initiates it.

## Milestone 4 — Reliquary and Covenant

- Specify and test the native Reliquary executable/package format.
- Build a constrained parser and loader vessel with fuzzed boundaries.
- Add signatures, provenance, SBOMs, governed context, and resource intent.
- Build the content-addressed store, `covenant_manifest` resolver, atomic
  generation activation, garbage collection, and rollback.
- Import one foreign package ecosystem through an isolated adapter.

Gate: power loss or validation failure cannot expose a partial generation, and
the exact plan approved by a person or agent is the one activated.

## Milestone 5 — Human system surface

- Add input, display familiars, a compositor, semantic object tree, and shell.
- Establish neumorphic tokens and components with contrast, focus, keyboard,
  assistive-technology, reduced-motion, and nonvisual-state conformance tests.
- Render Covenant, oracle, device, recovery, and permission experiences from
  the same schemas used by machine clients.

Gate: core workflows are operable with keyboard and screen reader, and no
important state depends only on color, depth, animation, or pixels.

## Milestone 6 — Compatibility veils

- Prove a Linux application tier first and publish its syscall/API coverage.
- Explore Windows API translation and isolated virtualization independently.
- Complete technical and licensing feasibility work before selecting a macOS
  execution tier.
- Integrate foreign windows, files, notifications, and lifecycle controls via
  semantic bridges without granting ambient host authority.

Gate: every demonstrated application publishes its compatibility and isolation
tier, known deviations, provenance, and recovery behavior.

## Milestone 7 — AI and accelerator substrate

- Add IOMMU-confined accelerator familiars, memory placement, bounded zero-copy
  buffers, asynchronous queues, scheduling, accounting, and cancellation.
- Treat models, kernels, context, and provenance as governed artifacts.
- Measure exec-hag paths against direct workloads and remove avoidable overhead.

Gate: representative AI workloads reach measured hardware-efficiency targets
without bypassing sigils, isolation, attribution, or operator controls.

## Milestone 8 — Breadth and stewardship

- Expand architectures, hardware, filesystems, networking, SDKs, and recovery.
- Harden the boot and update chain, isolation model, parsers, and supply chain.
- Publish compatibility matrices, performance baselines, support lifecycles,
  and stable interface commitments.
- Offer enterprise policy, certification, fleet, and support services atop the
  open protocols and MIT-licensed core.

Gate: release claims are backed by repeatable tests, threat-model coverage, and
clearly scoped maintenance commitments.
