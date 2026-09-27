# Architecture overview

## Status

This document records the intended architecture. The milestone-0 boot path and
a bounded ring-0 bootstrap command environment are operational. The kernel owns
an x86-64 GDT, TSS, exception IDT, and fatal diagnostic path, and accepted
feature proofs now cover one fixed ring-3 boundary, bounded bootstrap memory
ownership, and BSP-only returning legacy-PC interrupts, monotonic time, and
private physical input. These remain narrow mechanisms rather than a general
process or platform model. The bootstrap shell is a temporary development aid,
not the proposed Canticle runtime. The control-plane ABI and development tooling
are early scaffolding; the higher-level components below remain designs unless a
linked current-status document says otherwise.

The preceding kernel increment is proposed
[ADR 0039](../adr/0039-prove-bounded-sustained-native-dispatch.md): a separate
bounded proof of 64 real PIT switches, one exact task-local fault, and 16 timer
ticks with one runnable survivor. All 23 validation targets passed, including
TCG/KVM dispatcher proofs and retained desktop regressions. An isolated
VirtualBox attempt was blocked by host KVM ownership of AMD-V and cleaned up.
The [execution-readiness audit](execution-readiness.md) distinguishes the
implemented experimental rite prefixes from the unimplemented native Reliquary
format and open canonical invocation encoding. A versioned native launch
contract and execution framing precede a separate Linux ELF adapter and syscall
personality; macOS follows through an independent Mach-O/Darwin veil. This
proof does not complete the remaining kernel execution prerequisites.

Proposed [ADR 0041](../adr/0041-plan-bounded-user-mappings-and-physical-access.md)
adds the next memory prerequisite: inert bounded user-mapping plans and checked
physical/high-half virtual window geometry. The planner checks exact permissions,
exclusions, and separate data/table budgets before returning immutable metadata.
It does not allocate frames, change the live mapper, or activate low user
addresses. All 19 new tests, focused freestanding checks, and 23 regression
targets passed. Normal, dispatcher, and workspace images remain byte-identical
to the preceding checkpoint.

Proposed [ADR 0042](../adr/0042-prove-inactive-owned-user-mapping-construction.md)
now constructs inactive user trees from those plans with actual table and data
leases. A temporary, fully checked supervisor RW+NX high alias supplies physical
access under the still-selected bootstrap root. Construction and cleanup failures
retain an inspectable owner; teardown clears the complete table arena before
withdrawing data bindings. Focused tests and all 24 regression targets passed,
including two-size memory proofs under TCG and KVM. This establishes owned inactive
construction; its user-only roots remain ineligible for activation.

Proposed [ADR 0043](../adr/0043-prove-resident-mapping-activation.md) adds an
explicit supervisor residency profile and a separate activation owner. Two
mixed roots preserve RX kernel text, read-only NX constants, writable NX data
and stacks, plus the retained high physical alias. A feature-local CPL0 proof
selects A, B, A, then bootstrap, checks independent user data and exact hardware
faults, and reclaims every lease. A permanent layout, general fault recovery,
and global W^X remain open. This phase is CPL0-only. See the
[activation log](../../notebook/Development/2026-09-26%20Resident%20Mapping%20Activation%20Log.md)
for validation evidence: all 24 regression targets passed, with the two-size
memory proof under TCG and KVM and matching normal/dispatcher/workspace images
at that checkpoint.

Proposed [ADR 0044](../adr/0044-prove-owned-low-address-user-execution.md) adds
two actual GPR-only user tasks over separate owned low-address roots, with real
task/circle identities, initialized-code admission, and guarded stack bounds.
Four exact private reports resume from noninitial stack pointers. B's exact
supervisor-read fault terminates B; A then continues and exits. Bootstrap, TS,
TSS selection, continuations, and all 28 owned frames/eight leases are restored.
The shared exception snapshot now reads the complete hardware RSP/SS tail for
CPL0, CPL3, and IST frames. All 24 validation targets passed, including the
96-MiB/320-MiB memory proofs and dispatcher/workspace proofs under TCG and KVM.
All 240 frozen source/configuration files remained unchanged. The
[user execution log](../../notebook/Development/2026-09-27%20Owned%20User%20Execution%20Log.md)
records final evidence and the changed runtime-image hashes from the shared
snapshot correction. The private handshake is not a syscall ABI, and this proof
adds no general loader, asynchronous dispatch for these roots, or production
user-copy.

