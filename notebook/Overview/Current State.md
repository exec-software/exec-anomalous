---
title: "Anomalous — Current State"
date: 2026-09-27
tags: [status, milestone, boot, kernel, memory, interrupts, input, shell, session, display, desktop, privacy, waiting, circle, ring3, scheduler, supervision, rites, x86-64]
status: active
domain: foundations
---

# Anomalous — Current State

## Owned user execution — current kernel increment

Proposed [ADR 0044](../../docs/adr/0044-prove-owned-low-address-user-execution.md)
connects the retained low-address mapping owner to two real GPR-only ring-3
tasks and two circle identities. Each root owns RX code at 4 MiB, two RW+NX data
pages, and two guarded RW+NX stack pages. The pure entry plan admits declared
initialized executable bytes and distinguishes initial 16-byte stack alignment
from valid 8-byte-aligned resumed stack pointers.

B executes first, resumes two exact private UD2 reports at different noninitial
stack pointers, and faults on an exact supervisor kernel-text read. A then
resumes its two reports and exits. The proof checks independent private data,
peer progress, preserved TSS.RSP0, restored CR0.TS, wiped privilege stack,
cleared continuations, and retired task/circle generations. Bootstrap restoration
and root withdrawal precede reclamation of all 28 owned frames and eight leases.
The shared exception snapshot reads actual long-mode hardware RSP/SS for CPL0,
CPL3, and IST frames, correcting ordinary diagnostic consumers as well.

All 24 validation targets passed in 1,346.9 seconds of combined target time.
TCG and KVM memory proofs passed at 96 MiB and 320 MiB with 23 structured records
and exact restoration of 24,150/81,494 free frames. All 240 frozen source files
remained unchanged; initial/TCG/KVM memory images match. Focused checks passed
107 x86 tests, eight memory-transcript tests, and freestanding Clippy. Full
suites passed 398 default kernel, 441 all-feature kernel, and 92 xtask tests.
The [Owned User Execution Log](../Development/2026-09-27%20Owned%20User%20Execution%20Log.md)
records final evidence. Normal, dispatcher, and workspace image hashes changed
with the shared snapshot correction; direct feature exclusion and both TCG/KVM
dispatcher/workspace regressions passed. This fixture defines no syscall
ABI, general loader, FPU/TLS ownership, asynchronous dispatch for these roots,
permanent placement, or global W^X. The next slice is a retained prepared-launch
owner for this same profile, with explicit commit, retryable cancellation of
partial preparation or an unstarted ready task, and per-failure restoration
before another successful user exit.

## Resident mapping activation — previous memory increment

Proposed [ADR 0043](../../docs/adr/0043-prove-resident-mapping-activation.md)
adds explicit 4 KiB supervisor mappings for kernel text, constants, data/BSS
and the complete Threshold stack, with absent gaps below 2 MiB. Two owned
roots combine these mappings with the existing four-region user fixture and
the borrowed supervisor RW+NX high alias. The separate activation session
retains both owners through A → B → A → bootstrap; it never grants activation
from a user-only readiness flag.

The native proof checks distinct values at identical low user addresses,
a physical 4 MiB marker through the high alias while virtual 4 MiB maps another
frame, and six exact CPL0 faults: two read-only stores, two guard reads and two
NX instruction fetches. Hardware A/D additions are bounded by entry type.
All 35 temporary frames and 11 leases must be reclaimed after restoration.
The [activation log](../Development/2026-09-26%20Resident%20Mapping%20Activation%20Log.md)
records final evidence. All 24 regression targets passed in 1,111.9 seconds;
94 focused x86 tests, eight memory transcript tests, and freestanding Clippy
passed. Full kernel suites passed 385 default and 428 all-feature tests; xtask
passed 92. TCG and KVM both restored 24,152/81,496 free frames at 96/320 MiB.
All 236 frozen source files were unchanged, initial/TCG/KVM memory images match,
and normal/dispatcher/workspace images match the preceding checkpoint.
Independent reviews found no remaining issue in the new bounded proof.

This is a bounded BSP bridge, with no ring-3 task launch,
permanent high-half kernel layout, global W^X or general fault containment.

## Owned mapping construction — previous memory increment

Proposed [ADR 0042](../../docs/adr/0042-prove-inactive-owned-user-mapping-construction.md)
adds a retained owner for real inactive user page tables. Four native fixture
regions use seven data frames and nine table frames, allocated as five genuine
leases. A temporary high-half supervisor RW+NX alias of Threshold's validated
tables supplies privileged access while the original root remains selected.
The stage retains every lease after construction or cleanup failure; complete
table withdrawal precedes data release and retries restore exact accounting.

The 81-test focused x86 run includes eight new ownership tests and three new
physical-access tests. Eight memory transcript tests include three new strict
rejection groups. Freestanding Clippy passed. The initial native proof passed
at 96 MiB and 320 MiB, including five allocation, one population, and six cleanup
failures. All 24 regression targets passed, including the same memory proof at
both RAM sizes under KVM. All 233 frozen source/configuration files remained
unchanged; initial, TCG, and KVM memory images match. Normal, dispatcher, and
workspace images are byte-identical to the preceding checkpoint.
Independent reviews found no remaining issues.
The [construction log](../Development/2026-09-26%20Owned%20Mapping%20Construction%20Log.md)
records evidence and limits. These user-only roots remain inactive. The resident
increment above supplies a separate bounded activation profile; the retained
physical alias still permits writes to executable physical storage.

## User mapping plans — previous memory increment

Proposed [ADR 0041](../../docs/adr/0041-plan-bounded-user-mappings-and-physical-access.md)
adds kernel-private, allocation-free and unsafe-free memory planning. Up to
eight user regions and eight exclusions are checked for complete range validity,
overlap, supervisor/guard collisions, and W^X. Separate data and table budgets
count one root plus exact unique user-tree branches, bounded to 32 frames.
Executable membership preserves gaps and per-region rights. A separate typed
physical-window descriptor checks bidirectional whole-range offset arithmetic
without constructing a pointer or selecting a permanent kernel layout.

All 19 new tests passed within a 70-test x86 run, and warning-denied freestanding
Clippy passed. Independent review found no further issues. All 23 kernel/desktop
regression targets passed against 230 unchanged frozen source/configuration files;
normal, dispatcher, and workspace images are byte-identical to the preceding
checkpoint. The [mapping log](../Development/2026-09-26%20User%20Mapping%20Plan%20Log.md)
records evidence. The live mapper remains unchanged: no new root is allocated,
no low user mapping is activated, and no allocator rollback claim is made.
Lease-backed construction and a valid privileged physical-access path under
each root remain the next native gates.

## Passwordless identity — proposed direction

The user selected identities/entities for humans and agents without native
username/password authentication, with biometrics as a future way to verify a
human locally. Proposed
[ADR 0040](../../docs/adr/0040-separate-entity-identity-authentication-and-authority.md)
keeps a stable entity, its replaceable authenticators, live execution subjects,
and scoped authority distinct. Biometrics authorize use of a protected key;
they are not the entity identifier, a derived encryption key, or data supplied
to an AI context. Administration remains explicit maintenance and recovery
operations with separately granted capabilities.

The reference project is `exec-ethereal` (the supplied `exec-etherial` path was
a spelling mismatch). Its Wisp and in-memory Ledger provide useful delegation
and mediation ideas; enrollment, durable recovery, and a deployed broker remain
open. This increment documents the direction and source audit; it changes no
kernel code, authenticator, token format, or native ABI. See the
[identity design](../../docs/architecture/identity-and-authority.md) and
[Passwordless Identity Log](../Development/2026-09-26%20Passwordless%20Identity%20Log.md).
The bounded memory and user-entry increments above supply separate execution
evidence. General launch ownership, checked user-copy, and fault policy remain
gates before the native launch contract and Linux ELF work.

## Sustained native dispatch — validated kernel increment

The user selected kernel foundations before a modular native execution boundary,
Linux ELF first, and macOS afterward. Proposed
[ADR 0039](../../docs/adr/0039-prove-bounded-sustained-native-dispatch.md) adds a
separate removable sustained-dispatch proof: two private GPR-only tasks, 64 real
PIT switches, one exact known fault, and 16 further timer ticks with measurable
survivor progress. The sole-runnable path must not manufacture new dispatch
sequence values. Final TCG and KVM runs both passed the exact 14-record
transcript, 80 total PIT ticks, 66 dispatches, and restoration of 65,112 free
frames. All 23 validation targets passed in 1,071.6 seconds, with 228 frozen
source/configuration files unchanged. Both workspace runs retained 21 keyboard,
410 pointer/Appearance, and 23 graphics frame comparisons; the workspace image
matches the prior graphics checkpoint exactly. A separate isolated VirtualBox
attempt was blocked by KVM ownership of AMD-V and cleaned up without changing
existing VMs or host settings. ADR 0039 remains Proposed.

Source audit corrects the native-format assumption: experimental native rite
prefixes exist, but the canonical semantic invocation encoding, general
versioned launch contract, and Reliquary artifact format are not finished.
No runtime Linux ELF loader or foreign syscall personality exists. The
[execution-readiness audit](../../docs/architecture/execution-readiness.md)
records the implemented boundaries and remaining address-space, mapping,
CPU-state, user-copy, fault, and launch prerequisites. The ordered follow-up is
native launch contract, Reliquary execution framing, Linux ELF admission and
execution personality, then an independent Mach-O/Darwin veil. The
[Sustained Native Dispatch Log](../Development/2026-09-26%20Sustained%20Native%20Dispatch%20Log.md)
records the proof and regression outcomes. This slice does not mark all
kernel foundations complete or freeze a stable ABI.

## Native window content surfaces — validated

The current request adds graphics and rendering inside native windows, preparing
for Linux-first TRI-ABI work. Proposed
[ADR 0038](../../docs/adr/0038-add-native-window-content-surfaces.md) introduces
portable validated immutable RGB8 surfaces, caller-owned raster drawing, exact
per-window content metadata, and a distinct granted presentation owner. The
compositor validates all retained bindings before presentation and clips scaled
content to the shared client viewport. Graphics Lab uses **F2** to open/restore
and **F3**, while focused, to switch between two scenes drawn once at startup
within the existing trusted workspace vessel.

This is a native graphics contract and fixed demo. Independent application
processes, shared-memory transport, foreign executable/syscall/runtime support,
Wayland/X11, private-content policy, and a general accessible content tree remain
open. Linux is the first intended compatibility target; macOS uses Darwin/XNU
with Mach/BSD components and remains an independent veil under ADR 0008.
Component suites and `make check` passed. A maximized-chart run acknowledged
200 moves at 100 Hz, published 165 frames, and matched the final 786,432-pixel
capture exactly. Isolated KVM input-to-frame medians range from 8.77 ms on the
default desktop to 10.27 ms with the chart maximized. A separate **Anomalous
Workspace - Graphics Lab** session was verified with KVM active and later
exited; its helper cleaned up the private disk. `make workspace-run` starts a
fresh session from the reusable development image.
All 20 validation targets and an additional complete KVM workspace smoke
passed on unchanged final source. Each workspace run verified 23 graphics,
21 keyboard, and 410 pointer/Appearance frames, all five containment paths,
complete resource restoration, and working shell fallback. The
[Window Content Surfaces Log](../Development/2026-09-26%20Window%20Content%20Surfaces%20Log.md)
records this increment separately from prior validation. Filesystem and file-app
work remain later user-directed slices.

