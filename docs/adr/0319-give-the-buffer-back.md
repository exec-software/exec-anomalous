# ADR 0319 — Give the buffer back

- Status: Accepted; eight exchanges over four buffers, all answered
- Date: 2026-12-29
- Follows: [ADR 0318](0318-send-a-frame-and-read-the-answer.md)

## Context

ADR 0318 sent one frame and read one reply, and recorded that nothing refilled
a queue. It also called that a stack's job, which was wrong: reclaiming a
buffer the device has returned is the driver's job and nobody else's. A
transport that works once is not a transport.

The shape of the gap was in `fill`, which sets the available index to the
number of descriptors it wrote. That is right for a queue published once and
useless afterwards, because a device that has consumed four buffers needs the
index to say five, six, seven.

## Decision

Reclaim each buffer the device returns and offer it again.

**The index is advanced, not set.** `republish` reads the current index,
writes one entry, fences, and advances by one. The descriptor itself is not
rewritten: a receive buffer the device filled still names the same memory with
the same length and the same write flag, so re-offering it is a ring entry and
an index and nothing else.

**The slot is the index modulo the ring's size, and that is only sound because
the size is a power of two.** The index counts every entry ever offered and
wraps at sixteen bits; the ring holds `size` slots. Because 65536 is a whole
number of rings, the slot does not jump when the index wraps. Were the size not
a power of two the mapping would shift exactly once per wrap, which is the kind
of fault that appears after an hour of traffic and never in a test that sends
one packet. The specification requires the power of two; this decision records
*why* the arithmetic here depends on it.

**A reused slot is overwritten, deliberately.** Offering a descriptor again
writes over the ring entry at that slot, because the device consumed that entry
before returning the descriptor. The index is what tells the device the slot is
new again.

**The test is larger than the thing it tests.** Eight exchanges over four
buffers, so the last four replies can only land if the first four buffers came
back. The count is the evidence, and the verification refuses a run with no
more exchanges than buffers — not because such a run would fail, but because
passing it would prove nothing. The measurement is checked before its result.

## Consequences

The datapath sustains traffic rather than demonstrating it once. What is still
missing above it is a stack: nothing acts on what arrives, and the exchange
count is fixed rather than driven by anything.

The transmit queue is refilled the same way, from its single descriptor. The
wait for each completion is bounded and every read is counted.

## Evidence

Four host tests cover `republish`: that it appends and advances while leaving
the earlier entries alone, that a reused slot is overwritten as intended, that
a descriptor the queue does not have is refused, and that a ring the window
cannot reach refuses rather than advancing. One test sets the index one short
of wrapping and checks the slot mapping continues in step across the wrap.

Four mutations were introduced and all four caught: the descriptor bound
removed, the modulo dropped, the index not advanced, and — the subtle one —
`wrapping_add` changed to `saturating_add`, which only the wrap test sees.

**Live, over three runs: eight of eight exchanges completed, eight replies,
all four buffers used, four reuses.** `transmit_polls` ranged from 81 to 115
across those runs, which is the bounded wait doing its job.

**The control.** Removing the single call that gives a receive buffer back, and
changing nothing else, stalls the datapath at **five exchanges, four replies
and zero reuses** — the fifth transmit completes, because transmit refilling
still works, and the fifth reply has nowhere to land. The verification catches
it and names it: `receive_never_arrived`. Without that control the passing
numbers would be an assertion rather than a measurement.

**Two earlier checks corrected.** The used index counts every completion the
device has ever published, not the buffers outstanding, so ADR 0317's
refusal of any count above the buffer count was wrong once a queue was used
more than once. It is replaced by something stronger: the device's own count of
completions, from one record, against this kernel's count of exchanges, from
another — two parties counting the same events, where disagreement means one of
them is wrong. The same applies to the transmit queue's count.

Twenty-five transcript tests. `cargo test --package kernel --lib` passes 936
and `cargo test --package xtask` passes 694. `cargo fmt --all --check` is
clean, all three clippy runs are silent, `tools/source_units.py verify` passes,
the djinn suites pass, and both images build.