[ADR 0021](../adr/0021-prove-bounded-private-shell-session-ingress.md)
separately accepts an allocation-free, unsafe-free `no_std` host proof of
bounded semantic ingress, private queueing, and lost-wake-safe session waiting
above the kernel boundary. It is not linked into the kernel or
`anomalous-abi`, and it adds no native input reply or scheduler wake path. Its
origin labels are host-stamped attribution only: a trusted router must choose
them after establishing route policy, and they authenticate and authorize
nothing by themselves. The embedding host must exclusively reserve each
session-slot lineage and explicitly close the session, deliver any terminal
notice, and obtain its exact acknowledgement before destroying the owner. The
proof supplies no deployed router or session host, authentication, focus,
secure attention, secret entry, history, parser, evaluator, Canticle runtime,
or stable ABI.

[ADR 0022](../adr/0022-prove-bounded-native-session-input-and-exact-wake.md)
separately accepts one removable x86-64 nonempty semantic-reply and exact-wake
mechanism proof. It is not a production or normal-image input path.
[ADR 0023](../adr/0023-prove-bounded-authenticated-source-session-routing.md)
accepts a host-only router proof that consumes an external authentication
assertion and enforces exact source/focus retirement; it does not authenticate
credentials, decide focus policy, or define a deployed session service.
[ADR 0024](../adr/0024-prove-bounded-user-space-display-presentation.md)
accepts one removable ring-3 presentation proof beneath a semantic desktop.
[ADR 0025](../adr/0025-prove-bounded-canonical-semantic-desktop-scene.md)
accepts the separate host-only canonical-scene proof above it.
[ADR 0026](../adr/0026-compose-a-fixed-supervised-semantic-renderer.md)
accepts one removable composition proof with a host-derived redacted capsule,
a supervised ring-3 renderer, per-generation full-frame staging, and
publication only after a successful replacement. It defines no live scene
service, compositor, window protocol, input/action path, or normal-image
desktop.
[ADR 0027](../adr/0027-prove-bounded-transactional-semantic-surface-publication.md)
accepts a separate host-only transactional surface service above ADR 0025. It
keeps exactly one committed semantic revision and at most one private successor,
returns the complete candidate under strict backpressure, binds renderer work to
move-only fresh owners, permits one pre-attestation renderer replacement, and
publishes the successor's human, accessibility, and machine semantics together
only after an exact trusted-host presentation receipt. That receipt is an
assertion at the host boundary, not evidence that a renderer produced correct
pixels or that scanout completed. ADR 0027 defines no native live transport,
task or surface grant, compositor, window or input protocol, native presentation
evidence bound to a live semantic transaction, stable ABI, or normal-image
desktop service.
[ADR 0028](../adr/0028-prove-bounded-native-semantic-surface-transport.md)
accepts the next removable native boundary: one versioned 528-byte semantic-
surface body copied through one kernel-owned slot between separate fixed ring-3
source and consumer tasks. Their grants are disjoint (`semantic_surface_submit`
and `semantic_surface_read`), the kernel structurally validates and
transactionally copies the body, and the consumer independently checks the
complete fixed profile. A source may retire before delivery because the slot
owns its copied body; every rejection and fallible copy leaves ownership
unchanged, and terminal teardown restores and clears the exact feature state.
The closed-world evidence is redacted and content-free. This proves neither
rendering, presentation, scanout, nor semantic publication.
[ADR 0029](../adr/0029-prove-bounded-native-semantic-render-and-present-composition.md)
accepts the separate bounded composition proof. The exact candidate retained
by a live ADR 0027 host transaction crosses ADR 0028's copied transport into a
separately linked ring-3 renderer, fills one kernel-owned private stage, and is
acknowledged only after complete delivery, 768 ordered rows, and exact
successful exit. Native teardown precedes one preflighted framebuffer copy;
kernel readback, an independent host pixel oracle, and strict transcript
verification precede the retained host owners' exact publication to revision
2 and sequence 2.