## Mouse responsiveness follow-up — validated

The preceding request fixed slow mouse interaction before choosing the next
foundation or application slice. On the final image, 24-sample native probes
measure median command-to-complete-frame times of 8.9 ms for the default
desktop and 11.2 ms with Appearance under KVM; TCG measures 51.1/68.8 ms.
The original image measured 163.5/245.1 ms under TCG and 19.5/29.4 ms under
KVM. These are host monitor-input-to-serial-frame measurements, not physical
pointer-to-screen latency.

Five sustained runs inject 200 moves at 100 Hz. Final KVM positive/sweep runs
finish within 0.0/2.8 ms after the full two-second interval; the last command
precedes that endpoint by about 10 ms. Final TCG tails are 98.3/123.9 ms,
compared with 3434.4/3353.0 ms before batching. All five complete native captures
match expected pixels, revision, and cursor. An unclamped 200 one-pixel TCG
run ends exactly at (712, 384) from (512, 384), preserving cumulative motion.
Host load remains uncontrolled and affects these observations.

The compositor now skips redundant opaque/interior and off-row work. Exact
mailbox copies, framebuffer writes/readback, and stage clearing use aligned
word paths with bounded byte fallbacks. Graphical Linux QEMU defaults to KVM
with TCG fallback; `ANOMALOUS_QEMU_ACCEL=auto|kvm|tcg` selects the launch policy.
Proof runners keep their existing backend. Proposed
[ADR 0037](../../docs/adr/0037-batch-ready-desktop-pointer-motion.md) adds at most
16 already-ready continuous same-button packets per update, validating each
raw sequence and applying each viewport clamp in order. Press/release/chord
changes, loss, keys, and source changes stay separate, with at most one
untouched lookahead record. Capture retains its original anchor, and no delay
collects input. One canonical transaction still needs a complete 768-row
acknowledgement; full verified clearing remains in force. The initial matrix
was stopped when batching changed the code; the fresh complete 20-target pass
and additional KVM workspace smoke both passed. Each native smoke verified
21 keyboard and 410 pointer/Appearance frames, both sessions, all five
containment paths, full resource restoration, and working shell fallback.
The final image is running as **Anomalous Workspace - Mouse Integration**, with native readiness, a
complete first frame, and active KVM verified. Existing sessions remain intact.
See the [Mouse Responsiveness Log](../Development/2026-09-26%20Mouse%20Responsiveness%20Log.md).

The user has now selected native window content as the next slice above.
The completed validation statements below describe earlier increments.

## Desktop click lifecycle checkpoint

Proposed [ADR 0036](../../docs/adr/0036-activate-desktop-controls-on-pointer-release.md)
adds release-to-activate buttons, cancel-by-moving-away, and an explicit public
armed target. Feedback cannot follow a held button into an unrelated control.
Keyboard input, chords, source loss, and scene revisions cancel the gesture;
new sources wait for an all-buttons-up observation. All 20 validation targets
passed. Final suites verified 37 model tests plus 8 compile-fail docs,
38 compositor tests, and 34 input adapter tests. Native smoke verified 21
keyboard frames and 410 pointer/Appearance frames, including 73 new
release-gesture frames, with complete resource restoration and shell fallback.
A fresh **Anomalous Workspace - Interaction Checkpoint** session uses the final
inspected image. This increment changes no kernel source or native input ABI.
See the [Desktop Click Lifecycle Log](../Development/2026-09-26%20Desktop%20Click%20Lifecycle%20Log.md).

At that checkpoint, a future foundation candidate was a separate bounded
two-task dispatcher proof with sustained timer preemption, continued peer
progress after an exact task-local fault, and complete reclamation. It was
unimplemented then; proposed
[ADR 0039](../../docs/adr/0039-prove-bounded-sustained-native-dispatch.md) now
implements the bounded experiment, with current validation recorded at the top
of this note. The workspace still starts an unscheduled task, and neither the
accepted scheduler proof nor the new experiment is a persistent multi-vessel
runtime. General admission, wait/wake, service loading, and restart policy
remain broader work. Desktop app processes, private text, persistent settings,
and external-agent IPC remain separate later boundaries.
All completed passes below describe earlier work.

## Built-in Appearance app increment

Proposed [ADR 0035](../../docs/adr/0035-add-a-built-in-appearance-app-with-shared-choice-state.md)
adds a singleton Appearance app inside the existing native workspace owner.
The header button or **P** opens it; explicit mouse choices and
**F6**/**Shift+F6**, **Enter**/**Space** use canonical selection and preferences.
**Tab** still traverses windows. Sixteen options cover themes, density, text
size, cursor shape, frame corners, depth, reduced motion, and reset. Small
windows expose a maximize prompt instead of hidden controls, and incompatible
retained overrides disable their theme choices. Settings remain session-local;
there is no new application process, private text, or external agent IPC.

Bounded geometry, capacity, theme, and layout rejections now preserve the
native owner; unexpected source, authority, transaction, and presentation
failures still withdraw it. Final suites passed 31 model tests plus 8
compile-fail documentation tests, 18 theme tests, 23 adapter tests, and 37
compositor tests. All 20 validation targets passed, including 21 exact native
keyboard frames and 337 pointer/Appearance frames across two sessions with
capacity rejection, complete resource restoration, and working shell fallback.
The final `make check` was repeated after the corner-override review fix.
A fresh **Anomalous Workspace - Appearance (Final)** graphical session uses
the inspected final image. See the
[Appearance App Log](../Development/2026-09-26%20Appearance%20App%20Log.md).
The completed full passes below describe earlier increments. A future native
console needs move-only private text owners and disclosure-aware views before
admitting sensitive input; it must not place private text in the public `Copy`
workspace snapshot.

## Clay-inspired frame asset increment

Proposed [ADR 0034](../../docs/adr/0034-build-shared-native-frame-assets-and-canonical-control-states.md)
adds original compiled vector window controls, Clay-inspired Dark and interpreted
Light presets, validated decoration/frame components, rounded native frames,
blended shadows, and canonical pointer-button state. The generated SVG sheets
are reviewable design references; the native compositor still owns bitmap text
and exact pixels. No external asset loader, new font backend, or application
runtime is introduced.

Focused native smoke passed 21 complete keyboard frames and 124 pointer frames,
two fresh desktop sessions, and all five contained termination paths with full
resource restoration and working shell fallback. Component tests and exporter
checks passed. All 20 validation targets passed in 867.0 seconds; the final host
compositor suite passed 31 tests after the last two review fixes. A fresh
**Anomalous Workspace - Clay Frames (Validated)** QEMU session reached native
service readiness and its complete 768-row first frame with an empty stderr
log. The [Clay Frame Assets Log](../Development/2026-09-26%20Clay%20Frame%20Assets%20Log.md)
records its evidence; the full passes below belong to the earlier increments.
VirtualBox was not rerun for these frame changes; the earlier host KVM conflict
remains historical evidence rather than a new runtime result.

## Native themes and pointer shell increment

Proposed ADR 0033 extends the native workspace with the first official Light
and Dark themes, independent validated appearance components, a task panel,
pointer focus/drag/resize, minimize/maximize/restore, and a repeatable `desktop`
shell command. Human and machine commands share bounded atomic batches and one
canonical cursor/window state. Login screens, sounds, font/theme asset packages,
durable profiles, animations, and real application surfaces remain open.
The [Native Themes and Pointer Log](../Development/2026-09-26%20Native%20Themes%20and%20Pointer%20Log.md)
records implementation and current validation evidence. All 20 validation targets
passed, including 21 complete keyboard frames, 124 pointer frames, two fresh
native sessions, all five contained termination paths, and normal-image
exclusion. A new graphical QEMU opened with working pointer input as
**Anomalous Workspace - Light and Dark**. VirtualBox remained blocked by the
host AMD-V/KVM conflict. The previous validated keyboard-only increment is
recorded below as its historical baseline.

## Native window workspace implemented and validated

Proposed [ADR 0032](../../docs/adr/0032-start-a-native-window-workspace-and-compositor-service.md)
starts the next desktop increment through `make workspace-run`. A separate
persistent ring-3 vessel owns canonical window state, keyboard policy, and CPU
composition. The portable `anomalous-desktop-workspace` model and
`anomalous-desktop-compositor` now run natively. `workspace-smoke` passed 21
exact full public frames through real keyboard input. Controlled fault,
watchdog, malformed mailbox, malformed saved flags, and orderly exit all
restored resources and left a working bootstrap shell. The full 20-target
validation matrix passed, including fresh desktop/workspace smoke and final
normal-image exclusion. Current evidence belongs in the
[Native Workspace Development Log](../Development/2026-09-26%20Native%20Workspace%20Development%20Log.md),
not in the accepted ADR 0025–0029 fixture claims.

The model has four public demo window slots, two workspaces, and four local
client endpoints. It supports creation/close, focus/raise, move/resize,
minimize/restore, workspace membership, floating/horizontal/vertical layout,
and theme, density, depth, and reduced-motion preferences. Floating geometry
survives tiling and focus does not reorder tiles. Human and machine endpoints
submit the same typed commands with explicit grants and revision checks;
preparation also requires observation authority because its ticket exposes the
candidate. The native keyboard adapter is the first live client. There is no
external agent connection, arbitrary app surface, private content, or executable
plugin.

Presentation starts from an unpublished initial candidate and permits one
pending successor. Once presentation begins, observations and actions remain
unavailable until the complete frame is acknowledged and its revision is
published. The native path copies full-width rows into a private kernel stage;
user space never receives the framebuffer. The first owner-loss policy is
withdrawal and bootstrap-shell fallback with resource reclamation, discarding
the windows. It does not implement surviving-owner recovery from ADR 0030.

The graphical workspace launched on a private disk and supported hands-on
testing while the full validation matrix ran. The interactive session presented
five frames before an orderly Esc withdrawal. At that checkpoint, QEMU remained
open at the bootstrap-shell prompt and that session was preserved. The separate
`workspace-dev.img` and per-run copies protect live VMs across rebuilds. VirtualBox startup was attempted but
blocked by the host KVM/AMD-V conflict (`VERR_SVM_IN_USE`); no host settings
were changed. That increment was keyboard-driven; the newer ADR 0033 adds
pointer input. Text input,
real apps, semantic IPC, persistent settings, restart recovery, and GPU work
remain the next production boundaries. The earlier `desktop-run` launcher below
remains available as its own regression path.

## Interactive development desktop

