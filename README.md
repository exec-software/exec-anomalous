# Anomalous

**A general-computing operating system for people and machines.**

Anomalous is an experimental operating system built from first principles in
Rust and narrowly scoped assembly. It aims to give human interfaces and AI
systems one coherent, inspectable, permissioned control plane: beautiful to use,
legible to automate, and possible to debug from the first instruction.

Anomalous is not a Linux distribution. It learns from decades of operating
system engineering while exploring a different substrate for execution,
context, observability, package management, and interaction. The north star is
deliberately ambitious: a seamless “last operating system” for a world in which
AI is a normal participant in computing.

> **Project status: post-milestone-0 bring-up, pre-alpha research.** The
> repository boots its own x86-64 loader and Rust kernel into a bounded
> bootstrap command environment. It now has bounded proofs for memory,
> interrupts, scheduling, supervision, a first native rite gate, one fixed
> composed shell-vessel lifecycle, and a host-only private session-ingress and
> waiting contract. A removable supervised ring-3 renderer now consumes a
> host-derived semantic-scene capsule, discards one faulted half-frame, and
> publishes an exactly verified replacement frame without mapping the
> framebuffer. A separate host-only desktop service now proves strict
> one-successor backpressure, one renderer replacement, and atomic semantic
> publication after a trusted presentation receipt. It still has no native
> scene transport, compositor, general process runtime, production scheduler,
> filesystem, package manager, compatibility layer, or production security. Do
> not use it for production or sensitive workloads.

## What boots today

The repository produces a bootable 16 MiB disk image:

- **Threshold**, the Anomalous boot loader, owns the path from a 512-byte BIOS
  stage through its versioned disk manifest, independently loaded second stage,
  VBE and E820 discovery, verified A20, protected mode, page tables, and x86-64
  long mode. It does not use GRUB.
- The Rust kernel is a separate, hashed image loaded in bounded BIOS chunks,
  staged below conventional-memory limits, and copied to its linked 1 MiB
  address before long-mode entry.
- A version-2 **boot_omen** record forms the contract between Threshold and the
  Rust kernel. Threshold publishes its bounded E820 table only after complete
  enumeration; the kernel copies and independently validates every descriptor.
- The kernel replaces the loader's descriptor state with a kernel-owned GDT and
  TSS, installs all 32 x86-64 CPU exception gates, and reports fatal faults with
  attributable machine state. Double fault and NMI have dedicated stacks; NMI
  remains masked pending a separate injection test.
- The heap-free Rust kernel normalizes whole frames below four GiB into a fixed
  two-bit ledger, reserves low memory, the linked kernel, and the framebuffer,
  and grants only opaque, generation-checked leases. It emits bounded memory
  state over COM1 and renders the matching memory-ready state for people.
- QEMU provides deterministic, 15-second-bounded smoke tests. Normal images
  contain no test-only exit request, and VirtualBox is the primary interactive
  bring-up environment.
- A separate `circle_test` image proves one fixed ring-3 boundary under QEMU
  and VirtualBox: exact supervisor-read and NX-stack denials, destructive
  teardown, and a clean third generation. The gate, payload, and recovery path
  are absent from normal images and are not a general process model.
- A separate `memory_test` image creates two allocator-backed roots that map one
  virtual address to distinct RW+NX frames, switches A-to-B-to-A, restores the
  kernel root, withdraws both mappings, and proves zeroed deterministic reuse.
  The strict QEMU proof runs at 96 MiB and 320 MiB, explicitly rejects virtual
  overlap, duplicate binding, and active-root destruction, and has been
  reproduced by the dedicated 512 MiB VirtualBox VM. ADR 0012 records the
  accepted evidence and bootstrap-only limitations.
