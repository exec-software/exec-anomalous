# ADR 0347 — Asking who holds an address

- Status: Accepted; this host can ask
- Date: 2026-12-29
- Follows: [ADR 0346](0346-the-loop-that-was-already-there.md)

## Context

The next thing owed was a retry: an unanswered neighbour question should be
asked again before the packet waiting on it is given up on. Looking for the
question to re-send, there was none.

### `ask` records a question. Nothing sent one.

`neighbours::ask` sets a field. That is all it does, and it is all it has ever
done. The only resolution question this kernel ever put on a wire was a body
built by hand inside the delivery probe and sent with
`send_to_neighbour::send_to` — **which resolves its destination through the
neighbours table.**

That is circular, and the circularity is why it looked like it worked: the
probe asks about the gateway, whose hardware address DHCP has already learned,
so the question reaches a host the table already knows. **An address the table
does not know cannot be asked about that way at all** — the send refuses for
want of the very answer the question would fetch.

So [ADR 0342](0342-a-first-word-to-a-stranger.md) held a packet for an answer
to **a question that was never asked**, and
[ADR 0344](0344-giving-up-on-what-waited-too-long.md) then gave up on it for
waiting too long. Both records are accurate about what they built. Neither
noticed that the thing being waited for had never been sent.

There was also **no broadcast address anywhere in this kernel**. DHCP names a
broadcast *flag* in its own protocol, but no frame had ever been addressed to
anything but one host.

## Decision

`ask_who_holds::ask` builds a resolution question and sends it to the all-ones
hardware address — every station on the segment. It does **not** go through
`send_to`, because a question cannot be made to wait on its own answer.

The hardware address asked about is left zero. That is the question. Filling it
with the broadcast address is a common mistake and makes the frame read as an
answer naming every station; there is a test for it.

`send_to`, on an unknown address, now holds the packet **and asks**. A refusal
to ask does not change the refusal to send — the caller is told the address is
unknown either way — but it is counted, with the name of the reason, because
"a question did not go out" is not actionable and `no_address_of_ours` is: it
says the asking path is sound and the host has no address yet.

## What happened

```
"questions_asked":1,"questions_unasked":0,"why_unasked":"none"
"asked":true,"frames":1,"answered":true,"holder_matches_what_we_knew":true,"polls":1
```

The question for the held packet goes to an address nothing on this segment
holds, so it proves a frame left and nothing about whether the frame is a
question anybody can read.

So the probe asks about the gateway, which something does hold, and listens.
**An answer came back in one poll.** That is the only available evidence that
what was sent is well formed: our own reader agreeing with our own writer would
prove the two agree, not that either is right.

And the answer is checked against the hardware address this host learned a
wholly different way — through DHCP, before any of this. **Two independent
sources, and they agree.**

## The controls

| control | result |
|---|---|
| the frame built and never sent, still listening | `frames:0, answered:false` after the full 2,097,152-poll budget |
| restored | `frames:1, answered:true` in **1 poll** |

The first rules out the alternative that mattered: that something already on
the wire happened to arrive while we were looking. Nothing arrives when nothing
is asked.

## What this does not do

**The retry is still not written.** This is the question it would re-send,
which did not exist. The lease is still not renewed.

One question is held at a time — `asked` is a single `Option` — so this
inherits that limit and does not widen it. A stack resolving two addresses at
once will need more, and the first thing that wants it can say what shape it
needs.

## A note on the fixture collision, the third time

Adding this record broke an unrelated guard: another record carries an
`answered` field, so an unqualified replacement in a test rewrote both. Two
records sharing a field name is how a fixture edit lands somewhere it was not
aimed, and this is the third time it has happened.

`cargo test --package kernel --lib` passes 1120 (up 5) and
`cargo test --package xtask` passes 827 (up 5). fmt clean, all four clippy runs
silent, no warnings in any of the three kernel builds and none added to the test
build, pins verify, all six djinn suites pass, all three images build, virtio
probe ×3, plain ×6 and idle ×6 pass.