Proposed ADR 0031 adds an opt-in development launcher: `make desktop-run` boots
the public scene through the isolated native renderer, Enter opens the
bootstrap shell, and `desktop` restores the launcher. The interactive QEMU
smoke, graphical launch, full `make check`, all required QEMU regressions,
additional display/renderer smoke tests, and final normal-image exclusion
passed. The live launcher uses a private disk copy and releases the shared
build lock, allowing development alongside it. VirtualBox startup was attempted
but blocked by the host KVM/AMD-V conflict (`VERR_SVM_IN_USE`). See the [Interactive Desktop Development Log](../Development/2026-09-26%20Interactive%20Desktop%20Development%20Log.md).
This is a temporary bootstrap loop, not the deployed user-space desktop service.

## Verified today

Work resumed on 2026-09-26 with proposed ADR 0030's host presentation-recovery
coordinator. It is the first prerequisite for the native-service boundary,
not a deployed service. The development log records implementation and fresh
validation separately from the accepted native evidence below:
[Presentation Recovery Coordination Log](../Development/2026-09-26%20Presentation%20Recovery%20Coordination%20Log.md).

The implemented `anomalous-desktop-recovery` wrapper passed 5 unit tests,
12 integration tests and 37 ownership/privacy compile-fail tests, plus the
complete `make check` and serial QEMU regression matrix and final normal-image
exclusion. It withholds semantic views across copy, publication and final
acknowledgement; one authorized fresh presenter must redraw the retained
successor before reads reopen. Recovery preserves an already committed revision
without publishing it twice. The canonical coordinator must survive; native
process authentication, service-loss recovery and deployment remain open.

Milestone 1 kernel foundations are in progress atop the demonstrated
milestone-0 seed. These are observed capabilities, not roadmap claims:

- Threshold owns the BIOS boot path; GRUB is not involved.
- Its manifest independently describes and checks the second stage and kernel.
- Threshold reaches x86-64 long mode and hands a versioned `boot_omen` to the
  allocation-free Rust kernel.
- The kernel validates the handoff, reports memory and display state over COM1,
  and draws the initial neumorphic framebuffer surface.
- The kernel loads its own GDT and TSS, provides fixed privilege, double-fault,
  and NMI stacks, and installs a fatal handler for all 32 CPU exception vectors.
- A bounded QEMU fault image proves that only the exact armed invalid-opcode
  vector, address, and selector are accepted as test success.
- The bounded QEMU smoke test reaches `boot.ready`.
- The VirtualBox VM `Anomalous Dev [Threshold]` reached `boot.ready` with a
  1024 by 768, 24-bit framebuffer on 2026-09-08.
- Normal images continue into a bounded bootstrap command loop that drains a
  private interrupt-fed PS/2 channel through a separate provisional US ASCII
  adapter, with a fixed-capacity editor, framebuffer or VGA-text output, and
  five read-only commands.
- Host tests cover private PS/2 decoding, typed queue/loss behavior, layout,
  editing, and command classification. The fresh QEMU shell smoke test corrects
  `versiom` with Backspace plus `n`, then verifies privacy-safe `echo` and
  unknown dispatch while proving its privacy marker is absent from serial
  telemetry.
- An earlier VirtualBox shell checkpoint accepted all five built-ins, an edited
  command, private `echo` content, and unknown input; it remained running at the
  next prompt while COM1 exposed only static command kinds and structured
  results.
- The diagnostic-fault refresh of that VM emitted `kernel.fault_path.ready`,
  accepted an injected `version` command, emitted the next prompt, and remained
  running.
- The feature-only first-circle image completes three ring-3 generations under
  both QEMU and VirtualBox: exact supervisor-read error `0x5`, exact NX-stack
  fetch error `0x15`, verified teardown after each generation, and a clean
  terminal generation.
- The strict QEMU validator derives exact fault addresses from the built ELF,
  checks the complete structured lifecycle, and proves the prototype is absent
  from the normal image. At that checkpoint, the dedicated VirtualBox VM was
  restored to the normal bootstrap shell and observed running at its prompt.
- Threshold now attests only a complete version-2 E820 enumeration. It requires
  VBE 2.0 or newer, selects version-appropriate legacy or linear framebuffer
  fields, and validates geometry, extent, channel separation, and occupied-
  memory separation before graphics activation or publication. The kernel
  independently copies and validates both handoff descriptions, including RGB
  bit-depth bounds and non-overlap, and fails closed with attributable machine
  and human diagnostics.
- The accepted bounded memory manager normalizes whole frames below four GiB,
  reserves low, kernel, and framebuffer memory, and grants allocator- and
  generation-bound leases whose complete extents are cleared and verified.
- Feature images at 96 MiB and 320 MiB under QEMU and 512 MiB under VirtualBox
  proved two allocator-backed address spaces, A-to-B-to-A marker separation,
  explicit rejection of overlap, duplicate binding, and active-root destruction,
  CR3 withdrawal, zeroed same-frame reuse, and exact free-count restoration.
- ADR 0013's BSP-only `legacy_pc` backend installs distinct returning IRQ entry,
  owns PIC/PIT/8042 initialization, advances immutable boot timebase generation
  1, and publishes fixed typed physical transitions with exact loss before later
  delivery. Loss contains IRQ1 until bounded device reinitialization advances
  the source generation and restarts its sequence. NMI remains masked.
- QEMU and VirtualBox each reported initial PIC masks 255/255 and active masks
  252/255, eight real PIT interrupts, and 24 ordered private generation-1
  keyboard transitions at sequences 0 through 23. QEMU advanced tick 0 to 8;
  VirtualBox advanced tick 1 to 9 and reported 130,674 free feature-image frames.
  Both preserved return state, reported exact generation-1 loss at sequence 88
  with count 1, contained IRQ1 at master mask 254, completed bounded device
  reinitialization, rearmed generation 2 at master mask 252, delivered
  generation-2 sequences 0 through 1, restored final masks 255/255, and exposed
  no private probe, error, or fatal record in COM1.
- ADR 0014's fixed feature-only proof binds allocator-backed, one-shot ring-3
  tasks to kernel-owned circle, task, endpoint, sigil, local-binding, and
  lineage records. Task-local references resolve through composite authorized
  queue calls, accepted messages are copied and stamped from current kernel task
  state, and the two synthetic producer roles use byte-identical code without
  turning their labels into authentication.
- The strict QEMU control proof accepted exactly 28 structured records and
  restored its initial 65,114 free frames. The dedicated VirtualBox VM
  `Anomalous Dev [Threshold]` reproduced the exact 28-record lifecycle and
  restored its initial 130,667 free frames. Both runs completed without an
  error or fatal record.
- Independent final review made raw queue mutation module-private, required
  composite authorized calls and complete occupied-record validation, made
  sigil allocators fail closed, and derived receiver and final accounting from
  the lifecycle before the final emulator evidence was generated.
- ADR 0015's feature-only scheduler admits two allocator-backed tasks with
  private roots, distinct privilege stacks, and exact saved contexts. Two real
  PIT IRQ0 deliveries preempt them once each; one exact resumed-task `#UD`
  faults only that task, and the peer then resumes and completes.
- The strict QEMU scheduler proof accepted exactly 25 records at PIT ticks 1
  and 2, restored all 65,112 initial free frames, and restored every task,
  circle, context, queue, lease, bound-lease, and mapping count. The exact
  512 MiB VirtualBox VM reproduced the lifecycle at ticks 2 and 3 and restored
  all 130,665 initial free frames.
- Independent scheduler reviews hardened complete frame/snapshot validation,
  static unexpected-exception diagnostics, privilege-stack and address-space
  ownership, normal-image exclusion, malformed/mutated transcript rejection,
  and successful-path scrubbing. Partial setup or teardown remains terminal and
  quarantines any ownership not conclusively withdrawn.
- ADR 0018's accepted feature-only proof preserves one user-space supervisor
  while one vessel generation faults. The supervisor consumes one kernel-owned
  observation, authorizes one destructive restart at a safe kernel-stack
  checkpoint, and observes a cleared replacement generation complete. It
  restores scheduler, supervision, task, circle, mapping, and allocator
  accounting.
- ADR 0019's accepted feature-only x86-64 rite proof admits one fixed ring-3
  shell-task fixture through DPL-3 vector `0xf3`. Nine ordered calls cover six
  rejections, a 16-byte `console_write` commit, empty `input_read` as
  `would_block`, and terminal `task_exit` without reply copy or `iretq`.
- The strict rite verifier accepted exactly 20 structured records, exposed no
  private console sentinel, restored all 65,116 initial free frames, zeroed
  active/data/table accounting, and proved the gate namespace, helpers, fixture,
  and private marker absent from the normal image.
- For ADR 0019 acceptance, normal-image exclusion rebuilt and inspected the
  ordinary image and proved the rite gate, namespace, helpers, fixture, and
  private marker absent. This slice did not run VirtualBox.
- ADR 0020 now accepts the first composed feature-only shell-vessel skeleton.
  Across one destructive restart, two ring-3 incarnations use fresh task-bound
  rite channels while a persistent supervisor survives one real PIT preemption
  and one exact contained `#UD`.
- The fixed human-source and machine-direct projections each commit the same
  private 17-byte console semantics and observe empty input. Generation 2 exits
  terminally through the rite gate, which copies no reply and selects the
  awakened supervisor rather than returning to the exited vessel.
- The strict composition verifier accepted exactly 38 information records,
  restored all 65,102 initial free frames and zero active object, authority,
  supervision, scheduler, context, mapping, and rite-channel accounting, exposed
  no private fixture data, and proved the entire feature absent from the normal
  image. This acceptance did not run VirtualBox.
- ADR 0021 accepts the host-only `anomalous-session` proof. Its fixed-capacity
  state machine owns bounded private semantic actions, exact FIFO backpressure,
  checked same-lineage session replacement, one consumer, and one
  lost-wake-safe wait without adding a parser, evaluator, authority, kernel
  endpoint, or wire ABI.
- The proof keeps private owners and local receipts move-only, non-formatting,
  and non-hashing; uses explicit disclosure and logical-clear boundaries; and
  defines content-free errors and a privacy-limited observation shape. Origin
  labels remain attribution rather than authentication, observation does not
  authorize emission, and logical clearing is not a secure-erasure claim. The
  embedding host must reserve the complete slot lineage and explicitly close,
  deliver, and acknowledge before destruction.
- At an earlier accepted checkpoint, the ordinary image was restored to the
  dedicated VirtualBox VM with 130,683 free frames and was observed at
  `bootstrap_shell.ready` without an error or fatal record. At the earlier
  interrupt acceptance checkpoint, it also corrected `versiom` with Backspace
  plus `n`, accepted the resulting `version` through IRQ1, and emitted the next
  prompt.
- On 2026-09-13, the ADR 0021 acceptance run passed 8 `anomalous-abi` tests;
  51 `anomalous-session` unit tests and 56 compile-fail documentation tests;
  kernel configurations with 235 default, 240 circle, 235 control, 240 rite, 241
  scheduler, 241 supervision, 246 shell-vessel, 235 memory, and 235 interrupt
  tests; and 35 `xtask` tests. Formatting, script syntax, warning-denied host and
  x86-64 target Clippy, every established QEMU smoke target, and normal-image
  exclusion passed. VirtualBox was not run or required because this host-only
  slice changes no boot or kernel code.
