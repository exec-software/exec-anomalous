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

Linux is the initial research target. Windows and macOS proceed independently,
and macOS work has an explicit legal-feasibility gate. No veil is allowed to
expand the kernel into a monolithic collection of foreign policy.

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
focus/input/action policy, a compositor, display manager, and a normal-image
desktop service remain open.

## Observability

The diagnostic contract begins in Threshold; machine-readable structured events
currently begin at Rust kernel entry. Trace identity will cross invocations and
vessel IPC. The oracle eventually assembles service graphs, metrics, logs,
symbolized crashes, capability history, and replay inputs. Debuggability is part
of each platform contract, not an optional build mode.

ADR 0021 also defines a content-free observation shape for its host proof, but
that shape authorizes no emission, transport, or retention. Event cadence,
volume, and timestamps added outside the proof can still disclose activity.