- The BSP-only `legacy_pc` backend owns returning IRQ vectors, dual 8259 PICs,
  PIT channel 0, and the 8042 keyboard path. It exposes same-timebase monotonic
  ticks and fixed typed physical-input delivery with exact loss, bounded device
  reinitialization, and generational rearm. Fresh QEMU and VirtualBox proofs
  each observed initial masks 255/255, active masks 252/255, eight timer IRQs,
  generation-1 input sequences 0 through 23, exact loss at sequence 88,
  containment at master mask 254, generation-2 rearm and sequences 0 through 1,
  and final masks 255/255. NMI, APIC routing, scheduling, and general timers
  remain outside this slice.
- The experimental **invocation** header begins the typed control-plane ABI.
- Allocation-free `rite_call` and `rite_reply` prefixes, a task-bound
  architecture-neutral admission core, and one fixed feature-only x86-64 gate
  now prove a narrower kernel/user operation boundary. The gate remains absent
  from normal images and is not a stable syscall surface or production ABI.
- A separate `shell_vessel_test` image composes that rite boundary with real
  PIT scheduling and one-restart supervision. Fixed human-source and
  machine-direct projections commit identical console semantics across
  destructive replacement; terminal exit wakes and selects the supervisor
  without replying or returning to the exited vessel. This is a removable
  mechanism proof, not Canticle or a production shell/runtime.
- A separate `display_vessel_test` image gives one ring-3 task only
  `display_update | task_exit`. The kernel copies exact versioned RGB8 patches
  into private scratch and presents them through its exclusively owned
  framebuffer; ring 3 receives no framebuffer mapping or device geometry. The
  strict QEMU proof preserves the complete aperture across three rejected
  calls, commits 768 rows, tears down the task, and independently matches all
  786,432 captured pixels. This is a removable presentation proof, not a
  compositor, window server, or semantic desktop.
- A separate `supervised_renderer_test` image composes the canonical host-only
  scene with a fixed-address ring-3 renderer and one persistent supervisor.
  Generation 1 survives one real PIT preemption, stages 384 private rows, then
  faults at an exact `#UD`; its whole stage and task state are withdrawn before
  a fresh generation stages all 768 rows and exits terminally. Only that
  complete replacement frame is published. The retained strict-P6 capture
  matches an independent semantic oracle at all 786,432 pixels, while the
  renderer receives neither scene authority nor framebuffer access. This is a
  removable composition proof, not a live scene service, compositor, window
  server, or normal-image desktop.
- The host-only, allocation-free `anomalous-desktop-service` crate keeps one
  complete semantic revision public while at most one successor moves through
  queued, leased, ready, and presented phases. It returns exact
  backpressure ownership, permits one fresh renderer retry over the same
  immutable redacted snapshot, and publishes human, accessibility, and machine
  semantics together only after consuming the presentation receipt. It is not
  linked into the kernel or a renderer image and does not define native
  transport, verified pixels, a window server, or a stable graphics ABI.
- The host-only, allocation-free `anomalous-session` crate proves bounded
  semantic actions, private move-only storage, exact FIFO backpressure,
  generational session replacement, and one lost-wake-safe consumer wait. It is
  not linked into the kernel or native rite transport and does not authenticate
  an origin, securely erase hardware memory, or provide a shell runtime.
- Normal images continue into an allocation-free framebuffer or VGA-text
  bootstrap shell that drains interrupt-fed PS/2 transitions through a separate
  provisional US ASCII adapter. It supports the read-only `help`, `version`,
  `about`, `clear`, and `echo` commands. Its fixed 128-byte editor and parser are
  host-tested. Fresh QEMU and VirtualBox checks corrected `versiom` with
  Backspace plus `n` and dispatched `version`; QEMU also verified privacy-safe
  `echo` and unknown-command paths.
- Bootstrap-shell telemetry records only static command classifications and
  outcomes. It does not copy raw commands or `echo` arguments into the serial
  event stream. Raw scan bytes and physical-key records remain kernel-private;
  COM1 is output-only and is not an AI or human command surface.

## The thesis

Human-friendly and machine-native are not competing modes. They are two
projections of the same typed system model.

