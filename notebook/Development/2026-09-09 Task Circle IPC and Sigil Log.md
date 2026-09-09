---
title: "Task, Circle, IPC, and Sigil Log"
date: 2026-09-09
tags: [kernel, circle, task, ipc, sigil, ring3, authority]
status: planned
domain: foundations
---

# Task, Circle, IPC, and Sigil Log

## Question and hypothesis

Can the current allocator and fixed ring-3 machinery support one genuinely
kernel-attributed, task-local-authority message boundary without prematurely
inventing a scheduler, process ABI, or semantic control plane?

The hypothesis is that fixed-capacity state machines plus one feature-only x86-64
gate can prove the core invariant: a one-shot task can use only authority
installed in its own namespace, the kernel—not caller data—attributes its copied
message, sender teardown cannot mutate that message, and a receiver can consume
it exactly once before every resource is invalidated and cleared.

## Proposed boundary

[ADR 0014](../../docs/adr/0014-prove-fixed-attributable-sigil-gated-ipc.md)
defines the experiment. The intended runtime sequence is:

1. prepare an allocator-backed receiver circle, task, two-slot endpoint, and
   receive-only local sigil binding;
2. run one fixed producer payload under a kernel-selected synthetic human role,
   reject an invalid binding, accept one send, return to ring 3, then exit and
   destructively tear down its circle;
3. recreate the producer with fresh generations and a synthetic machine role,
   run byte-identical code through equivalent authority, and enqueue sequence
   one without altering sequence zero;
4. enter the receiver, reject copied producer binding bits, receive both fixed
   records FIFO, observe distinct kernel provenance and equal payloads, then
   receive an explicit empty result;
5. revoke authority, destroy the endpoint and tasks, withdraw both roots, clear
   all private storage, and restore exact allocator accounting; and
6. emit only aggregate structured evidence and exit through the feature-only
   QEMU path.

## Security decisions before implementation

- `anomalous_abi::invocation_header` remains caller-controlled layout
  scaffolding and is not used as identity or bearer authority in this proof.
- A sigil reference is task-local `{slot, generation, tag}` data resolved through
  a kernel-owned binding table. Copying its bits does not transfer the binding.
- The kernel stamps source task, circle, role, and fixture principal; user state
  cannot supply those authoritative fields.
- IPC uses a distinct fixed queue with explicit backpressure, not the input event
  channel's deliberate drop-and-loss behavior.
- The gate accepts no arbitrary pointer. It accesses only the active circle's
  fixed, prevalidated mailbox through an allocator-authorized physical alias.
- Ring-3 runs with `IF=0` and `CR0.TS` set. The single TSS privilege stack cannot
  retain a blocked continuation, so every task is finite and cooperative.
- Synthetic human and machine roles prove equivalent mechanisms and distinct
  provenance only. They do not authenticate a person, model, or agent.

## Evidence plan

- Exhaustive host tests for identity exhaustion, lifecycle ordering, local-handle
  scope, transfer, attenuation, lineage revocation, FIFO/backpressure, and
  fail-atomic capacity errors.
- Exact multi-leaf address-space validation for RX code, RW+NX mailbox and stack,
  absent guards, root withdrawal, and cleared lease return.
- A closed-world `make control-smoke` transcript verifier that rejects every
  missing, extra, reordered, malformed, private, error, or fatal record.
- Normal-image inspection that rejects the test gate, payloads, fixture markers,
  helper symbols, and event namespace.
- All existing host and QEMU regressions, then the same lifecycle under the
  dedicated VirtualBox VM and restoration of its normal interactive image.

## Explicit limits

This plan does not claim scheduling, preemption, blocking, safe arbitrary user
buffers, stable syscall or IPC ABI, general processes or vessels, authenticated
identity, semantic rites, policy, idempotency, Canticle, exec-hag, user-mode
interrupts, arbitrary fault recovery, DMA isolation, or production security.

## Observations

No implementation evidence is recorded yet. ADR 0014 remains Proposed.
