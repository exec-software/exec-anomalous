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

**Bounded attributable control slice implemented and accepted:** ADR 0014 adds
architecture-neutral fixed tables for 16 circles, 16 tasks, four endpoints,
16 sigil records, four task-local bindings per task, and four revocation
lineages. Every live identity is generational and nonwrapping. The serialized
BSP proof permits only one running task and gives each circle one
allocator-backed root with exactly three user mappings: RX code, an RW+NX fixed
mailbox, and an RW+NX stack, with adjacent guards verified absent.

A feature-only DPL-3 gate binds exact ring-3 state to the kernel-selected task.
Task-local `SIG1` references resolve through fresh task, holder, circle,
endpoint, right, and lineage checks before composite authorized IPC can run.
The two-slot kernel FIFO applies explicit backpressure, copies and stamps
nonwrapping sequences plus kernel task/circle/principal/origin provenance, and
commits receiver mailbox copy-out before consuming a message. Teardown restores
the kernel CR3 and pre-entry `CR0.TS` state, clears saved transition context,
withdraws mappings and frames in dependency order, and verifies user, queue,
table, and privilege-stack storage clear before reuse.

Byte-identical human and machine producer fixtures pass through the same gate,
authorization, FIFO, return, and teardown path while retaining distinct
kernel-selected synthetic provenance. They are not authenticated principals.
Acceptance included `make check` with 193 kernel tests and every QEMU
regression. The QEMU control proof accepted exactly 28 records and restored
65,114 free frames; the exact VirtualBox VM `Anomalous Dev [Threshold]`
accepted the same 28 records and restored 130,667. Strict normal-image exclusion
passed before the ordinary image was restored, observed running, and reported
130,683 free frames.

**Bounded scheduling and fault-containment slice implemented and accepted:**
ADR 0015 adds a fixed round-robin scheduler table and binds exactly two
allocator-backed task contexts to distinct private roots and 16 KiB privilege
stacks. Two real PIT IRQ0 deliveries preempt each task once. The faulting task
then resumes and executes one exact `ud2`; only the complete expected fault
predicate terminates that task, after which the peer resumes and completes.
QEMU and the exact VirtualBox VM each passed the strict 25-record lifecycle,
restoring 65,112 and 130,665 initial free frames respectively. Every established
QEMU regression and normal-image exclusion passed before the ordinary
VirtualBox image was restored and left running at `bootstrap_shell.ready` with
130,683 free frames.

**Bounded vessel supervision and restart implemented and accepted:** ADR 0018
adds a fixed-capacity supervision relationship, one persistent supervisor task,
and one restartable vessel generation at a time. The feature-only x86-64 proof
blocks and resumes the supervisor around exact kernel-owned observations,
withdraws a faulted first generation at a safe kernel-stack checkpoint, creates
a cleared second generation, consumes its successful-exit observation, and
restores all scheduler, supervision, task, circle, mapping, and allocator
accounting. It is not a service loader, package lifecycle, general vessel
manager, or production restart policy.

**Bounded native rite boundary implemented and accepted:** ADR 0019 defines
client-neutral, fixed-width call/reply prefixes and a task-bound admission core,
then proves them through a removable x86-64 `rite_test` image. One fixed mailbox
carries nine ordered ring-3 calls: six payload-free rejection paths, a 16-byte
`console_write` commit, empty `input_read` as `would_block`, and terminal
`task_exit` without reply copy or `iretq`. The one-page transport caps the body
at 4,056 bytes beneath the independent 4 KiB kernel policy.

The strict QEMU verifier accepted exactly 20 records, restored all 65,116 initial
free frames and zero active/data/table accounting, and excluded the private
payload from serial. `make check`, every established QEMU regression,
`make rite-smoke`, and normal-image exclusion passed. Standing alone, the proof
is one BSP-only shell-task fixture modeling a future vessel; it does not move
the production shell out of ring 0 or create a normal-image or stable syscall
ABI.

**Fixed supervised shell-vessel composition implemented and accepted:** ADR
0020 composes the accepted scheduler, one-restart supervision relationship, and
native rite boundary in a separate removable x86-64 image. Generation 1 projects
one exact human source to a private 17-byte console rite, observes empty input,
is preempted by the PIT, and faults at one exact `#UD`. After safe destructive
withdrawal, generation 2 starts a fresh task-bound channel at sequence one,
constructs the same console semantics directly, observes the same empty-input
result, and exits through a terminal rite that selects the awakened supervisor
without copying a reply or returning to the exited vessel.

The strict QEMU verifier accepted debug-exit status 33 and exactly 38
information records, including five rites, PIT tick 11, one restart, two equal
console commits, two observations, and full reclamation of all 65,102 initial
free frames. Privacy/mutation verification, normal-image exclusion, every
established QEMU regression, host tests, and warning-denied x86-64 Clippy
passed. VirtualBox was not run for this acceptance.

