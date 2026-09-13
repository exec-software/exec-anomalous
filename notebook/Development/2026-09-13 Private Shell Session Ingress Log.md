---
title: "Private Shell-Session Ingress and Wait Log"
date: 2026-09-13
tags: [development, shell, session, input, privacy, security, waiting]
status: proposed
domain: semantic-control
---

# Private Shell-Session Ingress and Wait Log

## Starting point

ADR 0020 proves that a fixed supervised ring-3 shell-shaped vessel can make
native rites across preemption and destructive restart. Both input calls see an
empty source and return `would_block`. The proof deliberately supplies no
nonempty input, session host, general wait, machine command encoding, or
Canticle evaluator.

The next risk is not syntax. It is defining what private input belongs to, how
it reaches one session, and how a consumer sleeps without losing a delivery or
accepting a stale wake.

## Proposed experiment

**Proposed:** ADR 0021 adds a host-only `anomalous-session` crate. It will model
one bounded session, one exact consumer, one route epoch, a four-entry semantic
action queue, and one lost-wake-safe wait. It will not be linked into the kernel
or alter `anomalous-abi`.

The proof input is semantic editing data:

- bounded private UTF-8 insertion;
- explicit erase, submit, cancellation-of-submission, and discontinuity actions; and
- distinct attribution for human text, machine text, paste, accessibility, and
  remote text.

There is no raw key or physical-input variant. Text insertion never submits,
even when a pasted fragment contains a line feed. Origin remains attribution,
not authentication or authority.

## Privacy hypothesis

The state machine should make the safe path easier to verify:

- content is private and ephemeral by default;
- no history or persistence interface exists;
- private values and local receipts cannot be cloned or formatted;
- errors carry static codes rather than excerpts;
- privacy-limited observations contain no content, identifier, exact length,
  origin, timing, or content-derived digest and authorize no telemetry sink;
- queue pressure returns the private value rather than silently dropping it;
- explicit close clears queued content and reports the discarded-entry count;
  and
- explicit clear, consumption, close, and `Drop` share one logical-clear path.

Logical clearing is not a claim that external copies, compiler temporaries,
caches, swap, or hardware state were securely erased.

## Wait hypothesis

A receive preparation captures the exact session, consumer, route, next wait
sequence, and revision. Commit blocks only if the same session remains open and
empty at the same revision. Publication between those operations makes commit
return ready. Publication after blocking enqueues first and then returns the
exact wake identity.

Wrong, stale, copied, duplicate, replayed, and already-consumed wake identities
must fail without mutation. Wait cancellation applies only before a wake becomes
pending. Close must preserve the exact blocked identity as one terminal
tombstone, clear and count queued typeahead, and carry neither into a replacement
session. Each successful publish, receive, wait install, acknowledgement,
cancellation, and first close advances one checked revision.

## Kernel boundary deliberately deferred

The current kernel `input_read` request has no reply capacity and can only
finish `would_block`. Rite admission is a synchronous guard, the x86-64 transport
has no accepted reply-body transaction, and scheduler wake is coupled to fixed
supervision transitions. This experiment must not disguise those gaps.

A later kernel ADR will need a fixed nonempty reply schema, copy-before-consume,
a readiness generation, an owned wait record, exact wake/revocation behavior,
and complete teardown. Raw physical transitions stay private to the input
mechanism; a future input familiar routes authorized semantic actions.

## Evidence plan

The host suite will exercise exact text and queue bounds, every action and
origin, zero tails, clearing, FIFO, backpressure, sequence exhaustion, stale
routes and generations, the complete prepare/commit/publish/wake interleaving,
cancellation and close races, privacy-safe formatting, compile-fail ownership,
and exhaustive short state-machine traces.

Acceptance requires the complete existing host and QEMU regression matrix plus
normal-image exclusion. No VirtualBox run is required because the proposed
slice changes no boot or kernel code.

## Claim boundary

This is not a secure shell, parser, Canticle, machine AST, authenticated input,
focus manager, history service, kernel wait API, or stable ABI. It is a bounded
host proof intended to make the later privileged boundary smaller and
falsifiable.