- ADR 0022 accepts the removable x86-64 native session-input bridge. Its
  versioned 16-byte request and 280-byte fixed delivery preserve the physical
  versus semantic input boundary, while one owned pending Rite record and one
  endpoint-gated scheduler reservation bind the exact task, route, wait, and
  readiness across blocking.
- The selected consumer path invalidates the old header, copies the body,
  selects only the reserved consumer, atomically acknowledges and consumes,
  settles the channel, and publishes the reply header last. All 280 injected
  body-copy failures preserved exact endpoint/private-queue, Rite-channel,
  task-table, scheduler, and retained-selection state. Host/native conformance
  covered all 625 four-step traces and the `u64::MAX - 6`/`u64::MAX - 5`
  exhaustion frontier.
- The strict input-wait QEMU proof accepted exactly 19 content-free records,
  including 11 feature-lifecycle records. The full QEMU matrix,
  normal-image exclusion, `make check`, and an explicit all-feature x86-64 ELF
  link passed; independent atomicity, lifecycle, unsafe/privacy, verifier, and
  feature-precedence reviews were clear. This acceptance did not run
  VirtualBox.
- The earlier interrupt/scheduler final review closed fatal serial-boundary,
  strict transcript, empty-IRQ reset, protocol-byte handling, exact PIT-write,
  and complete feature-helper exclusion gaps before that QEMU and VirtualBox
  evidence was regenerated.

- ADR 0023 accepts the separate bounded host authenticated-source and
  focus-routing proof without claiming credential authentication or a deployed
  native router.
- ADR 0024 accepts the first visible output produced by a narrowly granted,
  feature-only ring-3 display vessel. It copies exact versioned RGB8 patches
  through the Rite mailbox to an exclusive kernel framebuffer presenter
  without mapping the framebuffer into ring 3.
- The strict display proof accepted exactly 16 records and 772 calls: three
  rejection probes, 768 full-width commits, and terminal exit. Every rejected
  call preserved the complete canary-backed aperture, teardown restored all
  tracked ownership, and an independent oracle matched all 786,432 pixels in
  the captured 1024x768 frame.
- `make display-demo` leaves that same inspected public fixture visible in a
  QEMU window for end-user review. The pixels remain presentation evidence,
  not an authoritative desktop scene, accessibility tree, focus model, or
  window protocol.
- ADR 0026 accepts the removable supervised semantic-renderer composition. Its
  separately linked freestanding x86-64 load image is 6,469 bytes, occupies two
  image pages, and receives only bounded RX image, RW+NX mailbox, and four-page
  RW+NX stack mappings with `display_update | task_exit` authority.
- Generation 1 survived one real PIT preemption, staged exactly 384 rows,
  reached the exact linked `#UD`, and was fully withdrawn without changing the
  live framebuffer. A fresh generation 2 staged all 768 rows and exited
  terminally before the kernel made one full-frame commit.
- Two protected-source target ELFs were byte-identical. The independent 1024x768
  oracle matched all 786,432 captured pixels, all tracked resources returned
  to their exact initial state, and normal-image exclusion covered the feature,
  private sentinels, and renderer glyph fingerprint.
- The ADR 0026 acceptance run passed `make check` with 329 all-feature kernel
  tests, 56 `xtask` tests, 8 renderer-base tests, and 9 scene-conformance tests,
  plus the full established non-VirtualBox QEMU matrix. VirtualBox was not used
  for this slice.
- ADR 0027 accepts the separate host-only `anomalous-desktop-service` proof.
  It owns ADR 0025's fixed 1024x768, eight-node scene profile, exposes exactly
  one complete committed human/accessibility/machine revision, and retains at
  most one complete private successor through queued, leased, ready, and
  presented phases.
- Strict backpressure returns a competing candidate owner unchanged. One exact
  renderer endpoint may lease an immutable redacted snapshot; one authorized
  renderer replacement preserves that snapshot under a fresh generation and
  second attempt; and renderer readiness alone cannot publish. Only an exact
  receipt minted through the separate trusted presentation control commits the
  prepared semantics and releases producer capacity.
- The service's action/focus facade wraps the scene's move-only local handles,
  exposes only the committed revision, performs no effect, and makes old
  revision handles stale only when publication succeeds. Host evidence covers
  64 valid and 32 invalid initial states, every 64-by-64 valid transition,
  full-slot rejection in every occupied phase, owner-drop non-transitions,
  directed restart and retirement paths, stale and foreign owners, equal public
  IDs under distinct private brands, protected values of unequal lengths,
  static errors, and compile-fail ownership/privacy boundaries.
- ADR 0027 changes no native operation or image. The kernel, `anomalous-abi`,
  Rite layout, ADR 0026 capsule and renderer, framebuffer presentation path,
  boot artifacts, and normal runtime remain unchanged. Its presentation
  receipt is a trusted host assertion, not framebuffer, scanout, or renderer-
  correctness evidence.
- ADR 0028 accepts the separate removable x86-64 native transport proof. One
  explicit 528-byte little-endian redacted snapshot crosses from a narrowly
  granted source into a kernel-owned one-slot copied endpoint and then into a
  separately granted consumer. Exact task, endpoint, surface, scene, revision,
  renderer, and attempt state remains trusted correlation rather than wire
  authority.
- The packaged source flat image is 2,384 bytes in one page and the consumer
  flat image is 5,094 bytes in two pages. Their inspected ELF files are
  1,107,792 and 1,185,928 bytes respectively. The source ELF hash is
  `8efcac631ad19bff57938b5f1aac82d4b3d9df0c2a6009bff05e8f936d6c0046`,
  the 528-byte snapshot hash is
  `97a7e5a8544f2a8a3584beb6df6d1f6052627184df7469c8674545c7fa41871b`,
  and the consumer ELF hash is
  `79076d34284168f8c7b3452e8d7610f6a53cba44b60fa89dc7d001a9cc654f94`.
- The strict QEMU lifecycle completed 11 Rite calls, 9 body copies totaling
  2,176 bytes, one submission, one delivery, one backpressure result, two
  authority denials, two malformed results, two terminal exits, and two kernel
  continuations. It published the consumer reply header last, cleared stale
  reply bytes, retired the source before delivery from the independent endpoint
  copy, consumed the body once, and restored every tracked resource exactly.
- Host fault injection covered every one of the 528 source-copy offsets and
  every one of the 528 destination-copy offsets without premature mutation or
  consumption. Runtime-derived protected probes of different values and
  lengths produced byte-identical bodies and native source payloads; recursive
  artifact and transcript scans found no protected input. The full configured
  host/QEMU validation matrix, dedicated transport smoke, all-feature link and
  precedence checks, warning-denied Clippy, artifact inspection, and normal-
  image exclusion passed. VirtualBox was not run or required.
- ADR 0029 accepts the bounded composition of one live ADR 0027 successor,
  ADR 0028's exact ordinal-61 body, a separately linked ring-3 renderer, one
  supervisor-only 576-frame stage, complete framebuffer verification, an
  independent 786,432-pixel host oracle, and the exact host publication from
  revision/sequence 1/1 to 2/2.
- The strict native lifecycle completed 777 Rite calls, including 775 body
  copies totaling 2,392,160 bytes and exactly 768 ascending full-width row
  commits, before one complete-frame commit. Teardown cleared and released the
  private stage and restored all 65,095 initial free frames before the host
  transaction could publish.
- The ADR 0029 source flat image is 2,384 bytes in one page with SHA-256
  `8bab87d92fa74a43c47321c13743bb371c176169b83cf32bcb9f089a2723f645`;
  the renderer flat image is 10,352 bytes in three pages with SHA-256
  `666c638bd52d76b4883ae0b4bb2a4892fb02fcba0e572440db49ab950e4edc74`.
  The independent host oracle matched every captured RGB pixel before the
  retained private controls were consumed to publish revision 2.
- This evidence covers one successful attempt. Early-exit and partial-stage
  refusal are structural and component evidence rather than a negative QEMU
  run. The declared initial framebuffer is a mutation-oracle baseline, not a
  claimed visual rendering of revision 1. VirtualBox was not run or required.

The seed commit is `ad53279`; the bootstrap-shell checkpoint is `9025a4e`;
the diagnostic-fault checkpoint is `03b852a`; ADR 0011 was proposed at
`603381e`; the first-circle implementation checkpoint is `1d11e3b`; its
accepted hardening checkpoint is `37fb0b7`; ADR 0012 was proposed at `a7696ab`;
the bounded-memory implementation checkpoint is `9d37fd0`; its authority
hardening checkpoint is `1eb2a61`; and its acceptance checkpoint is `da3e639`.
ADR 0013 was proposed and backed up at `1787d1b` before implementation.
The accepted ADR 0014 implementation checkpoint is `7663420`; final
sequence-state invariant hardening is in pushed checkpoint `ba5f513`. ADR 0015
was proposed at `488a68f`; its reviewed implementation checkpoint is
`8e0f85d`, with acceptance at `a5911d9`. ADR 0018's implementation checkpoint
is `3604345` and its acceptance checkpoint is `f1e52bd`. ADR 0019 was proposed
at `fedba98`; its architecture-neutral admission checkpoint is `cddda58`, its
wire-layout hardening checkpoint is `9977014`, and its accepted gate checkpoint
is `7d3a872`. ADR 0020 was proposed at `e7af116`; its reviewed, accepted
composition implementation checkpoint is `8da910a`. ADR 0021 was proposed at
`9835dbb`; its reviewed, accepted host-proof implementation checkpoint is
`a2c72b2`. ADR 0022 was proposed at `e85a7c0`; its reviewed, accepted native
implementation checkpoint is `fcb3578`. ADR 0023 was proposed at `6e6ac14`;
its implementation checkpoint is `83caf3f` and its acceptance checkpoint is
`e9e1f7c`. ADR 0024 was proposed at `b0f7032`; its reviewed implementation
checkpoint is `b6546cc`. ADR 0025's reviewed, accepted host-scene checkpoint is
`2857d8c`. ADR 0026's reviewed supervised-renderer implementation checkpoint is
`562d5a4`. ADR 0027 was proposed at `9d14a7a`; its host-service implementation
checkpoint is `2076eba`. ADR 0028's accepted native transport implementation
checkpoint is `228a168`. ADR 0029's native composition implementation
checkpoint is `2f453e7`, with acceptance-evidence hardening at `e605f54`.
Generated images, logs, screenshots, and debug artifacts remain under the
ignored `build/` directory.

After a power interruption on 2026-09-09, `git fsck` was clean, local and
remote `main` still matched `37fb0b7`, and the dedicated VirtualBox VM returned
to its normal bootstrap-shell image. This was recovery evidence only; the
memory ownership evidence was subsequently generated from the hardened images.

## Fixed first-circle proof accepted

ADR 0011 bounds the first isolation experiment. The feature-only x86-64 image
uses a private CR3 and one fixed ring-3 window across
three generations: exact denial of a present supervisor-only read, exact denial
of a present NX-stack fetch after a clean restart, and a terminal report from a
second clean restart. Each generation must restore the original CR3, clear its
private page tables and code, data, stack, and privilege-stack residue with
volatile writes, and verify zero before replacement.