This proves only the fixed low-level composition. It does not add Canticle,
nonempty user-space input or blocking, arbitrary vessel launch, a service
manager, authenticated semantic clients, production scheduler/supervision
policy, or a normal-image/stable ABI. The native target remains x86-64; IA-32
machine code and 32-bit Win32 ABI translation remain isolated user-space
compatibility-veil work.

**Bounded private shell-session ingress implemented and accepted:** ADR 0021
adds the host-only, `no_std` `anomalous-session` proof. One fixed session accepts
bounded semantic editing actions into private move-only storage, applies exact
FIFO backpressure, binds one consumer wait to nonwrapping session/consumer/route
freshness, closes without a lost wake, and permits replacement only after
retirement. Origin labels remain attribution rather than authentication, and
logical clearing is not a secure-erasure claim.

At implementation checkpoint `a2c72b2`, 51 unit tests and 56 compile-fail
documentation tests passed. `make check`, warning-denied host and x86-64 Clippy,
every established QEMU smoke target, and normal-image exclusion also passed.
VirtualBox was not run or required because the proof changes no boot or kernel
code. The crate is not linked into the kernel or rite transport and supplies no
Canticle syntax, authenticated router, native reply, general wait/wake
mechanism, or shell runtime by itself.

**Bounded native session input and exact wake implemented and accepted:** ADR
0022 adds one removable x86-64 feature proof for a versioned nonempty semantic
reply, owned pending read, copy-before-consume delivery, exact blocked-consumer
wake, route-close interruption, and teardown. Its publisher is a kernel fixture
rather than an authenticated route, and the accepted mechanism is neither a
normal-image session transport nor a general scheduler facility.

**Bounded user-space display presentation implemented and accepted:** ADR 0024
adds one removable x86-64 display vessel with only `display_update | task_exit`,
three fixed user pages, and no framebuffer mapping. The kernel copies and
validates exact versioned RGB8 patches before its exclusive presenter writes
the aperture. The strict QEMU proof rejects denied, malformed, and
out-of-bounds calls without changing any canary-backed framebuffer byte,
commits 768 full-width rows, exits and tears down, then matches all 786,432
captured pixels against an independent oracle. This is a presentation
mechanism beneath a future semantic desktop, not a compositor or normal-image
graphics runtime.

**Canonical semantic desktop scene accepted:** ADR 0025 accepts a separate
host-only, eight-node scene proof. One atomic revision derives an accessible
semantic render plan and a machine-readable projection together, with exact
action/focus parity and protected-label redaction across the complete 96-state
matrix. The proof passed 18 unit tests, 129 ownership/privacy compile-fail
tests, the complete configured host checks, every established QEMU regression,
and normal-image exclusion. It is not itself a renderer, compositor, window
protocol, input/focus policy, or deployed desktop service.

**Supervised semantic renderer implemented and accepted:** ADR 0026 composes
that accepted scene into native pixels through a bounded redacted capsule and
a separately linked 6,469-byte, two-page executable load image. One persistent
supervisor discards generation 1 after a real PIT preemption, 384 private rows,
and an exact `#UD`; a fresh generation stages 768 rows, exits terminally, and
alone authorizes one full-frame publication. The strict capture matches the
independent oracle at all 786,432 pixels, complete resource accounting is
restored, and ordinary images exclude the feature, glyph fingerprint, and
protected-source sentinels. This remains a fixed proof rather than a live scene
transport, compositor, window protocol, input/action path, or normal-image
desktop runtime.

**Transactional semantic-surface service implemented and accepted:** ADR 0027
adds the host-only, `no_std`, allocation-free, unsafe-free
`anomalous-desktop-service` proof around ADR 0025's fixed 1024x768, eight-node
scene profile. One complete committed revision remains public while at most one
complete successor occupies the service's queued, leased, ready, or presented
phase. Full capacity returns the candidate owner unchanged; renderer readiness
does not publish; and only an exact trusted presentation receipt commits the
new human, accessibility, and machine projections together.

The service gives one immutable redacted snapshot to one exact renderer
endpoint at a time. One controller-authorized replacement preserves that
snapshot under a fresh renderer generation and second delivery attempt while
old endpoints and progression owners remain stale. Its branded action/focus
facade exposes only the committed scene and makes revision-old handles stale at
publication without executing an effect. Host validation covers all 64 valid
initial states, all 32 invalid focus states, all 64-by-64 valid transitions,
strict one-slot backpressure through every occupied phase, directed restart and
retirement paths, equal-public-ID/different-brand denial, protected-value and
length noninterference, static errors, and move-only ownership constraints.