Every meaningful system action should become discoverable, permissioned,
previewable, observable, and attributable whether it is initiated through a
graphical surface, a shell, or an AI agent. The planned exec-hag interface sits
above this model as the native AI execution API; it does not bypass kernel
authority or user policy.

The architecture is being shaped around:

- a small capability-oriented kernel and restartable user-space **vessels**;
- explicit **sigils** of authority instead of ambient privilege;
- structured events, trace identity, crash artifacts, and inspectable state;
- the **Covenant** package system with atomic transactions and rollback;
- the metadata-rich **Reliquary** native artifact format;
- accessible neumorphic interfaces backed by a semantic object tree; and
- isolated compatibility **veils** for Linux, Windows, and macOS applications.

These are design goals unless the current-status section says otherwise.

## Build and boot

The supported bring-up host is currently x86-64 Linux. Install:

- rustup;
- GNU Make and Bash;
- GNU binutils (`as`, `ld`, `nm`, `objcopy`, and `addr2line`);
- QEMU for the automated smoke test; and
- VirtualBox 7 for the primary interactive workflow.

The repository pins its nightly Rust snapshot and required components in
[rust-toolchain.toml](rust-toolchain.toml).

~~~sh
make check       # format, unit tests, Clippy, and script syntax
make image       # build build/anomalous.img
make smoke       # boot headlessly and require the boot.ready event
make fault-smoke # trigger and verify an exactly attributed invalid opcode
make circle-smoke # prove the fixed three-generation ring-3 boundary
make control-smoke # prove task-local authority and attributable copied IPC
make rite-smoke # prove the accepted fixed feature-only x86-64 rite gate
make shell-vessel-smoke # compose rites, scheduling, restart, and terminal wake
make display-vessel-smoke # prove bounded ring-3 framebuffer presentation
make display-demo # leave the proved public frame visible in a QEMU window
make supervised-renderer-smoke # prove fault-discard and replacement publication
make supervised-renderer-demo # display the same inspected supervised frame
make scheduler-smoke # prove bounded preemption and contained user failure
make supervision-smoke # prove one bounded supervised-vessel restart
make memory-smoke # prove bounded ownership at two emulated RAM sizes
make interrupt-smoke # prove returning PIT/keyboard IRQs, loss, and privacy
make normal-exclusion # reject enumerated feature-test symbols and payload markers
make shell-smoke # inject keyboard commands and verify command-text redaction
make run         # interactive QEMU boot
make virtualbox  # create/update and launch the development VM
~~~

`make rite-smoke` builds the fixed x86-64 proof accepted by ADR 0019. Its
strict 20-record QEMU transcript covers nine ordered ring-3 calls, six
payload-free rejections, two commits, one empty-input `would_block`, terminal
exit without `iretq`, and exact teardown. The gate, fixture, private marker,
helpers, and event namespace remain absent from the normal image.

`make shell-vessel-smoke` builds the composed proof accepted by ADR 0020.
Its strict 38-record QEMU transcript covers five rites across two destructive
incarnations, one real PIT preemption, one contained `#UD`, fresh channel
sequence after restart, equal fixed human/machine console semantics, terminal
supervisor selection, and exact reclamation. Private source, output, traces, and
markers stay out of serial, and the complete feature stays out of the normal
image.

`make display-vessel-smoke` builds the presentation proof accepted by ADR
0024. Its strict 16-record transcript covers three failure-atomic rejections,
768 full-width RGB8 commits, terminal exit, and exact reclamation. The retained
1024x768 strict-P6 capture must match an independent oracle at every pixel.
`make display-demo` boots the same inspected feature image for end-user visual
review; it does not add desktop semantics or framebuffer authority to ring 3.

`make supervised-renderer-smoke` builds the composition proof accepted by ADR
0026. It compares two protected-source target ELFs byte for byte, inspects a
6,469-byte two-page executable load image, exercises one real preemption and
one exact fault across two renderer incarnations, and requires exact teardown before and
after one full-frame publication. The retained 1024x768 strict-P6 capture must
match the independent canonical-scene oracle at every pixel.
`make supervised-renderer-demo` boots that same inspected payload for visual
review; it does not create a general renderer protocol or grant scene/action
authority to pixels.