Host checks, the strict `make circle-smoke` event sequence, normal-image
exclusion, existing QEMU regressions, and the VirtualBox run all succeeded on
2026-09-09. This is verified capability only for the fixed test image; it does
not generalize the policy or lifecycle machinery named below.

## Bounded bootstrap memory ownership accepted

ADR 0012 accepts the BSP-only ownership slice. The strict QEMU proof reported
24,162 free frames at 96 MiB and 81,506 at 320 MiB, an exact 57,344-frame delta
for the 224 MiB RAM difference. Both runs selected data frames `0x17d000` and
`0x17e000` and roots `0x17f000` and `0x183000`. The dedicated 512 MiB VirtualBox
run reproduced the lifecycle with eight normalized regions, 130,675 free and
917,901 unavailable frames, the same extents and markers, and no error or fatal
record.

Independent review drove fixes for allocator-instance provenance, unsafe
physical-clear authority, mapped-lease transfer, fail-closed framebuffer
parsing and reservation, strict transcript prerequisites, and visible packed-
pixel failure diagnostics. `make check`, all existing QEMU smoke suites,
normal-image exclusion, the two-size memory proof, and VirtualBox all passed.
The ignored `build/virtualbox-memory.log` preserves the local VM trace.

The result is ownership bookkeeping, not general isolation: it has no heap or
general process model, is BSP-only, trusts truthful firmware after structural
checks, and retains Threshold's writable/executable identity map for the first
four GiB. Direct BIOS E820 fault injection and repeated singleton publication
are not host-executed; code review covers those transitions, QEMU and VirtualBox
execute the production initializer, and kernel tests plus emulator gates cover
its fail-closed handoff boundary.

## Not implemented

The kernel does not yet have a heap or general-purpose allocator, production
scheduler, general user address spaces, process isolation, general IPC,
filesystem, package manager, or secure user shell. It has no general task/circle
runtime or production vessel supervisor. It also has no ACPI/APIC topology,
SMP interrupt routing, calibrated or wall-clock time, deadlines, general
preemption policy,
or user-space device/input model. Outside fixed test features, Rust code
executes with kernel privilege and exceptions are fatal rather than recoverable.
NMI remains masked, and the fixed exception and scheduler privilege stacks have
no guard pages. The legacy interrupt backend, provisional keyboard layout, and
bootstrap interpreter are bring-up aids, not production platform support, a
full input stack, or Canticle. The boot image is integrity-checked but not
cryptographically verified.

The accepted host session and router models are not production kernel paths.
ADR 0022 proves one removable versioned nonempty reply and exact
blocked-consumer wake, but the normal image still has no production
semantic-session transport, general wait/wake facility, deployed authenticated
semantic router, or real runtime owner enforcing orderly close before
destruction. ADR 0023 accepts only the bounded host-side routing proof.

The normal image also has no user-space compositor, window server, display
manager, deployed canonical semantic scene, accessibility service, or focus
and input policy. ADR 0024 accepts only a removable presentation feature
beneath those facilities.

ADR 0025 accepts the separate host proof for the next boundary: one exact
eight-node scene revision derives a 25-command standard-depth or 21-command
flat accessible render plan, an eight-node accessibility tree, and an
eight-node/two-action machine projection together. Its complete 96-state
matrix, atomic replacement, protected-label redaction, and exact focus/action
parity are implemented and exhaustively tested. ADR 0027 now owns this exact
profile inside a bounded host service, but neither crate is deployed in the
normal image.

ADR 0026 accepts the bounded native composition without moving that scene
authority into ring 0 or the pixel worker. Its build-time conformance step emits
a stripped redacted capsule; two supervised renderer incarnations write only
fresh kernel-owned full-frame stages; and only the successfully exited
replacement publishes. This remains a removable feature proof, not a
normal-image compositor, window server, or display manager. ADR 0029 separately
composes the live transactional surface with one successful native renderer;
ADR 0026 remains the independent bounded restart proof.

ADR 0027 accepts one host-only transactional surface service around the fixed
scene. It preserves one committed public revision while one complete successor
is queued, leased, ready, or presented; applies strict one-slot backpressure;
permits one fresh renderer retry; and commits semantics only after a trusted
presentation receipt. Its action/focus facade is revision-bound and
effect-free. ADR 0029 now retains a live instance of that transaction while
ADR 0028's fixed body drives one exact native renderer, then consumes the
private host controls only after framebuffer and independent pixel evidence.
This is still a host-run conformance bridge rather than a deployed service or
cross-process acknowledgement protocol.

ADR 0028 accepts only a removable one-source/one-consumer transport feature.
Its fixed body, endpoint, tasks, Rite operations, and grants are absent from the
normal image. ADR 0029 composes that transport with one supervised ring-3
renderer, a private stage, the framebuffer presenter, and the retained ADR
0027 transaction for one successful attempt. It does not turn the feature
harness into a native scene, window, or compositor service, nor does it define
the cross-process presentation protocol needed to deploy that composition.

The normal image therefore still has no deployed native semantic/window/
compositor service, cross-process presentation acknowledgement, scanout or
page-flip completion, GPU path, general desktop, or stable graphics ABI.
ADR 0032 now starts a separate opt-in native window-service path. Its public
window model does not yet provide application admission, cross-process client
authority, or normal-image deployment.

These omissions matter when describing the first shell: an interactive loop in
the current kernel can be a bring-up instrument, but it cannot be presented as
a secure user shell or a vessel.

## Immediate direction

The product-facing destination is a usable user-space desktop and shell with
simple commands, with the same authoritative semantics available to people and
machines. The current bootstrap interface and removable desktop feature proofs
now reach one complete native render, framebuffer verification, and paired host
semantic publication. ADR 0032 now starts a distinct native workspace boundary
with canonical window policy and software composition in one persistent
unprivileged vessel.
This preserves the fixed accepted proofs while creating room for real window
lifecycle and declarative customization.

ADR 0030 starts with explicit semantic unavailability during a presentation
transaction and a retained redacted successor for one fresh presenter to
redraw. Its host coordinator must survive. ADR 0032 adds a separate private
writable vessel and retained service lifetime with task-bound frame
presentation. Its first owner-loss policy is withdrawal
and shell fallback. Recovering windows after canonical-owner loss and deploying
independent application/client supervision still require separate evidence.

A working dependency sketch, not yet an accepted plan:

1. establish attributable faults and deterministic test entry points
   (**implemented for x86-64 CPU exceptions**);
2. prove one fixed private-CR3 ring-3 boundary and clean replacement
   (**implemented and accepted in ADR 0011**);
3. establish bounded bootstrap physical and virtual memory ownership
   (**implemented and accepted in ADR 0012; general ownership remains open**);
4. add interrupts, time, and an input transport
   (**implemented and accepted in ADR 0013; general platform support remains open**);
5. define task, circle, IPC, and sigil primitives
   (**fixed allocator-backed ring-3 proof implemented and accepted in ADR 0014;
   general facilities remain open**);
6. prove bounded preemption, private saved contexts, and one task-local fault
   with peer continuation
   (**fixed two-task PIT proof implemented and accepted in ADR 0015; production
   scheduling and general recovery remain open**);
7. prove one persistent supervisor can observe failure and replace a vessel
   (**fixed one-restart proof implemented and accepted in ADR 0018; production
   service lifecycle and policy remain open**);
8. define fixed-width rites, task-bound admission, and one native x86-64 gate
   (**fixed shell-task proof implemented and accepted in ADR 0019; the gate is
   absent from normal images and no stable semantic invocation path exists**);
9. compose one fixed human source projection and one machine-direct projection
   over the same low-level rite and supervised lifecycle
   (**implemented and accepted in ADR 0020; this is not Canticle or a semantic
   command encoding**);
10. prove bounded private semantic ingress, checked session replacement,
    lost-wake-safe waiting, and one fixed native delivery/wake bridge
    (**implemented and accepted in ADRs 0021 and 0022; production transport
    remains open**);
11. prove host-asserted source binding, explicit human focus, and an independent
    machine route without claiming credential authentication
    (**implemented and accepted in ADR 0023; deployment, credential
    authentication, and focus policy remain open**);
12. prove a ring-3 task can present bounded pixels without receiving raw
    framebuffer authority
    (**implemented and accepted in ADR 0024; this is not a compositor or
    semantic desktop**);
13. define one canonical bounded desktop scene whose committed revision derives
    both an accessible human render plan and a machine-readable semantic
    projection
    (**implemented and accepted as a host-only proof in ADR 0025; one bounded
    native composition is accepted in ADR 0029, while deployment remains
    open**);
14. compose that exact scene with one supervised ring-3 renderer and
    failure-atomic full-frame publication
    (**implemented and accepted in ADR 0026; one live-transaction transport
    composition is accepted in ADR 0029, while a deployed compositor remains
    open**);
15. preserve one private successor across strict backpressure, one renderer
    replacement, and a trusted presentation-receipt boundary before publishing
    its paired human and machine semantics
    (**implemented and accepted as the host-only ADR 0027 service; ADR 0029
    binds one retained transaction to native presentation evidence, while a
    deployed acknowledgement protocol remains open**);
16. copy one explicit redacted semantic-surface body from a separately granted
    source through one kernel-owned slot to one separately granted consumer
    (**implemented and accepted in ADR 0028; the bounded render, presentation,
    acknowledgement, and publication composition is accepted in ADR 0029**);
17. retain one live surface transaction while its exact native body drives an
    isolated renderer, a complete private stage and framebuffer verification,
    then publish its paired semantics only after an independent pixel oracle
    (**implemented and accepted in ADR 0029 for one successful attempt; this is
    not a deployed service or cross-process presentation protocol**);
18. build a persistent native window owner and software compositor with
    revisioned granted commands, public demo windows, layouts, configuration,
    complete-frame presentation, and contained shell fallback
    (**implemented and verified by native smoke and the full validation matrix
    in proposed ADR 0032; independent apps, private content, external agent IPC,
    and owner-loss recovery remain open**);
19. admit real application surfaces and an authenticated semantic IPC path,
    then add text input, a user-space shell, durable declarative
    customization, service recovery, and measured GPU/multiple-output support
    without adding ambient authority or divergent human/machine policy.

The implemented harness shortens feedback loops, accepts only bounded printable
ASCII, exposes no implied security boundary, and does not implement or freeze
the proposed Canticle syntax or ABI.

ADR 0012 accepts the first bounded portion of step 3: reject incomplete firmware
maps, normalize and reserve physical extents, grant allocator- and
generation-checked frame leases, and prove two owned non-W+X mappings at one
virtual address can be withdrawn and cleared before reuse. General physical and
virtual memory management remains a later design rather than an implication of
this bootstrap proof.

## Interrupt, time, and input delivery accepted

ADR 0013 accepts the bounded slice: BSP-only returning IRQ entry over a
replaceable `legacy_pc` PIC/PIT/8042 backend, fixed typed per-source records,
nonwrapping source and timebase identity, same-timebase monotonic ticks, explicit
loss and controlled generational rearm, and a private physical-key stream below
layout interpretation. The legacy backend is used only because `boot_omen` does
not yet carry ACPI/MADT topology.

