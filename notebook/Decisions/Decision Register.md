---
title: "Anomalous — Decision Register"
date: 2026-09-19
tags: [decisions, adr, architecture, shell, display, desktop, vessels, rites, x86-64]
status: active
domain: architecture
---

# Anomalous — Decision Register

This note is an index and working queue. It does not replace the formal ADRs in
[`docs/adr/`](../../docs/adr/). When a question settles a privilege boundary,
stable format, platform abstraction, or accepted direction, record the result
there and link it here.

## Accepted constraints

| ADR | Decision | Consequence for current work |
| --- | --- | --- |
| [0001](../../docs/adr/0001-people-and-machines-are-coequal-clients.md) | People and machines are coequal clients | The shell and AI clients must project the same operations, policy, and results. |
| [0002](../../docs/adr/0002-threshold-owned-modular-boot.md) | Threshold is the owned modular boot path | Kernel work continues without adding GRUB as an architectural dependency. |
| [0003](../../docs/adr/0003-rust-assembly-and-code-style.md) | Rust, contained assembly, K&R, and `snake_case` | New code keeps unsafe and assembly invariants narrow and documented. |
| [0007](../../docs/adr/0007-occult-vocabulary-and-accessible-neumorphism.md) | Precise occult vocabulary and accessible neumorphism | A new shell term is not coined casually; interactive state cannot rely on pixels or depth alone. |
| [0011](../../docs/adr/0011-prove-the-first-circle-with-a-fixed-x86-64-prototype.md) | Prove one fixed test-only circle before generalizing isolation | General circle policy must build on exact ring-3, paging-denial, teardown, and clean-replacement evidence without treating the diagnostic gate as ABI. |
| [0012](../../docs/adr/0012-prove-bounded-bootstrap-memory-ownership.md) | Prove bounded bootstrap frame and address-space ownership | General memory work must preserve complete input, reserved-wins normalization, allocator-bound leases, mapping ownership transfer, non-W+X policy, and verified reclamation without treating this BSP-only manager as a heap or isolation boundary. |
| [0013](../../docs/adr/0013-prove-bounded-interrupt-time-and-input-delivery.md) | Prove bounded returning IRQ, time, and private physical-input delivery | Future platform backends must preserve typed source generations, same-timebase ordering, explicit loss and controlled resynchronization, bounded IRQ work, output-only diagnostics, and the separation between hardware input and authenticated human/AI semantic authority. |
| [0014](../../docs/adr/0014-prove-fixed-attributable-sigil-gated-ipc.md) | Prove fixed attributable sigil-gated IPC | General task, circle, sigil, and IPC work must preserve kernel-derived provenance, task-local authority, copied-message immutability, fail-closed generational records, and destructive cleanup without treating the feature gate or synthetic roles as ABI or authentication. |
| [0015](../../docs/adr/0015-prove-bounded-preemption-and-user-fault-containment.md) | Prove bounded preemption and user-fault containment | Production scheduling must preserve inseparable task/root/context/TSS-stack ownership, exact frame validation, static unexpected-fault diagnostics, peer progress after contained task failure, and successful destructive cleanup without treating the two-tick harness as policy or ABI. |
| [0018](../../docs/adr/0018-prove-bounded-vessel-supervision-and-restart.md) | Prove bounded vessel supervision and restart | Production supervision must preserve kernel-owned observations, exact generational identity, safe kernel-stack replacement checkpoints, destructive withdrawal, restart budgets, and complete cleanup without treating the fixed relationship as a service runtime or stable ABI. |
| [0019](../../docs/adr/0019-define-first-supervised-vessel-rite-abi.md) | Define and prove the first supervised-vessel rite shape | Future native clients use the same fixed-width, task-bound rites on x86-64; IA-32 execution and the 32-bit Win32 ABI terminate in a user-space veil, while the accepted gate remains a removable one-task proof rather than a normal-image syscall ABI. |
| [0020](../../docs/adr/0020-compose-a-fixed-supervised-shell-vessel.md) | Compose a fixed supervised shell vessel | Production shell-vessel work must preserve exact task-bound rite channels across scheduling, destructive restart, terminal supervisor wake, coequal client semantics, privacy-safe evidence, and complete reclamation without treating the fixed projections as Canticle or a stable ABI. |
| [0021](../../docs/adr/0021-prove-bounded-private-shell-session-ingress.md) | Prove bounded private shell-session ingress and waiting | A later session host must preserve bounded semantic actions, private move-only storage, FIFO backpressure, exact generational replacement, and lost-wake-safe waits without treating origin labels as authentication or this host model as a kernel ABI. |
| [0022](../../docs/adr/0022-prove-bounded-native-session-input-and-exact-wake.md) | Prove bounded native session input and exact wake | Native session work must preserve physical/semantic separation, exact pending and wake correlation, copy-before-consume, reply-header-last publication, route-close clearing, privacy-safe evidence, and feature exclusion without treating origin as authentication or this provisional rite as stable ABI. |
| [0023](../../docs/adr/0023-prove-bounded-authenticated-source-session-routing.md) | Prove bounded authenticated-source session routing | A later session host must preserve controller-only admission/revocation, private router incarnation, exact source/focus/route binding, fixed human A-to-B and machine-B topology, returned private ownership, and coordinated shared-B retirement without treating the host assertion as credential authentication or local attribution as native transport. |
| [0024](../../docs/adr/0024-prove-bounded-user-space-display-presentation.md) | Prove bounded user-space display presentation | A later compositor must preserve kernel-exclusive framebuffer ownership, copy-once exact patch validation, failure-atomic rejection, task-bound display authority, privacy-safe evidence, and feature exclusion without treating pixels as semantic desktop state or the provisional RGB8 body as a stable graphics ABI. |
| [0025](../../docs/adr/0025-prove-bounded-canonical-semantic-desktop-scene.md) | Prove a bounded canonical semantic desktop scene | A later renderer and desktop service must preserve atomic privately branded revisions, exact accessible/machine projection parity, explicit label disclosure, non-authoritative action/focus references, fixed resource budgets, and failure-atomic ownership without treating the host fixture as a general scene graph or runtime. |
| [0026](../../docs/adr/0026-compose-a-fixed-supervised-semantic-renderer.md) | Compose a fixed supervised semantic renderer | Later compositor and desktop work must preserve redacted deterministic scene derivation, bounded RX renderer images, kernel-exclusive staging and presentation, exact fault withdrawal, fresh supervised replacement, terminal completion, whole-frame publication, privacy-safe evidence, successful-path complete reclamation, and failed-clear quarantine without reuse or false success, without treating this fixed proof as a window server or live scene service. |