That conformance bridge proves only one successful attempt. Its initial
framebuffer is a declared mutation baseline rather than a claimed rendering of
revision 1, and host failure after framebuffer mutation but before semantic
publication remains an explicit crash gap. It provides no native retry,
scanout proof, compositor, stable ABI, window service, or normal-image desktop.

```mermaid
flowchart TB
    person["Human surfaces"] --> control["Objects · rites · invocations"]
    machine["AI · exec-hag · automation"] --> control
    control --> policy["Identity · policy · sigils"]
    policy --> vessels["Supervised vessels"]
    vessels --> familiars["Device familiars"]
    vessels --> covenant["Covenant · Reliquary"]
    vessels --> veils["Compatibility veils"]
    vessels <--> kernel["Capability-oriented kernel"]
    kernel --> hardware["CPU · memory · devices · accelerators"]
    oracle["Oracle"] -. traces and postmortems .-> control
    oracle -. telemetry .-> vessels
    oracle -. kernel diagnostics .-> kernel
```

## Shape of the system

[ADR 0030](../adr/0030-prove-bounded-presentation-recovery-coordination.md)
proposes a separate host recovery prerequisite in `anomalous-desktop-recovery`: retain the
actual surface transaction, make semantic views unavailable before an external
frame copy, and keep them unavailable until copy confirmation, semantic
publication and final acknowledgement agree. One fresh presenter can redraw
the retained redacted successor after interruption. This tests recovery while
the coordinator survives; it does not deploy native acknowledgement or recover
the loss of the canonical service process.

Anomalous is planned as a capability-oriented hybrid microkernel. The kernel
keeps mechanisms that require supervisor privilege:

- address spaces, memory protection, and low-level allocation;
- threads, scheduling, interrupts, and time;
- sigil validation and delegation primitives;
- bounded IPC and shared-memory setup;
- the minimum hardware bootstrap; and
- telemetry required to diagnose kernel failure.

Most policy and complexity belongs in restartable user-space vessels:

- device familiars;
- filesystems and storage;
- networking;
- identity and policy;
- Covenant and Reliquary validation;
- the compositor and semantic shell;
- the oracle observability system; and
- Linux, Windows, and macOS compatibility veils.

The boundary is pragmatic rather than doctrinaire. A mechanism moves into the
kernel only when measurements and invariants show that privilege or latency
requires it.

The implemented x86-64 descriptor, exception, fixed-circle, bootstrap-memory,
and interrupt/input contracts are recorded in the
[kernel foundation architecture](kernel.md).

## Shared semantic control plane

The control plane models discoverable objects and typed rites. A client submits
an invocation containing principal identity, trace identity, requested rite,
arguments, behavior flags, and a required sigil. The system returns a typed
plan or result and emits attributable events.

The desired sequence for a mutating operation is:

1. discover the rite and its schema;
2. submit an invocation for preview;
3. evaluate policy and required sigils;
4. expose effects, costs, uncertainty, and reversibility;
5. commit with an idempotency identity;
6. stream progress and permit cancellation where meaningful;
7. return a typed result; and
8. record audit and compensation information.

The graphical shell, command environment, and exec-hag are clients of this same
model. None receives an implicit authorization bypass.

## Open device control

Familiars publish versioned device objects and rites through the same semantic
control plane. Local UI, automation, and authorized remote clients should see
one discoverable model for device state and operations, including units,
constraints, latency, locality, failure modes, and required sigils. Transport
adapters may cross machines, but identity, policy, schema negotiation, and audit
meaning cannot disappear at that boundary.