The implementation keeps physical human input and AI authority distinct. AI
clients will later use authenticated IPC and versioned invocations; they cannot
fabricate keyboard transitions through this path. COM1 remains diagnostic
output rather than a control channel. The accepted proof supplies only the
hardware mechanism and metadata boundary—not IPC, authorization, exec-hag, or
semantic AI control.

## Fixed task, circle, IPC, and sigil proof accepted

ADR 0014 accepts the bounded experiment: fixed-capacity kernel-owned
identity and authority tables bound to allocator-backed, one-shot ring-3 tasks.
Task-local sigil references authorize copied messages to one two-slot endpoint,
while the kernel stamps provenance that user state cannot replace. Sequential
synthetic human and machine fixtures run byte-identical producer code before a
receiver drains both records in order.

`make check` passed 3 ABI, 193 kernel, and 22 verifier tests plus warning-denied
target Clippy. All QEMU regressions and normal-image exclusion passed. The
control proof produced exactly 28 records and restored 65,114 free frames under
QEMU and 130,667 under VirtualBox. The normal image is restored and running at
`bootstrap_shell.ready` with 130,683 free frames and no error or fatal record.

This result is explicitly not a scheduler, stable syscall or IPC ABI, general
circle or vessel runtime, authenticated identity system, semantic rite path,
Canticle, or exec-hag. The role fixtures provide synthetic attribution, not
authentication.

## Bounded preemption and user-fault containment accepted

ADR 0015 accepts the next fixed mechanism proof. An architecture-neutral
round-robin table composes ready, running, suspended, faulted, and exited task
transitions. The x86-64 harness binds two contexts to separate one-task circles,
private roots, and allocator-owned 16 KiB privilege stacks. Exactly two real
PIT IRQ0 deliveries preempt each task once. The first task then resumes and
executes one exact `ud2`; the kernel faults only that task and resumes the peer,
which verifies private continuity and completes.

`make check` passed 3 ABI tests, 214 base kernel tests, 220 scheduler-feature
kernel tests, and 26 verifier tests plus warning-denied Clippy. The strict
25-record QEMU proof observed ticks 1 and 2 and restored 65,112 free frames. The
exact VirtualBox VM reproduced it at ticks 2 and 3 and restored 130,665. All
prior QEMU regressions and normal-image exclusion passed before the ordinary VM
image was restored and left running at `bootstrap_shell.ready` with 130,683
free frames.

This is not a production scheduler, general preemption or fault policy, stable
context/syscall ABI, authenticated human/AI control path, vessel supervisor,
SMP implementation, extended-state switch, or denial-of-service boundary.
Successful teardown is complete; setup or teardown inconsistency is terminal
and leaves any unresolved ownership quarantined until halt.

## Bounded vessel supervision and restart accepted

ADR 0018 accepts one fixed relationship between a persistent supervisor fixture
and one restartable vessel generation. A real PIT preemption lets the supervisor
block before generation 1 resumes and faults at one exact `#UD`. The supervisor
consumes that kernel-owned observation, authorizes one replacement at the saved
kernel-stack checkpoint, observes generation 2 complete, and then exits. The
proof withdraws each generation in dependency order and returns supervision,
scheduler, task, circle, mapping, context, and allocator accounting to zero.

This is not a general vessel manager, loader, package lifecycle, health check,
restart policy, authenticated operator, or stable supervision ABI.

## Fixed x86-64 rite gate accepted

ADR 0019 accepts allocation-free, fixed-width rite prefixes, a task-bound
architecture-neutral admission core, and one removable x86-64 proof gate. The
fixed shell-task fixture models a future supervised vessel but creates no
supervision relationship. Its RX code, RW+NX mailbox, RW+NX stack, fixed
`0xf3` gate, exact running task, and kernel-selected `shell_minimum` grant admit
no arbitrary pointer or client-label authority.

The 20-record QEMU lifecycle covers nine calls in order: unknown operation,
missing console right, display-right overclaim, transport overflow, invalid
UTF-8, successful 16-byte screen commit, empty-input `would_block`, invalid exit
reservation, and terminal exit. Six failures carry no reply payload. Terminal
success copies no reply and does not `iretq` into the exited task. Teardown
restored all 65,116 initial free frames and zero active/data/table accounting.

The proof is BSP-only with IF clear and NMI masked. It does not prove concurrent
mailbox mutation, general user-copy, scheduling, nonempty input delivery,
composition with ADR 0018 supervision, a user-space shell, authenticated
human/AI identity, or a production/stable syscall ABI. The native kernel and
rite transport target remains x86-64; future IA-32 machine-code and 32-bit Win32
ABI support belongs in a user-space compatibility veil that translates into
fixed-width native rites.

## Fixed supervised shell-vessel composition accepted

ADR 0020 accepts a removable x86-64 proof that composes the previously separate
scheduler, supervision, and rite mechanisms. Generation 1 projects one exact
compiled human source into `console_write`, observes empty input, survives a
real PIT preemption, then faults at one ELF-derived `ud2`. Its persistent
supervisor consumes the observation and reaches the safe kernel-stack restart
checkpoint before the kernel retires the old rite channel and destructively
withdraws the generation.

Generation 2 proves zeroed storage reuse and starts a fresh task-bound channel
at sequence one. Its fixed machine-direct request matches the first
generation’s operation, payload kind, declared right, bounds, body, and result.
After the same empty-input result, zero-status `task_exit` completes the
scheduled task, publishes and consumes the supervision result, wakes the
supervisor, copies no reply, and never restores the exited vessel.

The QEMU proof exited with debug status 33 and emitted exactly 38 schema-1
information records. It observed PIT tick 11, five rites, two private 17-byte
console commits, one restart, one terminal exit, two retired channels, complete
storage clearing, and restoration of all 65,102 initial free frames. The
verifier rejects lifecycle and terminal mutations, private disclosure, and
release-accounting changes; normal-image exclusion rejects the complete feature.

This remains a fixed, single-BSP, NMI-masked mechanism proof. It adds no
Canticle parser, shell loop, physical input, authenticated semantic identity,
general loader or vessel runtime, production policy, SMP support, stable ABI,
or normal-image gate. The kernel remains x86-64-native; IA-32 machine code and
the 32-bit Win32 ABI remain user-space compatibility-veil responsibilities.

## Bounded private shell-session ingress accepted

ADR 0021 accepts an allocation-free, `no_std` host proof above the kernel
boundary. One session incarnation binds exact nonzero session, consumer, and
route freshness to a four-entry FIFO of bounded semantic editing actions and at
most one wait. Within a host-reserved exclusive lineage, checked close and
replacement prevent queued typeahead, prepared submissions, or stale wait
identities from crossing an owner incarnation. The two-step prepare/commit
protocol closes the check-then-sleep lost-wake window,
and revision headroom preserves orderly close plus terminal acknowledgement at
counter exhaustion.

Private content owners move rather than clone, expose content-derived values
only through named local accessors, and share one logical-clear path on
consumption, close, and drop. This does not authenticate clients, authorize an
observation sink, or claim secure erasure of caller copies, compiler temporaries,
or hardware state.

At implementation checkpoint `a2c72b2`, 51 unit tests and 56 compile-fail
documentation tests passed. The complete `make check` matrix, every established
QEMU smoke target, and normal-image exclusion also passed. No VirtualBox run was
required because the accepted crate is not linked into boot or kernel code.

The privileged mechanism boundary is accepted in ADR 0022: the kernel has a
removable nonempty semantic-session reply and exact nonterminal wake proof. ADR
0023 now accepts a host-only router that consumes an external authentication
assertion, but there is still no deployed session service, credential
authenticator, production focus service, or real shell runtime consuming the
mechanism. Physical input and semantic authority remain separate. ADR 0010 and
Canticle remain Proposed.

## Bounded native session input and exact wake accepted

ADR 0022 composes one versioned semantic-session rite, fixed private endpoint,
owned pending read, endpoint-gated scheduler wake, selected-frame reply, route
closure, and destructive teardown under one x86-64 feature proof. Immediate
delivery and blocked delivery use the same fixed body and copy-before-consume
contract. Input publication wakes only the exact blocked consumer at the FIFO
tail while leaving the publisher current; closure clears typeahead and resolves
the same pending wait once as a payload-free interruption.

The native selected completion advances revision twice atomically, matching the
host model's separately observable acknowledgement and receive without
exposing an intermediate kernel state. The strict transport publishes its
two-byte validity header last. Exhaustive differential traces, every-byte
failure injection, exact full-state snapshots, the 19-record QEMU lifecycle,
normal-image exclusion, and the all-feature final-link proof passed at
checkpoint `fcb3578`.

This does not authenticate any person, machine, device, paste source,
accessibility service, or remote peer. It supplies no focus policy, public
publisher, production session host, general scheduler, secure erasure, SMP
claim, stable ABI, IA-32 kernel, Canticle evaluator, or normal-image shell
runtime.

## Bounded authenticated-source routing accepted

ADR 0023 accepts the separate `no_std`, allocation-free, unsafe-free
`anomalous-session-router` host crate. It owns exact session routes A and B,
consumes trusted host assertions for two fixed source slots, and binds each
exact principal, source generation, fixed origin, route, and per-source request
sequence. A live human binding is required before controller activation creates
fixed A focus; the only transfer is A to B. Machine admission has no route
selector and always binds the current exact B incarnation.

Every router has a private nonwrapping process-local instance brand, so equal
public router identities cannot mint cross-router authority. Two-phase
prepare/publish revalidates source, focus, route, and exact-next request state
before session mutation and returns private ownership on rejection. Transfer
closes and clears A before installing B, invalidates held human-A work, preserves
unchanged machine-B work, and retains any terminal wake until acknowledgement.
Controller revocation does not require the source token. Once focus reaches
shared B, focus revocation refuses to retire the route until control explicitly
revokes the live machine binding.

At implementation checkpoint `83caf3f`, 24 router unit tests, 46 independent
compile-fail ownership/privacy cases, all `7^4 = 2,401` declared critical
routing traces, warning-denied Clippy and rustdoc, `make check`, every
established QEMU smoke target, and normal-image exclusion passed. VirtualBox was
not required because this host-only crate changes no boot, kernel, ABI, or image
path.

Principal attribution remains local because ADR 0022's version-1 delivery
carries origin only. The accepted proof does not authenticate credentials,
decide focus policy, provide secure attention or physical-input routing, define
a wire or kernel ABI, or deploy a production session runtime.

Desktop publication likewise remains host-local. ADR 0028 now accepts one
copied, versioned native projection of ADR 0027's fixed redacted snapshot and
freshness fields, but it does not return renderer acknowledgement or actual
presentation evidence to that host transaction. Window lifecycle, input/focus
arbitration, action execution, and general composition remain separate policy
and authority decisions.

## Bounded user-space display presentation accepted

