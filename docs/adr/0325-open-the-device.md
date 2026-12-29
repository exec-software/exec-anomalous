# ADR 0325 — Open the device

- Status: Accepted; the device brings itself up, and the probe only measures
- Date: 2026-12-29
- Follows: [ADR 0324](0324-a-device-a-stack-can-speak-to.md)

## Context

[ADR 0324](0324-a-device-a-stack-can-speak-to.md) gave the device `send` and
`receive` and said plainly what it was not: it could not bring a device up, so
it could only speak for one the probe had already started. That is half an
interface. A caller outside the probe had nothing to call, which was the whole
problem 0324 set out to fix and only half fixed.

## Decision

`open` takes a found device and returns one that can be spoken to.

**It returns a record whether or not it worked.** Every stage of bringing a
device up is worth knowing about even when a later one fails, and the device
comes back only when every stage succeeded: a half-open device is not something
to hand a caller and leave them to check.

**It does not find the device.** Enumerating a bus and negotiating features
belong to whatever knows about buses; a network device is in no position to do
either and is handed a configuration region somebody else established. The
input is a `found` — a set of places and numbers — because a device should not
know how it was found. `open` is generic over configuration-space access for
the same reason.

**The order inside it is not rearrangeable**, and the comments say so: the
queue's memory is taken and cleared, the queue is installed and the device
confirms it, and only *then* is the device allowed to reach memory at all.
Granting that earlier would point a device at a queue that is not there yet.

**Two things moved out of the probe that were never the probe's.**
`mapped_common` — the concrete common-configuration structure — now has its own
module. It could not go in `virtio_device`, whose own documentation says
nothing in it maps a region, which is what lets the handshake be exercised
against a recorded device with no hardware; putting it there would contradict
that module's reason for being abstract. Leaving it in the probe would mean a
second driver writes it again.

**The record is copied into the report by destructuring it**, not field by
field. A field added to the record and not copied across now fails to compile.
Read field by field it would have read as a zero in the report, and the
verification would have believed it.

## Consequences

The probe is **432 lines shorter**: 209 inserted, 641 deleted. Together with
0324 it has lost 621 lines across the two, while the device gained an
interface and a way in. What remains in the probe is discovery, the handshake,
and measurement — which is what a probe is.

`open` is still behind the probe's feature. Nothing in a plain kernel build
calls it yet, because there is nothing for it to serve; the point of this brick
is that there is now something to call when there is.

## Evidence

**Every live check still passes, unchanged**, over three runs: 8 of 8
exchanges over 4 buffers with 4 reuses, the echo answered, the address granted,
1500 bytes of a file read in 3 blocks summing to 51660. The bring-up now runs
inside `open` and reports the same numbers it did when it ran in the probe,
which is what says the move was a move.

**A control on the destructure.** A field added to the record without being
copied produces `pattern does not mention field`, so the tripwire is a tripwire
and not a comment.

### Three mistakes this brick made, and what caught each

Recorded because the pattern is more useful than the fixes.

**A silent no-op.** The first attempt to insert `open` found no anchor and
changed nothing, and the next build failed on symbols that were never moved
rather than on the move itself. Insertions are now asserted to have changed the
file. This is the second time in two days that an edit which quietly did
nothing cost more than an edit which failed loudly.

**Four report fields were dropped** in porting the exchange, and only one of
them — `receive_completed` — showed up as a failing check. The other three were
found by diffing the fields the old and new code wrote. One of those,
`receive_descriptor`, mattered: without it the reuse count was keyed on a
*count* of completions rather than on which buffer the device actually chose,
and the device does not choose them in order. A measurement that cannot be
worked out by counting was being worked out by counting.

**A constant matched where a binding was meant.** `driver_ok` is both a field
of the record and a status bit this module imports, and in a pattern the name
matches the constant. This is the third appearance of that family of mistake in
this work; the binding is now named for what it is and says why.

`cargo test --package kernel --lib` passes 985 and `cargo test --package xtask`
passes 707. `cargo fmt --all --check` is clean, all three clippy runs are
silent, `tools/source_units.py verify` passes, the djinn suites pass and both
images build.