## Proposed directions, not yet accepted

ADRs [0004](../../docs/adr/0004-capability-oriented-hybrid-kernel.md),
[0005](../../docs/adr/0005-shared-semantic-control-plane.md),
[0006](../../docs/adr/0006-reliquary-and-covenant.md),
[0008](../../docs/adr/0008-isolate-foreign-platform-compatibility.md),
[0009](../../docs/adr/0009-separate-ai-semantics-from-hardware-mechanisms.md),
[0010](../../docs/adr/0010-canticle-secure-semantic-command-language.md),
[0016](../../docs/adr/0016-adopt-ny-as-anomalous-implementation-language.md), and
[0017](../../docs/adr/0017-eidolon-lossless-framebuffer-traces.md)
remain proposed. Experiments may explore them, but notes must not report them
as implemented or irreversible commitments.

## Open decisions for the shell path

| Question | Why it matters | Evidence needed | Status |
| --- | --- | --- | --- |
| Where does the first interactive evaluator execute? | Running it in ring 0 is fast for bring-up but has no meaningful containment. | Keep the implemented five-command harness bounded; prove circles and vessel launch before a real evaluator. | proposed in ADR 0010 |
| What is the canonical representation of a command? | Human syntax and machine requests must not acquire divergent semantics. | Prototype text-to-AST-to-invocation round trips and direct structured invocations. | proposed canonical AST in ADR 0010 |
| What is the minimum first circle proof? | A cosmetic ring-3 transition would not establish memory isolation or supervised failure. | Test exact supervisor-read and NX denials, clearing, and a clean third generation without defining general process machinery. | accepted and demonstrated in ADR 0011 |
| What is the minimum trustworthy allocation input? | Raw firmware ranges can overlap, wrap, truncate, and cover live kernel or device memory. | Require a complete handoff, normalize conservatively, reserve occupied extents, and grant only allocator- and generation-tracked whole frames. | accepted and demonstrated in ADR 0012 |
| What is the minimum trustworthy external-input proof? | Returning interrupts, device bytes, time, layout, and semantic authority become dangerous if collapsed into one path. | Prove bounded PIC/PIT/8042 delivery, exact loss, IRQ1 containment, bounded device reinitialization with fresh source generation, private physical records, separate layout, final masking, and no AI or serial-input bypass. | accepted and demonstrated in ADR 0013 |
| What is the minimum trustworthy task-to-kernel IPC proof? | A host-only model cannot prove that ring-3 registers or memory fail to forge provenance or authority. | Bind fixed task/circle/sigil/IPC tables to allocator-owned one-shot ring-3 tasks, task-local bindings, copied FIFO messages, destructive replacement, and exact cleanup without claiming scheduling or stable ABI. | accepted and demonstrated in ADR 0014 |
| What is the minimum trustworthy scheduling proof? | Cooperative one-shot tasks cannot show that real preemption, multiple saved contexts, and task-local failure compose safely. | Use exactly two one-task circles, real PIT preemption, distinct allocator-owned privilege stacks, one exact contained user `#UD`, peer continuation, strict teardown, and no general scheduling claim. | accepted and demonstrated in ADR 0015 |
| What is the minimum trustworthy supervision proof? | A faulted task cannot simply be reset without preserving stale state or erasing its active stack. | Preserve one supervisor, consume one exact kernel observation, replace one vessel generation at a safe kernel-stack checkpoint, and prove clean completion and teardown. | accepted and demonstrated in ADR 0018 |
| What is the minimum native rite-gate proof? | A host-only prefix cannot show that ring-3 state fails to forge task identity or rights, or that terminal exit avoids returning to dead state. | Use one fixed x86-64 shell-task fixture and mailbox for exact rejection, commit, would-block, terminal-return, privacy, and teardown evidence without claiming a stable syscall ABI. | accepted and demonstrated in ADR 0019 |
| What is the minimum shell-vessel composition proof? | Separate scheduler, supervision, and rite images cannot show that preemption, destructive restart, channel lifetime, coequal projections, and terminal supervisor wake compose. | Run two exact shell-vessel incarnations around one real PIT and contained fault; require fresh rite sequence, equal human/machine console semantics, no return to the exited replacement, strict privacy, and complete reclamation. | accepted and demonstrated in ADR 0020 |
| What is the minimum private session-input and wait contract? | A global key stream, ambient history, or check-then-sleep wait would leak input or lose/wrongly replay delivery across sessions. | Host-test bounded semantic actions, private move-only storage, explicit submit, FIFO backpressure, exact session/consumer/route-bound waits, close/restart invalidation, and content-free observations. | accepted and demonstrated in ADR 0021; the native bridge is accepted in ADR 0022 and authenticated-source routing is accepted in ADR 0023 |
| What is the minimum native session-input and exact-wake proof? | Reusing physical input, consuming before user copy, retaining a rite guard across scheduling, or waking by task alone would collapse authority domains or lose/misroute private input. | Add a distinct versioned semantic-session rite, owned pending correlation, copy-before-consume reply, exact task-local readiness, FIFO-tail wake, route-closure interruption, strict privacy, and normal-image exclusion. | accepted and demonstrated in ADR 0022; authenticated-source routing remains separate and is accepted in ADR 0023 |
| What is the minimum authenticated-source routing proof? | An origin label, principal number, copied source identity, or stale prepared action must not select authority or cross revocation and focus changes. | Host-test two exact routes and two source slots, one human A-to-B focus transfer, one machine-explicit B binding, move-only authority, exact per-source sequencing, and close-before-transfer queue clearing without claiming credential authentication. | accepted and demonstrated in ADR 0023 |
| What is the minimum user-space display-presentation proof? | Mapping the raw framebuffer, trusting caller geometry, or treating pixels as machine state would collapse device ownership, memory safety, privacy, and semantic authority. | Give one ring-3 task only display-update and exit rights; copy and validate exact bounded RGB8 patches; prove full-aperture failure atomicity, exact pixels, terminal teardown, and normal-image exclusion. | accepted and demonstrated in ADR 0024; bounded semantic-renderer composition is accepted in ADR 0026, while a compositor remains open |
| What is the first canonical desktop scene contract? | Separate human pixels and machine APIs would drift in state, focus, actions, privacy, and accessibility. | Commit one bounded revision and deterministically derive both an accessible render plan and a machine-readable projection with identical action identities and explicit disclosure policy. | accepted and demonstrated in ADR 0025; bounded supervised native rendering is accepted in ADR 0026, while a live scene service remains open |
| What is the minimum supervised semantic-renderer composition? | Per-row display atomicity would expose a mixed frame after a renderer fault, while moving scene authority into ring 0 would enlarge the trusted boundary. | Generate a stripped capsule from the actual paired scene projection, render it in a fixed separately linked ring-3 image, stage one complete frame per generation, discard the faulted half-frame, and publish only after the successful replacement exits. | accepted and demonstrated in ADR 0026; a compositor, window server, and live scene service remain open |
| Are pipelines byte streams, typed values, or both? | This determines composition, compatibility, errors, and injection risk. | Exercise realistic administration, text, data, and foreign-command tasks. | open |
| How are effects and required sigils declared? | Ambient authority would violate the intended security model. | Define previewable effect sets and test denial, attenuation, cancellation, and audit behavior. | open |
| Which language constructs are pure? | Evaluation must be understandable before state-changing work begins. | Separate parsing, expansion, planning, authorization, and execution in a prototype. | open |
| How are secrets and governed context represented? | History, diagnostics, interpolation, and AI context can leak private data. | Threat-model redaction, lifetime, disclosure labels, and non-persistence defaults. | open |
| What is the shell called? | A platform term creates a durable abstraction and vocabulary burden. | Evaluate **Canticle** alongside its proposed semantic boundary and conformance evidence. | proposed in ADR 0010 |

## Decision capture rule

For every candidate, record context, alternatives, predicted consequences, a
reversal plan, and the evidence that would disprove it. Use the
[Decision Note template](../Templates/Decision%20Note.md) while exploring; then
promote platform-level decisions to a numbered ADR.