ADR 0024 accepts a separate `display_vessel_test` image. Its fixed ring-3 task
holds only `display_update | task_exit` and maps exactly one RX code page, one
RW+NX Rite mailbox, and one RW+NX stack. The framebuffer address, pitch,
channel masks, and user mapping remain unavailable to the task. Architecture
code copies each complete body into fixed kernel scratch before decoding an
exact 40-byte `rite_display_patch_v1` header and tightly packed RGB8 payload.

At checkpoint `b6546cc`, the strict QEMU run accepted 772 calls: denied
authority, malformed flags, an out-of-bounds rectangle, 768 full-width row
commits, and terminal exit. Each rejected request preserved every byte of the
canary-backed aperture. The task-root walk proved that the complete aperture
remained supervisor-only, and teardown withdrew and cleared all feature-owned
task, channel, mapping, root, scratch, and lease state before restoring exact
accounting.

The retained strict-P6 capture matched an independent oracle at all 786,432
pixels. `make display-demo` exposes the same inspected image for subjective
end-user review. The full host and non-VirtualBox QEMU matrix,
`normal-exclusion`, warning-denied Clippy, explicit all-feature freestanding
build, and strict ELF link passed. The focused suites passed 307 display-kernel
tests and 46 `xtask` tests.

This is a bounded presentation mechanism, not a compositor, window server,
semantic scene, focus or input policy, production graphics ABI, GPU path, or
normal-image user-space runtime. The task root retains the supervisor-only low
identity branch; CPL3 cannot access the framebuffer, but this is not a KPTI or
Meltdown-class speculative-isolation claim. ADR 0025 defines the separate host
semantic revision, and ADR 0026 now accepts the host-derived redacted capsule,
supervised renderer, and staged whole-frame publication bridge through this
presentation mechanism.

## Canonical semantic scene proof implemented

ADR 0025 accepts a dependency-free, `no_std`, allocation-free, unsafe-free
host crate for one exact 1024x768 scene. Each privately branded, nonwrapping
committed revision derives its accessible render plan, accessibility tree, and
machine projection together. Public action and focus references remain
correlation data; only revision- and instance-bound move-only handles resolve
or traverse, and neither path executes an effect or grants authority.

At checkpoint `2857d8c`, 18 unit tests and 129 compile-fail documentation tests
passed. Independent oracles enumerate all 96 declared construction candidates,
accept 64, reject the 32 focus-disabled states, and verify exact 25/21 paint
budgets, eight accessible nodes, eight machine nodes, two actions, contrast,
flat-mode differences, protected-label noninterference, lifecycle, and
stale/foreign handle rejection. Separate malformed and invalid replacement
tests prove failure-atomic preparation. The complete host check,
warning-denied Clippy, every established QEMU regression, and the unchanged
`normal-exclusion` regression passed; the kernel dependency tree separately
confirms that the scene crate is absent from the normal image.

This host scene proof itself has no renderer, pixels, hit testing, input route,
action execution, authentication, secure attention, persistence, stable ABI,
or normal-image linkage. ADR 0026 accepts its use in a bounded supervised
user-space renderer composition, and ADR 0027 accepts its use in a bounded host
publication transaction. ADR 0028 accepts one fixed copied native projection;
none of these generalizes the scene into a window system or deployed desktop
service.

## Supervised semantic renderer composition accepted

ADR 0026 accepts a private build-time conformance bridge from the exact ADR
0025 scene to a separately linked freestanding renderer. Two protected-source
builds produced byte-identical complete target ELFs. The inspected sole RX
load segment is 6,469 bytes across two pages, and inspection rejects every
dynamic or relocation surface. The task runs with only a bounded RX image, one
RW+NX mailbox, a four-page RW+NX stack, and the `display_update | task_exit`
grant. Neither framebuffer nor supervisor-owned stage is mapped into ring 3.

In the strict QEMU proof, generation 1 took exactly one real PIT preemption,
staged rows 0 through 383, and reached its exact linked `ud2`. The supervisor
contained the fault and fully withdrew and cleared the incomplete generation
while the live framebuffer remained unchanged. Fresh generation 2 staged all
768 rows, exited terminally without reply, and enabled exactly one complete
frame commit. The independent oracle matched all 786,432 pixels, and exact
allocator, mapping, task, circle, channel, authority, supervision, scheduler,
context, CR3, privilege-stack, and task-switched state was restored.

`make check` passed with 329 all-feature kernel tests, 56 `xtask` tests, 8
renderer-base tests, and 9 scene-conformance tests. The full established
non-VirtualBox QEMU matrix and normal-image exclusion passed; exclusion includes
the renderer glyph fingerprint and private source sentinels. VirtualBox was not
used. This remains a removable fixed-fixture proof, not a compositor, window
server, display manager, composition with ADR 0028's native transport, general
scene protocol, or normal-image desktop runtime.

## Transactional semantic-surface service accepted

ADR 0027 accepts the host-only, `no_std`, allocation-free, unsafe-free
`anomalous-desktop-service` crate. It owns one exact ADR 0025 scene incarnation
and keeps the complete committed render, accessibility, and machine projections
public together. At most one complete successor exists, and it remains private
while queued, leased, renderer-ready, or covered by a trusted presentation
receipt. A second producer receives its complete candidate owner back rather
than overwriting, coalescing, or dropping the pending revision.

The renderer sees only a fixed, immutable, redacted snapshot of at most 1,024
bytes. It receives no scene control, projection owner, local action/focus
handle, protected source, or presentation authority. One surface-control-
authorized replacement invalidates the first renderer generation and reoffers
the same snapshot as attempt two. Old endpoints, leases, prepared
presentations, and cross-service owners remain stale even when their public
scene, surface, and renderer identifiers match. A second replacement is
refused, and dropping a progression owner performs no protocol transition.

The separate presentation control converts one exact `prepared_presentation`
into a receipt only at the trusted host boundary. Attestation still leaves the
old semantic revision public; successful receipt consumption alone commits the
prepared scene and releases the one producer slot. The public action/focus
facade delegates to the committed scene through service-branded move-only
handles. Existing handles remain usable while a successor is private and
become stale after publication; neither action resolution nor focus traversal
executes an effect.

The fixed-profile validation accepts all 64 valid scene states, rejects all 32
focus-disabled states with ownership return, and covers every 64-by-64 valid
transition while comparing the complete public projections before each
publication boundary. Directed tests cover every declared transaction phase,
one replacement from leased and ready states, strict backpressure, retirement,
owner-drop non-transitions, stale/foreign and equal-public-ID/different-brand
denial, publication freshness, protected-source values of unequal lengths,
typed snapshot-field equality, content-free errors, and compile-fail
authority/privacy constraints. This is directed bounded evidence, not a claim
about arbitrary geometry, general scene graphs, concurrency, or exhaustive
future service states.

The crate has no kernel, `anomalous-abi`, vessel, Rite, framebuffer, renderer-
image, capsule, or normal-image dependency. ADR 0026's 416-byte fixed capsule
and native proof are unchanged. ADR 0027 defines no serialized layout or
stable ABI, and its presentation receipt does not inspect pixels or prove
scanout. ADR 0028 separately accepts a copied/versioned native projection, but
delivery alone neither completes this service's render lease nor proves
presentation. ADR 0029 accepts one bounded composition in which the exact body
drives supervised rendering and verified framebuffer presentation before the
retained private controls publish. Deployment, the cross-process presentation
protocol, and window/input/focus/action policy remain separate work.

## Native semantic-surface transport accepted

ADR 0028 accepts one removable x86-64 transport proof around a fixed 528-byte
version-1 body. The core codec is `no_std`, allocation-free, unsafe-free, and
independent of scene/service policy. Its optional adapter maps the complete
borrowed ADR 0027 view through explicit named fields; the consumer validates
the whole body against an independent hand-maintained typed oracle. No private
Rust object representation, enum discriminant cast, padding, service brand, or
move-only authority owner crosses the wire.

The source holds only `semantic_surface_submit | task_exit`; the consumer holds
only `semantic_surface_read | task_exit`. The kernel binds their exact task
incarnations and a private endpoint generation to the expected surface, scene,
base/successor revision, renderer generation, and delivery attempt. Submission
copies before parsing and commits only into an empty one-slot endpoint. Read
copies before consuming, clears stale destination bytes, and publishes its
valid reply header last.

At checkpoint `228a168`, the packaged source flat image was 2,384 bytes in one
page and the consumer flat image was 5,094 bytes in two pages. Their ELF sizes
were 1,107,792 and 1,185,928 bytes. The dedicated QEMU proof completed 11 Rite
calls, 9 body copies totaling 2,176 bytes, one committed submit and delivery,
one backpressure result, two authority denials, two malformed results, two
terminal exits, and two restored kernel continuations. The source retired
before the consumer received the independent endpoint-owned copy, and teardown
restored every tracked channel, task, scheduler, endpoint, mapping, address-
space, scratch, and allocator count exactly.

Every source and destination body-copy offset was fault-injected across all 528
bytes with no premature state mutation or consumption. Two runtime-derived
protected inputs of different bytes and lengths produced identical snapshots
and source payloads. Derived-probe scans covered Cargo target trees, generated
files, ELFs, flat images, wrappers, the feature kernel, the normal image, and
the transcript; none contained the protected values. The accepted validation
matrix included `make check`, warning-denied host and x86-64 Clippy, all-feature
precedence/link and artifact checks, every configured QEMU regression, the
dedicated transport smoke, and final normal-image exclusion. VirtualBox was
not used or required.

This proof ends at one-time copied delivery. It does not render the body,
complete an ADR 0027 lease, stage or present pixels, prove scanout, acknowledge
the transaction, or publish semantic revision N+1 by itself. ADR 0029 accepts
one separately bounded composition of those later steps.

## Native semantic render-and-present composition accepted

ADR 0029 accepts one removable x86-64 conformance bridge from a live retained
ADR 0027 transaction through ADR 0028 transport, native rendering, staged
framebuffer presentation, independent host verification, and exact paired
semantic publication. The retained service exposes revision 1 throughout the
native run. Its exact ordinal-61 successor becomes the 528-byte source body;
the kernel-owned endpoint outlives the retired source and delivers that body
once to a separately linked ring-3 renderer with only
`semantic_surface_read | display_update | task_exit` authority.

The renderer copies the delivery into private owned storage, validates the
complete typed profile, and submits exactly 768 ascending 1024-pixel RGB8 rows.
The kernel holds them in one zeroed, supervisor-only 576-frame stage. The live
framebuffer stays at the declared mutation-oracle baseline until the renderer
has completed, the completion-only supervision observation has been consumed,
and all fallible source, renderer, supervisor, scheduler, channel, endpoint,
mapping, address-space, scratch, and private task state has been withdrawn.
One complete-frame copy follows preflight; kernel readback compares the visible
aperture with the exact stage and the padding with the baseline before the stage
is cleared and released.

At implementation checkpoint `2f453e7`, the strict lifecycle recorded 777 Rite
calls, 775 body copies totaling 2,392,160 bytes, 768 row commits, and one final
framebuffer commit. It restored all 65,095 initial free frames. The retained
private host coordinator then verified the closed-world transcript and compared
all 786,432 captured RGB pixels with an independent semantic oracle before it
completed the render lease, attested presentation, published, and required
revision 2 with publication sequence 2.