This acceptance changes no kernel, `anomalous-abi`, Rite, renderer image,
ADR 0026 capsule, boot path, or normal-image runtime. The presentation receipt
is deliberately a trusted host assertion rather than pixel or scanout proof,
and the service defines no wire format, native transport, compositor, window
lifecycle, input/focus policy, or stable graphics ABI.

**Bounded native semantic-surface transport implemented and accepted:** ADR
0028 adds the missing removable native wire proof at implementation checkpoint
`228a168`. One fixed ring-3 source with only
`semantic_surface_submit | task_exit` and one fixed ring-3 consumer with only
`semantic_surface_read | task_exit` exchange one versioned 528-byte body through
a kernel-owned one-slot copied endpoint. The kernel performs structural and
trusted-binding validation, while the consumer independently validates the
complete fixed profile. Submit and delivery are transactional and failure-atomic:
the source may retire before delivery because the endpoint owns its exact copied
body, and rejected or fallible paths leave ownership unchanged.

The proof records only redacted, closed-world lifecycle evidence and restores
all feature-owned channel, endpoint, scratch, task, mapping, scheduler, and
allocator state before reuse. It does not render, write a framebuffer, present,
scan out, or publish semantic state.

**Bounded native semantic render-and-present composition implemented and
accepted:** ADR 0029 composes one exact live ordinal-61 ADR 0027 successor
through ADR 0028's copied transport, a separately linked ring-3 renderer, one
576-frame private stage, complete native teardown, one framebuffer commit, an
independent host pixel oracle, and finally the retained host controls'
publication to revision and sequence 2/2. The source is 2,384 bytes/one page;
the renderer is 10,352 bytes/three pages. At implementation checkpoint
`2f453e7`, the successful QEMU run emitted exactly seven feature records,
completed 777 Rite calls, 775 body copies, 2,392,160 copied body bytes, and 768
ordered rows, and restored all 65,095 initial free frames.

The initial framebuffer is only a declared mutation baseline, not proven
revision-1 pixels. The QEMU run covers success; early exit and partial
completion rejection are enforced structurally and covered by component tests,
not a separate negative native run. The proof retains the crash gap between
framebuffer mutation and host publication and adds no native retry, scanout
guarantee, stable ABI, compositor, window service, or normal-image desktop.
The full configured checks and QEMU matrix, dedicated display, supervised
renderer, transport and presentation proofs, and final normal-image exclusion
passed. VirtualBox was not required because Threshold and the ordinary boot
path did not change.

This advances the milestone but does not complete it. The kernel, firmware, and
emulator remain trusted, while the writable and executable supervisor identity
alias remains a ring-0 bypass. NMI is masked and execution is single-task
BSP-only outside the fixed feature proofs. There is still no production
scheduler, general preemption or admission policy, process or vessel runtime,
stable syscall/IPC ABI, authenticated identity, semantic control plane, general
supervision policy, production authenticated session router, production
semantic-input path or general wait/wake transaction, DMA isolation, or IOMMU
policy. ADR 0023 accepts only a host model that consumes an external
authentication assertion; it does not authenticate credentials or deploy that
router as a runtime service. ADRs 0025 through 0029 now provide one fixed host
scene, a removable supervised renderer, a bounded host publication
transaction, one copied native delivery, and one measured end-to-end success
composition. They do not provide a deployed native semantic/window service,
cross-process presentation authority, crash recovery, native retry, a deployed
accessibility service, focus/input policy, window lifecycle, display familiar,
production compositor, or stable graphics ABI.

- Generalize the fixed proofs into arbitrary user address spaces, tasks, and
  bounded IPC with an explicit production scheduling and preemption policy.
- Define production sigil issuance, transfer, attenuation, and revocation beyond
  the fixed fixture tables.
- Generalize the fixed supervision and rite composition into production vessel
  launch, crash, restart, upgrade, terminal-exit, and service-lifecycle policy.
- Generalize ADR 0022's fixed reply, readiness, wake, and route-retirement proof
  and ADR 0023's accepted bounded host router into a production session path
  before moving a real shell session out of ring 0.
- Define and prove the first bounded native desktop/window-service boundary:
  move one semantic surface and its window lifecycle into supervised user
  space, keep client and compositor authority separate, carry presentation
  acknowledgement across processes without treating public bytes as
  authority, and close or explicitly recover the pixel/semantic crash gap.
  Focus, action, input, capture, and privacy policy remain separate decisions.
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
- Explore Windows API translation and isolated virtualization independently;
  terminate IA-32 execution plus 32-bit Win32 ABI pointer widths, handles,
  and calling conventions in a user-space compatibility veil that translates
  into x86-64 native rites.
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
