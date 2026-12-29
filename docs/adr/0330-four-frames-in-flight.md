# ADR 0330 — Four frames in flight

- Status: Accepted; a burst does not wait out each frame before the next
- Date: 2026-12-29
- Follows: [ADR 0329](0329-the-device-is-not-done-when-the-doorbell-returns.md)

## Context

[ADR 0329](0329-the-device-is-not-done-when-the-doorbell-returns.md) stopped
`send` from overwriting a frame the device was still reading, by waiting for
it. With one frame buffer, that wait is **every send after the first**: each
one waits out the whole of the transmit before it.

Two things were worth measuring before building anything on top, and this
records both.

## Decision

**Four frames in flight, not one.** One descriptor per frame, each over its own
frame, described and not offered. `send` takes the next slot in turn and waits
only when *every* slot is outstanding.

Four, matching the receive side. Not because four is right for anything in
particular — it is the smallest number that makes a burst a burst rather than a
queue of one, and raising it is a change whose effect can be measured when
something wants to send more than four frames without stopping.

`send` now writes the length into **this slot's** descriptor. Writing it into
descriptor zero, as it did when zero was the only one, would have the device
transmit whatever that slot last held.

## Evidence

Sixty-four frames handed over back to back, counting the reads of the used
index spent waiting for a slot. One slot against four, same build, same
backend:

| | one slot (6 runs) | four slots (9 runs) |
|---|---|---|
| median | ~34,800 | **2,288** |
| best | 33,287 | **343** |
| worst | 131,083 | 43,645 |

The best case is the number that says what changed. With one slot the
*minimum* over six runs was 33,287: there is no run in which waiting is cheap,
because the wait is structural. With four it is 343. The worst case is only
three times better, and that is the honest shape of it — when the device is
behind, four slots fill as fast as one and the wait is the device's, not the
driver's.

### What this did *not* find, which is worth as much

**The receive queue never dropped a frame, and that is not a property of this
driver.** Sixty-four answers arrived into four buffers, all sixty-four, every
run. Before concluding the refill is sound, the obvious test was to exhaust it:
there is none to be had here, because a user-mode backend applies back-pressure
rather than dropping. So no buffer was added, because the effect of adding one
could not be measured, and "this driver does not lose frames" is **not
established** — only that this backend does not make it.

What *is* established, and is a claim about the driver: more frames came back
than the queue has buffers. A queue that never gave a buffer back could not
report a fifth frame however many were sent to it. The check asserts that and
not the count, deliberately — how many answers a segment chooses to send is its
business.

### Two checks that failed for their own reasons

**The probe's transmit check broke, correctly.** It asserted the device
finished descriptor 0 *and no other*, which was true while one frame was
offered and stopped being true the moment four could be outstanding. It failed
before anything else noticed, which is a check doing its job; it now asserts
the descriptor is one of the four offered.

**The drain's patience cost the run.** Reading until the segment had been quiet
for the full budget took most of the fifteen seconds QEMU is given, and
occasionally all of it — a check failing on its own patience rather than on
anything the kernel did. Waiting for the *first* answer and waiting for the
*next* are two different waits: one is the segment deciding to answer, the
other is the gap between answers it has already decided to send. Separating
them cut the drain from 16.7 million reads to 1.05 million, with all
sixty-four frames still arriving, and eight consecutive runs pass.

`cargo test --package kernel --lib` passes 990 and `cargo test --package xtask`
passes 727. `cargo fmt --all --check` is clean, all three clippy runs are
silent, `tools/source_units.py verify` passes, all six djinn suites pass, all
three images build, and the probe's three runs pass against the updated check.