The inspected source flat image is 2,384 bytes in one page with SHA-256
`8bab87d92fa74a43c47321c13743bb371c176169b83cf32bcb9f089a2723f645`.
Its ELF is 1,107,792 bytes with SHA-256
`a2bcd57a22801fe821ddb089d0ecfefa2efd137facf28756878672aa1ef0c9a9`;
its 3,848-byte wrapper hash is
`3ac25fc3177f11254ab037584a135be57a139fa6734842042eb6d35a09063bad`.
The renderer flat image is 10,352 bytes in three pages with SHA-256
`666c638bd52d76b4883ae0b4bb2a4892fb02fcba0e572440db49ab950e4edc74`.
Its ELF is 1,239,056 bytes with SHA-256
`fcc9decbaddb8122063ac88a52c7dfd1da26b27b287fd4b926b1d4b491bb33ac`;
its 11,744-byte wrapper hash is
`74693a532c34d19141e6ebf0d0d240b04d98a5c5117495504ae534f6e25a5573`.

The proof covers one successful attempt only. Early exit and partial completion
are rejected by the implementation's structural and component evidence, not by
a dedicated negative QEMU run. The initial framebuffer baseline is a complete
mutation oracle, not a proven visual rendering of semantic revision 1. The
framebuffer copy and host publication remain separated by a crash gap.
Nothing here proves scanout completion, a page flip, vsync, GPU/DMA fences, a
general desktop, a deployed native service, a stable ABI, or cross-process
presentation authority. VirtualBox was not used for that accepted proof. The
new ADR 0032 workspace increment is recorded separately above; it does not
retroactively broaden these ADR 0029 claims.

## Interactive proof implemented

The first vertical slice now:

- accepts bounded PS/2 input through a host-tested decoder;
- separates a literal line classifier from built-in dispatch;
- invokes only `help`, `version`, `about`, `clear`, and `echo`;
- renders human output while emitting privacy-limited structured outcomes; and
- runs through an automated injected-keyboard QEMU test.

ADR 0022 now accepts the foundational native bridge: a separate versioned
semantic-session rite, copy-before-consume nonempty reply, owned pending read,
and exact task-local wake. Its publisher remains a kernel-authored fixture, so
the proof does not claim authentication or focus policy. Canticle syntax, a
parser, formatter, canonical AST, and effect-free round-trip vectors remain
separate proposed language work; the real shell still waits for an isolated
user-space runtime and production session host around the bounded router proof.

## Evidence pointers

- [`README.md`](../../README.md) — current supported build and boot workflow
- [`docs/roadmap.md`](../../docs/roadmap.md) — capability gates
- [`docs/architecture/boot.md`](../../docs/architecture/boot.md) — implemented Threshold path
- [`docs/architecture/kernel.md`](../../docs/architecture/kernel.md) — implemented fault, fixed isolation, memory, and interrupt/input paths
- [`docs/adr/0011-prove-the-first-circle-with-a-fixed-x86-64-prototype.md`](../../docs/adr/0011-prove-the-first-circle-with-a-fixed-x86-64-prototype.md) — accepted fixed isolation proof
- [`notebook/Development/2026-09-09 First Circle Log.md`](../Development/2026-09-09%20First%20Circle%20Log.md) — implementation and evidence trail
- [`docs/adr/0012-prove-bounded-bootstrap-memory-ownership.md`](../../docs/adr/0012-prove-bounded-bootstrap-memory-ownership.md) — accepted bounded frame and mapping ownership proof
- [`notebook/Development/2026-09-09 Memory Ownership Log.md`](../Development/2026-09-09%20Memory%20Ownership%20Log.md) — recovery, implementation review, and acceptance evidence
- [`docs/adr/0013-prove-bounded-interrupt-time-and-input-delivery.md`](../../docs/adr/0013-prove-bounded-interrupt-time-and-input-delivery.md) — accepted returning IRQ, monotonic timebase, and private physical-input proof
- [`notebook/Development/2026-09-09 Interrupt Time and Input Log.md`](../Development/2026-09-09%20Interrupt%20Time%20and%20Input%20Log.md) — implementation, human/AI authority split, and acceptance evidence
- [`docs/adr/0014-prove-fixed-attributable-sigil-gated-ipc.md`](../../docs/adr/0014-prove-fixed-attributable-sigil-gated-ipc.md) — accepted fixed one-task-circle, local-sigil, and copied-IPC proof
- [`notebook/Development/2026-09-09 Task Circle IPC and Sigil Log.md`](../Development/2026-09-09%20Task%20Circle%20IPC%20and%20Sigil%20Log.md) — implementation, review, and acceptance evidence for ADR 0014
- [`docs/adr/0015-prove-bounded-preemption-and-user-fault-containment.md`](../../docs/adr/0015-prove-bounded-preemption-and-user-fault-containment.md) — accepted fixed preemption, saved-context, and exact user-fault proof
- [`notebook/Development/2026-09-09 Bounded Scheduling and Fault Containment Log.md`](../Development/2026-09-09%20Bounded%20Scheduling%20and%20Fault%20Containment%20Log.md) — implementation, review, emulator evidence, and claim boundary for ADR 0015
- [`docs/adr/0018-prove-bounded-vessel-supervision-and-restart.md`](../../docs/adr/0018-prove-bounded-vessel-supervision-and-restart.md) — accepted fixed supervision and one-restart proof
- [`notebook/Development/2026-09-09 Bounded Vessel Supervision and Restart Log.md`](../Development/2026-09-09%20Bounded%20Vessel%20Supervision%20and%20Restart%20Log.md) — supervision implementation, evidence, and claim boundary
- [`docs/adr/0019-define-first-supervised-vessel-rite-abi.md`](../../docs/adr/0019-define-first-supervised-vessel-rite-abi.md) — accepted fixed-width rite boundary and feature-only x86-64 proof
- [`notebook/Development/2026-09-13 Supervised Vessel Rite ABI Log.md`](../Development/2026-09-13%20Supervised%20Vessel%20Rite%20ABI%20Log.md) — rite ABI, admission, gate evidence, and claim boundary
- [`docs/adr/0020-compose-a-fixed-supervised-shell-vessel.md`](../../docs/adr/0020-compose-a-fixed-supervised-shell-vessel.md) — accepted fixed scheduler, supervision, and rite composition proof
- [`notebook/Development/2026-09-13 Supervised Shell Vessel Composition Log.md`](../Development/2026-09-13%20Supervised%20Shell%20Vessel%20Composition%20Log.md) — implementation, QEMU evidence, review, and claim boundary
- [`docs/adr/0021-prove-bounded-private-shell-session-ingress.md`](../../docs/adr/0021-prove-bounded-private-shell-session-ingress.md) — accepted host-only private semantic input and lost-wake-safe waiting proof
- [`notebook/Development/2026-09-13 Private Shell Session Ingress Log.md`](../Development/2026-09-13%20Private%20Shell%20Session%20Ingress%20Log.md) — implementation, host evidence, review, and deferred kernel boundary
- [`docs/adr/0022-prove-bounded-native-session-input-and-exact-wake.md`](../../docs/adr/0022-prove-bounded-native-session-input-and-exact-wake.md) — accepted versioned semantic-session reply and exact nonterminal wake proof
- [`notebook/Development/2026-09-13 Native Session Input and Exact Wake Log.md`](../Development/2026-09-13%20Native%20Session%20Input%20and%20Exact%20Wake%20Log.md) — implementation, QEMU evidence, independent review, security boundary, and claim limits
- [`docs/adr/0023-prove-bounded-authenticated-source-session-routing.md`](../../docs/adr/0023-prove-bounded-authenticated-source-session-routing.md) — accepted bounded authenticated-source and focus-routing host proof
- [`notebook/Development/2026-09-19 Authenticated Source Session Routing Log.md`](../Development/2026-09-19%20Authenticated%20Source%20Session%20Routing%20Log.md) — implementation, security review, host evidence, regression evidence, and claim limits
- [`docs/adr/0024-prove-bounded-user-space-display-presentation.md`](../../docs/adr/0024-prove-bounded-user-space-display-presentation.md) — accepted bounded ring-3 display-presentation proof
- [`notebook/Development/2026-09-19 User-Space Display Presentation Log.md`](../Development/2026-09-19%20User-Space%20Display%20Presentation%20Log.md) — implementation, visual artifact, QEMU evidence, security review, and claim limits
- [`docs/adr/0025-prove-bounded-canonical-semantic-desktop-scene.md`](../../docs/adr/0025-prove-bounded-canonical-semantic-desktop-scene.md) — accepted host-only canonical semantic-scene proof
- [`notebook/Development/2026-09-19 Canonical Semantic Desktop Scene Log.md`](../Development/2026-09-19%20Canonical%20Semantic%20Desktop%20Scene%20Log.md) — exhaustive state, projection-parity, privacy, review, and acceptance evidence
- [`docs/adr/0026-compose-a-fixed-supervised-semantic-renderer.md`](../../docs/adr/0026-compose-a-fixed-supervised-semantic-renderer.md) — accepted fixed supervised semantic-renderer composition proof
- [`notebook/Development/2026-09-19 Supervised Semantic Renderer Composition Log.md`](../Development/2026-09-19%20Supervised%20Semantic%20Renderer%20Composition%20Log.md) — deterministic build, native lifecycle, pixel oracle, restoration, privacy, and acceptance evidence
- [`docs/adr/0027-prove-bounded-transactional-semantic-surface-publication.md`](../../docs/adr/0027-prove-bounded-transactional-semantic-surface-publication.md) — accepted host-only transactional semantic-surface publication proof
- [`notebook/Development/2026-09-19 Transactional Semantic Surface Publication Log.md`](../Development/2026-09-19%20Transactional%20Semantic%20Surface%20Publication%20Log.md) — proposal, host implementation, ownership/privacy review, and acceptance evidence
- [`docs/adr/0028-prove-bounded-native-semantic-surface-transport.md`](../../docs/adr/0028-prove-bounded-native-semantic-surface-transport.md) — accepted fixed copied native semantic-surface transport proof
- [`notebook/Development/2026-09-19 Native Semantic Surface Transport Log.md`](../Development/2026-09-19%20Native%20Semantic%20Surface%20Transport%20Log.md) — explicit wire, copied endpoint, QEMU lifecycle, privacy, fault-injection, and acceptance evidence
- [`docs/adr/0029-prove-bounded-native-semantic-render-and-present-composition.md`](../../docs/adr/0029-prove-bounded-native-semantic-render-and-present-composition.md) — accepted bounded native semantic render-and-present composition
- [`notebook/Development/2026-09-20 Native Semantic Presentation Composition Log.md`](../Development/2026-09-20%20Native%20Semantic%20Presentation%20Composition%20Log.md) — retained transaction, native renderer, private stage, pixel oracle, publication, and acceptance evidence
- [`docs/threat-model.md`](../../docs/threat-model.md) — current security gaps and required invariants
