---
title: "Anomalous — Project Notebook"
date: 2026-09-20
tags: [index, anomalous, operating-system, rust, display, desktop]
status: active
domain: operating-system
---

# Anomalous — Project Notebook

This is the working memory for Anomalous. It records what happened, what was
observed, what remains uncertain, and why the next experiment is worth doing.
Formal specifications and architecture decisions remain in [`docs/`](../docs/);
the notebook may contain incomplete ideas and must label them accordingly.

## Start here

| Note | Purpose |
| --- | --- |
| [Current State](Overview/Current%20State.md) | Verified capabilities, known gaps, and the immediate foundation target |
| [Decision Register](Decisions/Decision%20Register.md) | Accepted constraints and decisions that are still open |
| [Foundation Log](Development/2026-09-08%20Foundation%20Log.md) | Chronological record of the seed milestone and current direction |
| [Bootstrap Shell Log](Development/2026-09-08%20Bootstrap%20Shell%20Log.md) | Implementation and VM evidence for the first interactive vertical slice |
| [Diagnostic Fault Spine Log](Development/2026-09-08%20Diagnostic%20Fault%20Spine%20Log.md) | GDT, TSS, exception-path, QEMU, and VirtualBox evidence |
| [First Circle Log](Development/2026-09-09%20First%20Circle%20Log.md) | QEMU, VirtualBox, teardown, exclusion, and acceptance evidence for the fixed ring-3 experiment |
| [Memory Ownership Log](Development/2026-09-09%20Memory%20Ownership%20Log.md) | Recovery, authority review, QEMU/VirtualBox evidence, and acceptance of bounded frame/mapping ownership |
| [Interrupt, Time, and Input Log](Development/2026-09-09%20Interrupt%20Time%20and%20Input%20Log.md) | Implementation, QEMU/VirtualBox evidence, and acceptance of returning IRQs, monotonic ticks, and private physical input |
| [Task, Circle, IPC, and Sigil Log](Development/2026-09-09%20Task%20Circle%20IPC%20and%20Sigil%20Log.md) | Implementation, review, QEMU/VirtualBox evidence, and acceptance of the fixed ring-3 authority and copied-message proof |
| [Bounded Scheduling and Fault Containment Log](Development/2026-09-09%20Bounded%20Scheduling%20and%20Fault%20Containment%20Log.md) | Implementation, review, QEMU/VirtualBox evidence, and acceptance of fixed two-task preemption and user-fault containment |
| [Eidolon and Ny Integration Log](Development/2026-09-09%20Eidolon%20and%20Ny%20Integration%20Log.md) | Ny SDK, codec-oracle, interpreted NIL, and cross-route integration evidence |
| [Bounded Vessel Supervision and Restart Log](Development/2026-09-09%20Bounded%20Vessel%20Supervision%20and%20Restart%20Log.md) | Accepted blocked-task, supervision-observation, safe checkpoint, and destructive replacement proof |
| [Supervised Vessel Rite ABI Log](Development/2026-09-13%20Supervised%20Vessel%20Rite%20ABI%20Log.md) | First shell/display-manager vessel kernel-boundary notes and evidence |
| [Supervised Shell Vessel Composition Log](Development/2026-09-13%20Supervised%20Shell%20Vessel%20Composition%20Log.md) | Accepted fixed composition of scheduling, restart supervision, native rites, and human/machine projections |
| [Private Shell Session Ingress Log](Development/2026-09-13%20Private%20Shell%20Session%20Ingress%20Log.md) | Accepted host-only bounded private semantic input and lost-wake-safe session proof |
| [Native Session Input and Exact Wake Log](Development/2026-09-13%20Native%20Session%20Input%20and%20Exact%20Wake%20Log.md) | Accepted versioned native reply, owned pending read, and exact scheduler-wake proof with QEMU evidence |
| [Authenticated-Source Session Routing Log](Development/2026-09-19%20Authenticated%20Source%20Session%20Routing%20Log.md) | Accepted two-route human-focus and machine-explicit routing proof with private incarnation and per-source sequencing |
| [User-Space Display Presentation Log](Development/2026-09-19%20User-Space%20Display%20Presentation%20Log.md) | Accepted bounded ring-3 RGB presentation path, exact QEMU frame evidence, and interactive review command |
| [Canonical Semantic Desktop Scene Log](Development/2026-09-19%20Canonical%20Semantic%20Desktop%20Scene%20Log.md) | Accepted eight-node canonical scene contract, paired human/machine projections, and exhaustive bounded state proof |
| [Supervised Semantic Renderer Composition Log](Development/2026-09-19%20Supervised%20Semantic%20Renderer%20Composition%20Log.md) | Accepted deterministic scene capsule, supervised two-generation ring-3 renderer, and verified whole-frame publication |
| [Transactional Semantic Surface Publication Log](Development/2026-09-19%20Transactional%20Semantic%20Surface%20Publication%20Log.md) | Accepted host-only one-successor transaction service, strict owner-returning backpressure, fresh renderer retry, and presentation-gated paired semantic publication |
| [Native Semantic Surface Transport Log](Development/2026-09-19%20Native%20Semantic%20Surface%20Transport%20Log.md) | Accepted explicit 528-byte wire body, copied one-slot native delivery, privacy/fault evidence, and exact QEMU teardown |
| [Native Semantic Presentation Composition Log](Development/2026-09-20%20Native%20Semantic%20Presentation%20Composition%20Log.md) | Accepted live-transaction transport, isolated rendering, private staging, exact pixels, and presentation-gated semantic publication |
| [Shell Language Questions](Research/Shell%20Language%20Questions.md) | Security, syntax, and human/machine questions to resolve before implementation |