The protocols and schemas of the open-source core are intended to remain open
and implementable independently. Hardware-specific or enterprise integrations
can extend them without creating a privileged private control plane.

## AI execution data plane

exec-hag is the intended semantic API for AI work, not a replacement for kernel
mechanisms. Efficient accelerator access will be built from explicit primitives:
memory placement and pinning, bounded zero-copy sharing, asynchronous work
queues, scheduling and accounting, interruption, IOMMU-confined DMA, and
accelerator familiars. Model weights, kernels, provenance, and context can be
described by Reliquary artifacts and governed by sigils.

This separation keeps high-level agent and model semantics evolvable while the
kernel exposes small, measurable primitives. “Bare metal” means avoiding
unnecessary copies and translation layers; it never means bypassing isolation,
policy, attribution, or recovery.

## Protection and identity

A circle is the unit of memory and authority isolation. Sigils should be narrow,
delegable with attenuation, revocable where practical, and visible in the
service graph. Identity answers who initiated work; a sigil answers what the
holder may do. These must never be conflated.

Proposed [ADR 0040](../adr/0040-separate-entity-identity-authentication-and-authority.md)
develops this separation into a passwordless entity model for humans, agents,
and services. Authenticators establish control of an entity; separately granted
sigils authorize operations. Future biometrics verify the user locally before
a protected authenticator uses its key. Administrative and recovery operations
use scoped authority rather than a universal administrator identity. The
[identity and authority design](identity-and-authority.md) records enrollment,
delegation, revocation, recovery, and privacy boundaries. End-to-end
authentication and biometric integration are not implemented.

## Native artifacts

Reliquary is the versioned, chunked native executable and package artifact
format. It keeps execution entry records and payloads beside governed semantic
metadata, provenance, signatures, requested sigils, resource intent, and debug
information. The first revision may embed conventional machine code while the
native execution model evolves. The kernel consumes only a small validated
launch description; rich parsing and policy live in dedicated vessels.

## Package and environment state

Covenant resolves desired state into an immutable content-addressed graph. A
transaction is previewed, fetched, verified, staged, and atomically activated.
System generations support rollback without treating mutable user data as part
of a package snapshot.

## Compatibility

Each foreign platform lives behind a veil with an explicit compatibility tier:

- source or SDK portability;
- binary ABI or syscall personality;
- API translation;
- isolated virtual machine with semantic UI integration; or
- remote execution.

