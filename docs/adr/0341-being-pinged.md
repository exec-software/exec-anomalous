# ADR 0341 — Being pinged

- Status: Accepted; this machine answers a ping
- Date: 2026-12-29
- Follows: [ADR 0340](0340-answering-when-asked.md)

## Context

[ADR 0340](0340-answering-when-asked.md) found an asymmetry one layer down:
this kernel could ask who holds an address and never answer. The same
asymmetry sits one layer up. `internet_echo` can *ask* to be echoed and can
read the answer to its own question, and nothing could ever answer somebody
else's. **This kernel could ping and could not be pinged.**

Being pinged is the first thing anybody does to a machine that is supposed to
be on a network, and it is the first end-to-end proof that every layer under it
works: a frame addressed to us, carrying a packet addressed to us, carrying a
message we understood, answered back along the same path.

## Decision

A separate module again, for the reason 0340 gave: a reply is sent to a
stranger, so the refusals matter as much as the answer. Refused unless the
packet reads, carries control messages, is addressed to **our** address, is an
echo **request** and not a reply, and — the one easiest to leave out —

**its own checksum is right.** The header's sum covers the header alone, so a
corrupt body arrives looking perfectly well. Echoing a payload back without
checking it makes this kernel a willing repeater of corruption, and the sender
sees its own damaged bytes confirmed by a second machine.

A request longer than a reply can carry back is refused rather than answered in
part: **a partial echo is a wrong answer, not a small one.**

The reply's message is built whole before the header that carries it, because
the message's sum covers itself and the header has to say how long it is.

## What happened

```
"echo_questions":1,"ping_put_to_us":true,"echo_answers":1,
"echo_answers_refused":0,"echo_answers_declined":0
```

Delivered, recognised, answered and sent — dispatcher → handler →
`answer_for` → `send_to`.

As in 0340, nothing on this segment pings us, so the ping is built here and
handed to the **same dispatcher** the real frames go through, and the wire
tallies are read before it goes in so
`delivered + unclaimed + not_for_us + unreadable == read` stays exact.

## What the first attempts taught

**A ping from a host this kernel has never heard of is answered and then
refused at the send.** With `10.0.2.99` as the sender: `questions 1, answers 0,
refused 1`. There is nowhere to send the answer, because **this kernel does not
queue a packet behind a question it has yet to ask**. A real stack holds the
packet, asks who holds the address, and sends when the answer comes. That is a
gap, and it is named here rather than papered over; the ping now comes from the
gateway, whose hardware address was learned.

**And the kernel panicked.** `copy_from_slice` with a nine-byte literal into an
eight-byte slice — a length mismatch in the one place in this file that used an
unchecked copy, which is precisely why the rest of it copies through `get_mut`.
Caught by the live run, in the kernel, not by a test.

## The controls

| control | result |
|---|---|
| corrupt the message body after its sum is taken, leaving the header sound | `answers:0, declined:1` — **not echoed** |
| address the ping to another host | `answers:0, declined:1` |

The first is the one worth having. The header still reads perfectly; nothing
above the message noticed; and the kernel declined to repeat it.

Worth stating plainly: both controls land on the same counter, so the
transcript says a ping was declined and not *why*. Ten host tests tell the
reasons apart.

## What this does not do

No packet is queued behind an unasked question, as above. Nothing waits on the
interrupt. No local APIC, so still no MSI-X. And this answers only echo
requests — every other control message, including the errors a stack is
supposed to send back, goes unanswered and uncounted.

`cargo test --package kernel --lib` passes 1087 (up 10) and
`cargo test --package xtask` passes 789 (up 5). fmt clean, all three clippy
runs silent, no warnings in either kernel build and none added to the test
build, pins verify, all six djinn suites pass, all three images build, probe
live ×3 and plain live ×8 pass.