## Organization

| Directory | Contents |
| --- | --- |
| `Overview/` | Current project state and near-term direction |
| `Decisions/` | Working decision register; accepted platform decisions live in `docs/adr/` |
| `Development/` | Dated engineering session logs and bring-up evidence |
| `Research/` | Design spaces, hypotheses, comparisons, and open questions |
| `Templates/` | Repeatable note formats for future work |

## Notebook discipline

- Date meaningful updates and preserve the chronological log.
- Mark statements as **observed**, **decided**, **proposed**, or **unknown**.
- Record the command, artifact, or trace behind an observed result.
- Put privilege boundaries, stable formats, and platform abstractions through
  the repository ADR process before treating them as settled.
- Keep secrets, credentials, private user data, and unredacted model context out
  of the notebook.
- Prefer a falsifiable question and an explicit success condition over a vague
  task description.

## Status at a glance

> **Phase:** Kernel foundations are in progress. The fixed first-circle,
> bounded memory, interrupt/input, task/sigil/IPC, scheduling, one-restart
> supervision, native x86-64 rite-gate, supervised shell-vessel composition, and
> host-only private shell-session ingress slices are accepted. The native
> session-input and exact-wake bridge is accepted in ADR 0022, and the bounded
> host authenticated-source router is accepted in ADR 0023. ADR 0024 accepts
> the first bounded ring-3 display-presentation path. ADR 0025 accepts the first
> bounded canonical semantic desktop scene contract. ADR 0026 accepts its next
> removable supervised renderer composition.
> [ADR 0027](../docs/adr/0027-prove-bounded-transactional-semantic-surface-publication.md)
> accepts the separate host-only transactional surface service that retains one
> private successor through rendering and publishes its human, accessibility,
> and machine semantics together only after an exact trusted-host presentation
> receipt. ADR 0028 accepts the separate removable native transport that copies
> one explicit redacted body from a narrowly granted source through a kernel-
> owned slot to a separately granted consumer. ADR 0029 accepts their bounded
> composition for one successful attempt: a live retained successor drives the
> isolated renderer and verified framebuffer before its paired semantics
> publish exactly at revision/sequence 2/2. Canticle remains a proposed
> user-space design.
>
> **Observed:** At display implementation checkpoint `b6546cc`, `make check`
> passed 22 `anomalous-abi` unit tests plus 6 compile-fail documentation tests;
> 51
> `anomalous-session` unit tests plus 56 compile-fail documentation tests;
> 24 `anomalous-session-router` unit tests plus 46 compile-fail documentation
> tests; 307 focused display-feature kernel tests; and 46 `xtask` tests.
> Formatting, script syntax, warning-denied host/x86-64 Clippy, an explicit
> all-feature x86-64 ELF link, every established QEMU smoke target, and
> normal-image exclusion passed. The display proof accepted exactly 16 records
> and 772 calls, preserved the entire framebuffer for three rejected requests,
> restored all tracked ownership, and matched all 786,432 captured pixels.
> VirtualBox was not run or required for the removable QEMU mechanism proof.
>
> ADR 0025 acceptance checkpoint `2857d8c` adds a dependency-free, `no_std`,
> allocation-free, unsafe-free scene proof. Eighteen unit tests and 129
> ownership/privacy compile-fail tests passed; the implementation exhausts all
> 96 declared states, derives exact 25/21-command human plans and matching
> eight-node accessible/machine projections. The kernel dependency tree
> confirms it remains absent from the normal image. The complete host check,
> warning-denied Clippy, all established QEMU lanes, and the unchanged
> `normal-exclusion` regression passed.
>
> ADR 0026 accepts a 6,469-byte, two-page fixed renderer load image and its
> complete two-generation native lifecycle: one real PIT, 384 staged rows, exact `#UD`
> containment and withdrawal, then a fresh 768-row terminal generation and one
> full-frame commit. Two protected-source builds were byte-identical, and an
> independent oracle matched all 786,432 captured pixels. Exact resource
> restoration and normal-image exclusion include the private sentinels and
> renderer glyph fingerprint. `make check` passed with 329 all-feature kernel,
> 56 `xtask`, 8 renderer-base, and 9 scene-conformance tests; the full
> established non-VirtualBox QEMU matrix passed. VirtualBox was not used.
>
> ADR 0027 implementation checkpoint `2076eba` adds the host-only,
> `no_std`, allocation-free, unsafe-free `anomalous-desktop-service` proof and
> ADR 0025's borrowed prepared-preview/candidate-recovery path. Focused evidence
> passed 19 scene unit tests, 136 scene documentation/compile-fail tests, 14
> service unit tests, 74 service documentation/compile-fail tests, and
> warning-denied Clippy for both crates. The service evidence covers all 64
> valid constructors, all 32 invalid constructors, all 32 invalid successor
> states, and all 4,096 valid state transitions; the committed typed observation
> stays unchanged through queued, leased, ready, and presented phases and
> changes only after publication. `make check` passed, including 329 all-feature
> kernel tests, 56 `xtask` tests, renderer base/conformance tests, artifact and
> freestanding-link checks, normal-image exclusion, formatting, scripts, and
> warning-denied host/x86-64 Clippy. The full established QEMU regression matrix
> and a final `normal-exclusion` run passed, and `cargo tree -p kernel` excludes
> the service crate. VirtualBox was not run. The service itself did not execute
> in QEMU; those emulator results are unchanged native regression evidence, and
> its trusted host receipt does not verify renderer integrity, pixels, or
> scanout.
>
> ADR 0028 acceptance checkpoint `228a168` adds one 528-byte explicit little-
> endian body and disjoint submit/read Rite paths. The packaged source and
> consumer flat images are 2,384 bytes/one page and 5,094 bytes/two pages; their
> ELF files are 1,107,792 and 1,185,928 bytes. The strict QEMU proof completed
> 11 calls, 9 copies totaling 2,176 bytes, one submit, one delivery, one
> backpressure result, two authority denials, two malformed results, two exits,
> and two restored continuations. Every source and destination copy offset was
> fault-injected, protected-source variants were byte-identical and absent from
> artifacts/transcript, header-last and stale clearing held, the source retired
> before delivery, and teardown restored exact accounting. The complete host
> and non-VirtualBox QEMU matrix, dedicated smoke, artifact/link/precedence
> checks, warning-denied Clippy, and normal-image exclusion passed.
>
> ADR 0029 implementation checkpoint `2f453e7` retains one live ADR 0027
> successor while its exact ordinal-61 ADR 0028 body crosses the copied native
> endpoint into a separately linked ring-3 renderer. The accepted QEMU run
> completed 777 Rite calls, 775 body copies totaling 2,392,160 bytes, 768
> ascending rows into one private 576-frame stage, one framebuffer commit, and
> exact restoration of all 65,095 free frames. Kernel readback and an
> independent host oracle verified the frame; the latter matched all 786,432
> RGB pixels before the retained private controls published revision/sequence
> 2/2. The 2,384-byte one-page source and 10,352-byte three-page renderer hashes
> are recorded in the linked development log. This is one successful attempt;
> early-exit refusal has structural/component evidence rather than a negative
> QEMU run, the declared baseline is not a proven revision-1 visual, and the
> framebuffer-to-host-publication crash gap remains. VirtualBox was not used.
>
> **Open:** A deployed native semantic/window/compositor service and
> cross-process presentation protocol remain the next desktop boundary,
> followed by focus, input, action, and window lifecycle. Scanout/page-flip/GPU
> completion, a general desktop, stable graphics ABI, production display
> manager, Canticle, credential authentication, production scheduling and
> supervision, general vessel launch, and a real normal-image shell runtime
> also remain open.
>
> **Blocking:** no project blocker; many required kernel and user-space
> facilities are not yet implemented.
