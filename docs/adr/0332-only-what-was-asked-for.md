# ADR 0332 — Only what was asked for

- Status: Accepted; the kernel keeps what it learns, and refuses what it did not ask about
- Date: 2026-12-29
- Follows: [ADR 0331](0331-the-frame-says-what-it-is.md)

## Context

[ADR 0331](0331-the-frame-says-what-it-is.md) let the kernel learn the
gateway's hardware address — and then threw it away when the call returned.
Keeping it is the first thing above the device that needs **state** rather than
only bytes, and state is where a network stack gets its first opportunity to
be lied to.

## Decision

**A question is recorded before it is sent, and an answer is remembered only
if it answers the outstanding question.**

A host that volunteers an address nobody asked about is how a cache gets
poisoned: whoever speaks last becomes the holder of an address, and every
packet meant for a host goes to them instead. Answering also *clears* the
question, so two hosts answering the same question cannot overwrite each other
— the first is believed and the second is refused.

This is not complete protection. Something that can see the question can race
the answer, and nothing here claims otherwise. It removes the case that needs
no timing and no visibility at all, which is the one a segment hands out free.

A refused answer does **not** consume the question. Otherwise one bogus frame
would stop the real answer being believed — a denial of service built out of
the defence.

### Nothing expires, and why that is not an oversight

There **is** a monotonic clock. It advances from timer interrupts, and in this
kernel's boot the network work happens at `lib.rs:234` while interrupts are
armed at `lib.rs:564` — three hundred lines later. During everything this
module does, no timer has fired and the clock reads zero. `tick()` is not even
reachable in a plain build.

So an expiry keyed to that clock would be a field that never changes: code that
looks like it ages entries and does not. An address is kept until something
replaces it, and this comes back when there is a clock this layer can read.

### Replacement, and the simpler published slot

Eight entries, replacing the one learned longest ago. Not least-recently-*used*,
which is the better policy and needs every lookup to write — a change whose
effect could be measured by something that actually fills this table, and
nothing does. The ordering counter is called `order` and not `at` precisely
because a field called `at` invites someone to expire against it.

`published_neighbours` is deliberately **not** a copy of
`published_network_device`. A device has to be found before it exists, so that
slot needs an empty state and a publish step. A table of what is known starts
out knowing nothing, which is a fine state to be in: it is `const`-constructed
and the only question left is who holds it. One refusal instead of two.

## Evidence

Live, after the speech has returned and nothing is borrowed:

```
"known":1,"recalled":"52:55:0a:00:02:02","found":true,
"unsolicited_refusal":"not_asked_for"
```

That call borrows no device and reads no frame. An address appearing there is
one the kernel kept, because there is nowhere else it could come from. The same
call then offers the table the answer it already holds, with nothing
outstanding, and the table refuses it.

**Controlled** by removing the one line that records the question before the
frame goes out:

```
xtask: the kernel was asked for the address it learned and did not have it.
The answer arrived and was read -- the speech says so -- so this is the
keeping of it and nothing earlier
```

The ordering is load-bearing, and the table really is what holds the address.
14 host tests cover the policy, including replacement under a wrapped counter;
six transcript tests cover the new guards.

## Three defects this found in ADR 0330's work

**A send budget contradicted by measurement.** `most_waits` was `1 << 16` with
a comment claiming it was an order of magnitude above the worst observed wait.
Nothing recorded supported that. A run then gave up partway through a burst,
reported `still_sending`, and failed with its total at exactly 65,536 — what a
budget looks like when it is the thing being measured. Twelve runs then passed
without reaching it: a tail of perhaps one in twenty, often enough to see and
rare enough to dismiss, which is the worst kind. Raised to `1 << 20`, and
controlled at `1 << 13`, where one run in three fails with the same signature.

**A total read as a per-send figure, nearly.** `waited` accumulates across
every send; `most_waits` is per send. At a budget of 8,192, two runs totalled
11,616 and 11,353 and passed — which is how the distinction came to light. A
figure of 134,999 had looked like proof the old budget was exceeded, and proves
nothing of the sort. The new budget's justification is the observed refusal,
not that number, and the doc comment now opens by saying the two are not
comparable.

**Two doc comments crossed.** The transmit-ring edit left "this interface's
hardware address" on `waited()` and "send one Ethernet frame" on the budget
constant, and left `send`'s doc describing one frame buffer and one descriptor
after the ring had made it four. All three repaired.

`cargo test --package kernel --lib` passes 1024 (up 17) and
`cargo test --package xtask` passes 735. fmt clean, all three clippy runs
silent, pins verify, all six djinn suites pass, all three images build, probe
live ×3 and plain live ×6 pass.
