---
title: "Anomalous — Project Notebook"
date: 2026-09-09
tags: [index, anomalous, operating-system, rust]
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
| [Interrupt, Time, and Input Log](Development/2026-09-09%20Interrupt%20Time%20and%20Input%20Log.md) | Proposed boundary, authority split, and evidence plan for returning IRQs, monotonic ticks, and private physical input |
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

> **Phase:** Milestone 1 kernel foundations are in progress; the fixed
> first-circle experiment and bounded bootstrap memory ownership slice are
> accepted, while Canticle remains a proposed user-space design.
>
> **Observed:** Threshold boots the Rust kernel through QEMU and VirtualBox,
> emits `boot.ready`, and the dedicated VM reproduced the accepted memory
> lifecycle before its normal bootstrap-shell image was restored.
>
> **Open:** general memory and process isolation, interrupt-driven input, task
> and vessel primitives, and conformance experiments for the proposed Canticle
> language model.
> ADR 0013 now bounds interrupts, time, and input as the next proposed proof;
> it does not claim those mechanisms are implemented.
>
> **Blocking:** no project blocker; many required kernel facilities are not yet
> implemented.