ADR 0021 accepts the host-only `anomalous-session` proof at implementation
checkpoint `a2c72b2`. Its 51 unit tests and 56 compile-fail documentation tests
passed with warning-denied Clippy. The complete established host, QEMU, and
normal-image exclusion matrix also remained green. VirtualBox was neither run
nor required because this slice changes no boot or kernel code.

The VirtualBox target creates a dedicated VM named
**Anomalous Dev [Threshold]** by default. Override it with
`ANOMALOUS_VM_NAME` if needed, or set `ANOMALOUS_VM_FRONTEND` to `headless` for
a non-graphical VM process. Serial output is written to
`build/virtualbox.log`. Set `ANOMALOUS_VM_START=0` to refresh the VM and disk
without starting it, which is useful when another hypervisor currently owns
hardware virtualization.

After `make control-smoke` leaves the feature image in `build/`, run
`ANOMALOUS_VM_MODE=control ./scripts/run-virtualbox.sh` for a bounded headless
run whose captured lifecycle is checked by the same strict transcript parser.
Run `make image` afterward to restore the normal interactive disk image.

The image builder is a Rust xtask, so each step is inspectable:

~~~sh
cargo xtask --help
~~~

## Repository map

| Path | Purpose |
| --- | --- |
| [boot/threshold](boot/threshold) | Anomalous-owned BIOS and long-mode bootstrap |
| [kernel](kernel) | Heap-free Rust kernel and bounded bootstrap memory core |
| [docs/architecture/kernel.md](docs/architecture/kernel.md) | Implemented fault, circle, memory, and interrupt/input proofs |
| [crates/anomalous-abi](crates/anomalous-abi) | Experimental control-plane wire layout |
| [crates/anomalous-session](crates/anomalous-session) | Host-only bounded private shell-session ingress and waiting proof |
| [crates/anomalous-desktop-renderer](crates/anomalous-desktop-renderer) | Fixed allocation-free semantic-capsule validator and software rasterizer |
| [vessels/anomalous-supervised-renderer](vessels/anomalous-supervised-renderer) | Separately linked fixed-address renderer proof image |
| [tools/xtask](tools/xtask) | Reproducible image and VM-test orchestration |
| [eidolon](eidolon) | Experimental lossless framebuffer-trace codec and Ny proving project |
| [docs/architecture](docs/architecture) | System, boot, and package architecture |
| [docs/adr](docs/adr) | Architectural decision records |
| [docs/nomenclature.md](docs/nomenclature.md) | Precise occult engineering vocabulary |
| [docs/roadmap.md](docs/roadmap.md) | Capability-gated research roadmap |
| [docs/threat-model.md](docs/threat-model.md) | Initial security boundaries and risks |
| [notebook](notebook) | Working state, evidence, experiments, and research notes |

## Bootstrap shell and Canticle

The current ring-0 command loop is intentionally a bring-up instrument, not a
secure shell or stable language implementation. ADR 0020 now proves a fixed
ring-3 shell-vessel-shaped lifecycle, but that fixture has no parser, session,
machine encoding, authenticated semantic path, or physical input. The ring-0
interpreter has no files, network, scripts, variables, dynamic evaluation, or
privileged commands and will move out of the normal kernel path once Anomalous
can launch isolated vessels.

ADR 0021 separately accepts a bounded host model for private semantic input,
FIFO publication, checked session replacement, and lost-wake-safe waiting. That
model is not yet a real shell runtime. ADR 0022 accepts a removable x86-64
feature proof for one versioned nonempty reply and exact blocked-consumer wake,
but no production session transport or deployed router uses it. ADR 0023 accepts
a separate host-only router proof that consumes an external authentication
assertion; credential authentication, focus policy, physical-input routing,
production deployment, and normal-image integration remain open.

