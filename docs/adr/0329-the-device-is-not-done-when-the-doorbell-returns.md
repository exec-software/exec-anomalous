# ADR 0329 — The device is not done when the doorbell returns

- Status: Accepted; `send` waits for the frame buffer before reusing it
- Date: 2026-12-29
- Follows: [ADR 0328](0328-keep-the-device-that-was-opened.md)

## Context

[ADR 0328](0328-keep-the-device-that-was-opened.md) left a device a stack could
be built on, so the next thing was to look at what the stack would be standing
on before building it.

There is **one** transmit descriptor and **one** frame buffer. Sending twice
means reusing both. `send` wrote the frame, published the descriptor, rang the
doorbell, and returned — and **the device is not finished when the doorbell
returns.** The next send overwrote a frame the device was still reading out
onto the segment.

Nothing had caught this, and the reason is worth recording: the probe's
exchange polls for a *reply* between sends, which hands the device all the time
it needs without anybody having asked for it. Eight exchanges passed, every
run, over a hazard that was there the whole time.

## Decision

**`send` waits for every frame it has handed over to come back before it writes
the next one.**

Not for its own frame. A caller that has handed a frame over has no further use
for the buffer, and waiting for the device to drain before returning would make
every send cost a full transmit even when nothing else is sending.

Counts are compared **by difference**, because both wrap at sixteen bits. The
issued count is incremented **after** the doorbell, so a send that refused
part-way through is not counted as outstanding — the device was never told
about it, and a wait for a frame nobody sent would never end.

A bounded wait, and `still_sending` when it runs out, because a driver that
spins forever on a device that has stopped answering is a kernel that has
stopped booting.

## Evidence

**The hazard, measured.** Nine frames handed over back to back, with the
instrumented device reporting what the used ring said at each reuse: the device
had completed **none of the nine**, and the frames outstanding at the eight
reuse points summed to 36 — which is 1+2+…+8, so it completed nothing at all
while the loop ran. Given time afterwards it completed all nine. A second run
measured 11, so the overlap varies; it was never zero.

**The guard, firing.** The device now reports how many reads of the used index
`send` spent waiting. Nine back-to-back sends, four runs:

| run | reads spent waiting |
|---|---|
| 1 | 1,861 |
| 2 | 2,285 |
| 3 | 5,887 |
| 4 | 37,935 |

Every one of those reads is a frame that would have been overwritten while the
device was still reading it. The guard reports its own exercise because a guard
that never fires and a guard that is not needed look the same from outside, and
this is the number that tells them apart. A run where nothing waited still
passes, and the check says so rather than letting a green result that did not
exercise the wait read like one that did.

**Two controls that did *not* work, and what they taught.** Setting the wait to
zero patience changed nothing when the two sends had a receive poll between
them, and changed nothing when there were only two sends back to back: in both
shapes the device had finished. Only nine sends in a tight loop reproduces it.
That is the measurement, and it is why the check sends nine.

### A flaky check, found and explained

While measuring the above, the plain smoke failed about a third of the time —
and the failures were total, never slow: the answer came on the **first** read
of the used index or not within the budget at all.

The instrumented device said why. On a failing run the used ring had
`published: 1` with `taken: 0` — the device **had** published the reply, after
the poll loop gave up. So the receive path was correct and the check's patience
was not: a budget of 4,096 looked generous and is a very short time in tight
volatile reads.

Measured across twenty runs, this backend answers either on the first read or
after **13,811 to 17,473** of them, bimodal with nothing in between. The budget
is now three orders of magnitude above the worst observed, and six consecutive
runs pass.

The lesson is the one this tree keeps relearning: a poll budget is a *duration*
written in the wrong units, and nothing says what duration it is except
measuring it.

`cargo test --package kernel --lib` passes 990 and `cargo test --package xtask`
passes 725. `cargo fmt --all --check` is clean, all three clippy runs are
silent, `tools/source_units.py verify` passes, all six djinn suites pass, all
three images build, and the probe's own three runs are unchanged.
