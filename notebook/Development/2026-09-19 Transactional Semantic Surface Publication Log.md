---
title: "Transactional Semantic Surface Publication Log"
date: 2026-09-19
tags: [development, desktop, scene, surface, renderer, privacy, security]
status: proposed
domain: semantic-control
---

# Transactional Semantic Surface Publication Log

## Goal

Prove the smallest host-side live-publication boundary after ADR 0026. One
canonical revision should remain the only public human, accessibility, and
machine state while exactly one successor is prepared, leased to a renderer,
and externally presented. The successor should become public only when the
service consumes an exact trusted presentation receipt.

This proposal is intended to settle ownership, freshness, strict backpressure,
one bounded renderer replacement, and the semantic publication point before a
native scene transport, compositor, window protocol, input path, or stable ABI
is designed.

## Proposed contract

**Proposed:** ADR 0027 adds a separate host-only
`anomalous-desktop-service` crate. It remains `no_std`, allocation-free,
unsafe-free, absent from the kernel and normal image, and owns one exact ADR
0025 scene. The service exposes one complete committed revision and holds at
most one complete prepared successor.

**Proposed:** preparation derives the complete paired projections and one
immutable redacted renderer snapshot no larger than 1,024 bytes. A full
prepared slot returns `would_block` plus the complete candidate owner. It never
drops, replaces, coalesces, reorders, or partially commits work.

**Proposed:** distinct move-only surface and presentation controls, one move-only renderer endpoint, one
move-only render lease, and one move-only ready owner separate scene authority,
renderer progress, and presentation authority. Scalar identities, revisions,
attempts, snapshot bytes, labels, coordinates, and receipt fields confer no
authority.

**Proposed:** every endpoint, lease, ready owner, and receipt also binds one
fixed logical surface identity and generation. The surface numbers identify
the intended host presentation target but grant no framebuffer or presenter
access and cannot substitute for a move-only owner.

**Proposed:** renderer readiness keeps the candidate private and retains
producer backpressure. Only a move-only receipt minted through the trusted
presentation-control boundary permits one atomic swap that publishes the new
accessible render plan, accessibility tree, and machine projection together.
The host assertion does not prove correct pixels or scanout.

**Proposed:** surface control may replace the renderer exactly once. The old
endpoint and all attempt-bound owners become stale before a fresh endpoint can
lease the same immutable prepared snapshot. A second failure returns
`restart_exhausted`; there is no third renderer or retry loop.

**Proposed:** protected source bytes and exact lengths never enter the snapshot
or safe diagnostics. The proposal makes no activity-metadata claim: operation
ordering, revision progression, backpressure, replacement, result, host-added
timing, and cadence may reveal that protected-only work occurred.

## Initial security and architecture findings

- Publishing semantics when the renderer dequeues would allow a fault to leave
  machine/accessibility revision N+1 public while people still see revision N.
  The trusted presentation receipt is therefore the proposed commit boundary.
- The immutable candidate must remain owned until publication or explicit
  cancellation. Dequeue and readiness cannot release the sole producer slot.
- Semantic revision and renderer attempt are different freshness domains. The
  same private semantic candidate may be leased after one authorized restart,
  but delayed work from the old attempt must remain stale.
- A host-side ready owner cannot establish renderer integrity. The future
  native composition must independently bind task, surface, stage, and actual
  presenter evidence.
- Suppressing protected-only activity would require a separate public
  projection-generation and traffic policy. This proposal instead limits its
  privacy claim to content and exact-length non-disclosure.
- The local snapshot is deliberately not a serialization. Freezing its bytes
  before native task, copy, version, and compatibility requirements are known
  would turn a state-machine proof into an accidental ABI.
- No new occult term is warranted. `desktop_service`, `renderer_snapshot`, and
  `presentation_receipt` are direct, searchable descriptions of the proposed
  local owners.

## Intended evidence

| Layer | Required observation |
| --- | --- |
| State model | Complete reachable-state enumeration for one committed revision, one prepared slot, two renderer generations, one lease/ready owner, and exact-once receipt publication |
| Backpressure | Full-slot rejection returns candidate ownership and leaves committed, prepared, renderer, attempt, and observation state byte-for-byte unchanged |
| Freshness | Stale, foreign, equal-public-ID/different-brand, replayed, exhausted, and old-renderer owners never mutate or publish |
| Restart | One failure preserves the private candidate and committed public projections, creates one fresh endpoint/attempt, and makes every old owner stale; a second failure cannot create another renderer |
| Semantic parity | No prepared projection is observable; successful receipt publication exposes the complete accessible and machine projections at the same revision in one swap |
| Privacy | Different protected values and lengths produce byte-identical snapshots, redaction, errors, and observation shapes, while tests and prose explicitly retain the activity/cadence non-claim |
| Ownership | Compile-fail cases reject cloning, formatting, hashing, public construction, and implicit content access for every control, endpoint, lease, ready, receipt, snapshot, prepared, and service owner |
| Bounds | Snapshot value cap, checked command counts and rectangles, nonwrapping generations, logical clearing, retirement at exhaustion, and no allocation or unsafe code |
| Exclusion | Complete host suite and existing emulator regressions pass; normal dependency and image inspection exclude the service crate, markers, and private sentinels |

## Open during proposal

- Freeze the minimum typed snapshot fields needed to exercise the ADR 0025
  paint plan while keeping the private representation beneath 1,024 bytes and
  avoiding a byte-format promise.
- Choose the smallest finite transition alphabet for complete reachable-state
  enumeration and report its exact state and edge counts with implementation
  evidence.
- Keep cancellation outside this first state machine: only successful
  publication or explicit whole-service retirement releases the pending slot,
  and `Drop` remains a privacy fail-safe rather than hidden protocol completion.
- Keep the trusted receipt name and constructor honest: it consumes a host
  assertion after external presentation and does not imply pixel validation,
  renderer authentication, or hardware scanout atomicity.
- Defer threat-model, roadmap, architecture overview, and Current State status
  updates until implementation evidence exists and ADR 0027 is ready for
  acceptance.

## Proposal checkpoint

**Proposed documentation only.** ADR 0027 records the intended host state
machine and acceptance gates. No crate, renderer, transport, runtime path,
test result, or acceptance evidence is claimed at this checkpoint.