Linux is the initial TRI-ABI research target. Windows and macOS proceed
independently, and macOS work has an explicit legal-feasibility gate. macOS uses
Darwin/XNU with Mach and BSD components, as described in
[Apple's XNU source](https://github.com/apple-oss-distributions/xnu); Linux is not
its kernel base. No veil is allowed to expand the kernel into a monolithic
collection of foreign policy. Native surface composition is a reusable graphics
foundation, while executable loading, syscall/runtime behavior, and each
foreign display protocol remain separate compatibility work.

## Human interface

The shell renders semantic objects and rites. Neumorphic depth is conveyed
through design tokens and components, while contrast, focus, labels, shape, and
the accessibility tree carry state independently of shadow or motion.

[Canticle](canticle.md) is the proposed typed command language for the eventual
unprivileged shell vessel and direct machine AST clients. The current
five-command bootstrap interpreter has no authority model and does not implement
that language.

ADR 0021's removable host model gives later shell work a bounded semantic-action
and exact wait/acknowledgement contract. ADR 0022 proves only the corresponding
fixed native mechanism. Focus policy, production authenticated-source routing,
parsing, evaluation, and real human or machine authentication remain open;
ADR 0023 accepts only the local host routing boundary. ADR 0025 accepts one
host-only exact eight-node scene whose human render/accessibility and machine
projections share a committed revision, labels or redaction, focus, state, and
action identity. ADR 0026 now composes that revision into one separately linked
ring-3 renderer, discards a faulted private half-frame through bounded
supervision, and publishes only the complete successful replacement. ADR 0027
adds the distinct host-only transaction boundary: one private pending revision,
strict owner-returning backpressure, one fresh renderer retry, and atomic paired
semantic publication after a trusted-host presentation assertion. The local
snapshot is neither a wire format nor native presentation evidence, and the
trusted assertion does not verify the renderer, pixels, or scanout. A copied and
versioned native transport now proves one separate source-to-consumer delivery
with disjoint task grants, a kernel-owned copied slot, independent consumer
validation, source retirement before delivery, exact cleanup, and redacted
closed-world evidence. ADR 0029 composes the exact live ordinal-61 successor
through that transport, an isolated renderer, complete staging and teardown,
one framebuffer commit, independent pixel verification, and finally the
retained host transaction's paired semantic publication. This remains a
feature-only successful conformance run, not a native service: cross-process
presentation authority, crash-gap closure, renderer retry, window lifecycle,
general focus/input/action policy, a production compositor, display manager,
and a normal-image desktop service remain open. ADR 0032 starts a separate
bounded native workspace increment rather than generalizing these fixtures.

Proposed [ADR 0031](../adr/0031-add-an-interactive-bootstrap-desktop-development-image.md)
adds a separate, removable interactive development image. It renders the exact
public scene through the isolated native renderer before external interrupts
are initialized, then retains that public frame while Enter opens the existing
bootstrap shell. A development-only `desktop` command returns to the cached
launcher. This temporary kernel-hosted interaction loop does not deploy the
canonical service, publish a host semantic transaction, or establish general
focus, window, or accessibility-service policy.

Proposed [ADR 0032](../adr/0032-start-a-native-window-workspace-and-compositor-service.md)
adds a separate opt-in `workspace_dev` path with one persistent ring-3 desktop
owner. `anomalous-desktop-workspace` owns four public demo window slots, two
workspaces, four local client endpoints, and revisioned layout, focus, window
lifecycle, and configuration. `anomalous-desktop-compositor` derives complete
RGB8 rows from the same immutable view used by local machine and accessibility
observations. The keyboard and pointer adapters submit explicit typed commands through a
local human endpoint; a separately authorized local machine endpoint has the
same command vocabulary and grant checks. These local owners authenticate no
external process or remote agent.

The separately linked vessel contains RX code and private RW+NX data and stack.
The kernel supplies copied physical input, bounded interrupt waiting, a private
full-frame stage, complete-frame readback acknowledgement, and termination.
Desktop policy and composition remain in user space. Initial state is
unpublished; presentation gates observations and actions until the exact
candidate frame is acknowledged and its canonical revision publishes. A fault,
watchdog termination, or orderly exit withdraws the service and returns to the
bootstrap shell after resource reclamation. This first failure policy discards
workspace state. It does not implement ADR 0030's surviving-coordinator recovery.

The public demos establish a development boundary, not application isolation,
private surfaces, a cross-process agent API, or production scheduling. Text
input, persistence, application admission, semantic IPC, service recovery, and
GPU composition require further boundaries and evidence. Native smoke has
verified 21 complete frames and contained fault, watchdog, malformed-state,
and orderly-exit fallback. The full 20-target validation matrix passed;
measured results are recorded in the
[workspace development log](../../notebook/Development/2026-09-26%20Native%20Workspace%20Development%20Log.md).

Proposed [ADR 0033](../adr/0033-build-the-first-native-themes-and-pointer-window-shell.md)
adds the first official Light/Dark themes, a task panel, and native pointer
window controls. A separate allocation-free theme catalog resolves independently
selected colors, metrics, bitmap text size, cursor, and static depth. Validation
rejects insufficient contrast or geometry that strands existing windows before
publication. Login and audio component roles are explicitly unsupported; no
external asset loader or executable theme extension is admitted.

The compositor owns the shared painted and hit-tested decoration rectangles.
The user-space pointer adapter turns copied relative deltas and button state
into at most four canonical commands in one transaction. Capture is tied to an
exact window incarnation and expected revision, and cancels on release, loss,
keyboard actions, or invalidated targets. The opt-in kernel backend demultiplexes
keyboard and AUX bytes, bounds packet/loss queues, owns IRQ12/cascade lifecycle,
and exports no window policy. On withdrawal, the shell can start a fresh vessel
with `desktop`; each entry has a fresh pointer source generation. This is a
resource-restoring development round trip, not preservation after owner loss.

Proposed [ADR 0034](../adr/0034-build-shared-native-frame-assets-and-canonical-control-states.md)
extends the compiled theme contract with decoration-state colors and bounded
frame style. Anomalous Dark follows the local Antimatter Clay direction;
Anomalous Light interprets its orange/teal roles on warm light surfaces. Original
control vectors have one compiled source shared by native integer sampling and
host SVG export. Generated frame sheets and their internal manifest are design
references, not exact native pixels, a stable external package, or a runtime
SVG/font loader.

The compositor blends bounded static shadows over the destination and shares
rounded window silhouettes with pointer picking. Maximized and tiled frames
stay square and omit floating shadows. Pointer buttons are canonical state;
hover/pressed appearance derives from the published snapshot, and physical
packets submit position, buttons, and action in the same bounded atomic batch.
Independent frame/color overrides must validate together before publication.
The [Clay Frame Assets Log](../../notebook/Development/2026-09-26%20Clay%20Frame%20Assets%20Log.md)
separates current native and host evidence from the earlier accepted proofs.
The frame increment passed all 20 validation targets, including complete native
keyboard/pointer frames and resource-restoring termination. This development
result does not promote the proposed frame contract to a stable external ABI.

Proposed [ADR 0035](../adr/0035-add-a-built-in-appearance-app-with-shared-choice-state.md)
adds the built-in Appearance app to this same owner. Its singleton lifecycle,
sixteen typed choices, selected keyboard option, and resolved settings share
the ordinary canonical view. Opening requires manage and arrange authority;
selecting requires arrange; activation also requires customize. A complete
candidate remains subject to theme/geometry validation and presentation before
publication. Existing component setters and global shortcuts remain available.

The compositor shares bounded option geometry with pointer routing. It offers
explicit choices, keyboard selection/application, disabled incompatible palette
combinations, and a maximize fallback when the controls cannot fit. High
Contrast's effective flatness remains distinct from the retained depth
preference, and motion remains static. This app contains only fixed public
content; it adds no process, authenticated external client, storage, private
text, or stable application protocol. Settings last only for the current owner.

Native policy keeps invalid geometry/theme, capacity exhaustion, and too-small
layouts recoverable without publishing any rejected action. A rejected pointer
batch may publish position/buttons alone after cancelling capture. Source,
authority, transaction, and presentation failures retain the existing
resource-restoring withdrawal path. All 20 validation targets passed, with
21 exact keyboard frames and 337 pointer/Appearance frames across two sessions.
The [Appearance App Log](../../notebook/Development/2026-09-26%20Appearance%20App%20Log.md)
records final evidence independently of earlier full passes. Future console
work requires move-only private text owners and disclosure-aware views; private
text must not be added to this public `Copy` snapshot.

Proposed [ADR 0036](../adr/0036-activate-desktop-controls-on-pointer-release.md)
adds release-to-activate control gestures and canonical armed feedback. Typed
control identities are owned by the workspace; the compositor shares them for
picking and painting. An arm grants no action authority and must be explicitly
continued into each prepared revision. A release acts only on the same valid,
topmost target; keyboard input, chords, source loss, or a competing revision
cancel it. Unmapped keyboard makes and rejected actions still present a visible
arm's cancellation. A fresh pointer source first observes all buttons up.
The existing four-command bound and atomic full-frame publication remain in
force. Immediate window focus, dragging, and resizing are unchanged. Evidence
belongs in the [Desktop Click Lifecycle Log](../../notebook/Development/2026-09-26%20Desktop%20Click%20Lifecycle%20Log.md).

The mouse responsiveness follow-up optimizes this same presentation path. The
compositor directly fills fully opaque spans and skips shape, text, control,
and shadow work outside the current row; antialiased edge arithmetic is
preserved. Private mailbox copies use aligned volatile 64-bit accesses only
within the admitted byte range. The kernel uses aligned 32-bit framebuffer
writes/readback for suitable 32-bit modes, retains the byte path for other
layouts, and clears/verifies the complete owned stage with aligned RAM words
and exact byte edges. Raster output, raw input validation, authority checks,
completed row counts, and stage ownership transitions remain required.

Proposed [ADR 0037](../adr/0037-batch-ready-desktop-pointer-motion.md) adds
`consume_ready` in the user-space pointer adapter. One canonical update can
incorporate at most 16 already-ready continuous same-button packets, each with
its raw generation and sequence validated. Each delta is clamped to the
viewport in order; drag and resize retain their original capture anchor.
Button transitions, loss, keys, and source changes stay separate. At most one
fetched boundary record is preserved untouched, and no polling occurs beyond
the 16-packet cap or after the boundary. Fresh sources and transitions remain
singleton updates. A local adapter copy prevents partial state changes on
error; the native owner withdraws rather than retrying already-read input.

Batching changes the displayed cadence of queued continuous motion without
adding an intentional wait or bypassing gesture semantics. Semantic publication
still follows one canonical transaction and a complete acknowledged 768-row
frame. There is no new ABI, privilege boundary, or stable format. Graphical Linux QEMU defaults to KVM with TCG fallback;
`ANOMALOUS_QEMU_ACCEL=auto|kvm|tcg` controls interactive launches while the
automated proof backend remains unchanged. All 20 validation targets and an
additional complete KVM workspace smoke passed. Both native smoke runs
verified 21 keyboard and 410 pointer/Appearance frames, containment, and full
resource restoration. Native timings and five exact sustained-input frame
comparisons are recorded in the
[Mouse Responsiveness Log](../../notebook/Development/2026-09-26%20Mouse%20Responsiveness%20Log.md).

Proposed [ADR 0038](../adr/0038-add-native-window-content-surfaces.md) adds the
first caller-rendered window content. The portable, unsafe-free
`anomalous-window-surface` crate validates bounded RGB8 layouts, borrows frames
immutably, and provides caller-owned raster drawing. The canonical window
stores only public descriptor/label metadata and a nonwrapping content sequence.
A distinct `present` grant and move-only `surface_owner` bind replacements to a
client generation and exact window incarnation; `prepare_surface` uses the
current revision, one-successor backpressure, and existing complete-frame
acknowledgement. Initial Graphics Lab window/content creation is atomic.

The compositor validates the complete retained binding set before the external
presentation gate and then borrows the same immutable frames throughout all
rows. Nearest-neighbor sampling stays inside the shared `client_viewport`,
preserving z-order, decorations, and the pointer. Graphics Lab draws its two
small buffers once at service startup within the existing trusted workspace
vessel, then switches between retained immutable frames. No independent
producer, shared-memory transport, native rite, or foreign display protocol is
added. The public label, geometry, and content sequence describe this demo;
a general semantic tree and private-content policy remain open. All 20
validation targets and an additional complete KVM workspace smoke passed,
including 23 exact graphics frames in each workspace run. Native timing and an
exact sustained-input capture also passed. Evidence is recorded in the
[Window Content Surfaces Log](../../notebook/Development/2026-09-26%20Window%20Content%20Surfaces%20Log.md).

## Observability

The diagnostic contract begins in Threshold; machine-readable structured events
currently begin at Rust kernel entry. Trace identity will cross invocations and
vessel IPC. The oracle eventually assembles service graphs, metrics, logs,
symbolized crashes, capability history, and replay inputs. Debuggability is part
of each platform contract, not an optional build mode.

ADR 0021 also defines a content-free observation shape for its host proof, but
that shape authorizes no emission, transport, or retention. Event cadence,
volume, and timestamps added outside the proof can still disclose activity.