**Canticle** is the proposed native command language for the eventual
unprivileged shell vessel. Its human source and deterministic machine AST map
to the same typed program, with structured pipelines, explicit sigils,
preview-bound commits, typed errors, bounded evaluation, and governed secrets.
The current proposal deliberately excludes implicit interpolation, word
splitting, globbing, executable search, and general `eval`. See the
[Canticle architecture](docs/architecture/canticle.md) and
[ADR 0010](docs/adr/0010-canticle-secure-semantic-command-language.md).

## Compatibility objective

Running Linux, Windows, and macOS applications is a long-term research
objective, not a current capability or unconditional promise. The native kernel
and rite transport target is x86-64. The work will be tiered across source
portability, ABI or API personalities, translation, and deeply integrated
virtualization. Compatibility logic belongs in isolated user-space veils rather
than the kernel.

Linux is the most practical first personality. Required IA-32 machine-code
execution, including applications using the 32-bit Win32 ABI, will terminate in
a compatibility veil that translates foreign pointer widths, handles, PE/NT
object conventions, and calling conventions into the same fixed-width native
rites; it does not imply an IA-32 kernel. Windows will likely combine
user-space API translation with virtualization. macOS is
the hardest target technically and legally; any work must respect Apple
licensing, signing, and intellectual-property constraints.

## Native artifacts and packages

Anomalous will define its own artifact format for code plus governed context and
metadata. The first design step is the **Reliquary**: a versioned, signed native
executable and package format capable of carrying execution entry records, code,
semantic schemas, governed context, requested sigils, provenance, SBOM data,
resource intent, and debug maps. Its first revision may embed conventional
machine code, but the framing and execution contract are Anomalous-native and
evolvable. Rich format parsing remains outside the kernel.

**Covenant** is the planned package and environment manager. Its contract is
declarative desired state, content-addressed storage, explicit capability
review, atomic activation, and rollback. Human and AI clients will review the
same transaction plan. See
[package-management.md](docs/architecture/package-management.md).

## Eidolon and Ny

**Eidolon** is the proposed lossless framebuffer-trace codec under
[eidolon](eidolon). It begins as host-side tooling for exact QEMU PPM captures,
with a dependency-free Python conformance oracle and a strict hostile-input
test suite. It is not linked into Threshold or the kernel and is not yet a
stable format.

The project is also the first production-shaped workload for the proposed
adoption of Ny as Anomalous's implementation language. The Ny implementation is
deliberately gated on fixed-width bytes, real byte I/O, pointers, structured
errors, interpreted/native agreement, and a complete project-local SDK. See
[ADR 0016](docs/adr/0016-adopt-ny-as-anomalous-implementation-language.md),
[ADR 0017](docs/adr/0017-eidolon-lossless-framebuffer-traces.md), and the
[Ny feature ledger](eidolon/docs/ny-feature-ledger.md). Existing verified Rust
boot and kernel code remains authoritative while those proposals and migration
gates are open.

## Design and code style

The project uses an occult naming scheme with formal, searchable definitions.
For example, a daemon or long-running service is a **vessel**. Names must clarify
architecture, not obscure it; first use in documentation includes the familiar
technical term.

Project-defined identifiers use snake_case, including Rust types and constants.
Rust and C-family code use K&R brace placement with four-space indentation.
External API identifiers retain their upstream spelling. Formatting is enforced
by rustfmt.

Neumorphism is a visual language, not an excuse to hide state. Depth and
material cues must be paired with contrast, focus outlines, text or icon state,
keyboard navigation, semantic accessibility, and reduced-motion behavior.

## Contributing and security

Read [CONTRIBUTING.md](CONTRIBUTING.md) before proposing architectural changes.
Anomalous is pre-alpha; report security issues through the private process in
[SECURITY.md](SECURITY.md).

Created by **Nathan Young** and developed with contributors.

## License

The open-source core is available under the [MIT License](LICENSE), Copyright
(c) 2026 Nathan Young. Separate enterprise agreements may provide support,
certification, warranties, indemnity, managed distribution, and lifecycle
commitments without reducing the rights granted by the MIT license.
