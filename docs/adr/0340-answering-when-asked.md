# ADR 0340 — Answering when asked

- Status: Accepted; this kernel can be found on its segment
- Date: 2026-12-29
- Follows: [ADR 0339](0339-the-first-thing-we-did-not-ask-for.md)

## Context

MSI-X was the advertised next step, and it is **not buildable yet**. MSI and
MSI-X deliver by writing to the local APIC, and this kernel has no local APIC
at all — the interrupt backend calls itself `legacy_pc` and is the 8259 pair.
The device offering MSI-X does not make it reachable; reaching it means
building a local APIC first, which replaces the interrupt backend rather than
extending it. Established by reading, before any of it was written.

So this brick is a gap in the stack itself.

[ADR 0332](0332-only-what-was-asked-for.md) taught this kernel to ask who holds
an address. [ADR 0335](0335-whatever-arrives-goes-somewhere.md) let the answers
reach a handler that learns from them. **Nothing ever answered.**

A host that never answers is a host nothing can send a first frame to. Every
peer's stack asks before it sends, gets nothing, and gives up. Asking is how
this kernel reaches others; answering is how others reach it, and only one of
the two was built.

## Decision

`address_resolution`'s own doc already said where this belongs: *"a kernel that
answers other hosts' questions is a decision about what this machine presents
to a segment -- not something to slip in alongside a reader."* So the responder
is its own module, not an addition to the reader.

An answer asserts to a stranger that **this machine holds that address**. It is
refused unless all of:

- **It is a request.** Answering an answer is how two hosts talk forever.
- **This kernel has an address.** With none, any claim is a lie — and claiming
  `0.0.0.0` is a lie about a reserved address. Checked *before* the target is
  compared, so a question about `0.0.0.0` arriving while we hold no address is
  refused as "we have no address" rather than matching.
- **The address asked about is ours.** Answering for an address we do not hold
  is how one machine takes another's traffic.
- **The asker is not us.** Our own question arriving back, answered, is a loop.

A host with no address of its own *is* answered: that is a peer checking
whether an address is already taken, and refusing it would make this kernel
invisible to exactly the check looking for it.

The reply goes to the asker, not to the broadcast address — it named itself,
and a segment does not need to hear an answer to somebody else's question.

## How it was exercised, since the segment never asks

```
"resolution_seen":8,"resolution_questions":0
```

**Every resolution message that arrives is a reply to a question of ours.**
QEMU's restricted backend never asks this kernel anything, so the answering
path had no question to answer and would have shipped unexercised — the same
shape of problem as [ADR 0336](0336-a-device-with-no-manners.md)'s five
unmeasurable properties.

So a question is built here and handed to the **same dispatcher** the real
frames went through. Calling `answer_for` directly would prove only that the
function works and nothing about whether it is wired to anything. The frame
plainly did not arrive from the wire, and is labelled so.

```
"read":8,"delivered":8,"resolution_seen":8,
"resolution_questions":1,"question_put_to_us":true,"resolution_answers":1,
"resolution_answers_refused":0,"resolution_answers_declined":0
```

Dispatcher → handler → `answer_for` → device, all of it.

### The invariant that nearly got weakened

The injected question first appeared in the wire tallies, making `delivered` 9
against `read` 8 — and an existing guard caught it: `delivered + unclaimed +
not_for_us + unreadable == read` is what proves no frame was lost.

The fix was to read those tallies **before** putting the question in, so they
describe only what came off the wire. **Breaking an invariant to make room for
a measurement is the wrong way round**, and the guard that stopped it was
written four bricks ago.

## The controls

| control | result |
|---|---|
| ask about an address this kernel does not hold | `answers:0, declined:1` — the claim is refused and the refusal recorded |
| inject a reply instead of a question | `questions:0, answers:0, declined:0` — not a question, and not counted as a refusal either |

What stays host-verified only: the **bytes** of the reply — the two address
pairs swapping round, the operation, the lengths. QEMU's stack already knows
this kernel's address by the time a reply reaches it, so answering has no
observable effect on the segment. Eight host tests read the frame instead.

## What this does not do

No MSI-X, for the reason above, and no local APIC. Nothing waits on the
interrupt from ADR 0339; the receive paths still poll. And this answers only
questions about the one address `own_address` holds — a kernel with several
addresses, or one answering on another host's behalf, is a different decision
and not this one.

`cargo test --package kernel --lib` passes 1077 (up 8) and
`cargo test --package xtask` passes 784 (up 5). fmt clean, all three clippy
runs silent, no warnings in either kernel build and none added to the test
build, pins verify, all six djinn suites pass, all three images build, probe
live ×3 and plain live ×8 pass.
