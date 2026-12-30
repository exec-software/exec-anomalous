# ADR 0384 — The slot is not a decision

- Status: Accepted; revises [ADR 0379](0379-two-copies-and-an-order.md) before it has a caller
- Date: 2026-12-30
- Follows: [ADR 0379](0379-two-copies-and-an-order.md)

## Context

[ADR 0379](0379-two-copies-and-an-order.md) built a pair of settings records
and wrote up a limit it said could not be closed:

> A caller that does not ask still can [get the order wrong]. Nothing here does
> the writing, so nothing here can enforce it.

Then, looking at `native_storage_device.rs` to find out where a record might
live, I read the module next to it. **`native_conversation_store` has had a
better version of this mechanism all along.**

## What the store next door already knew

Two things, both of which this adopts.

### The slot comes from the generation's parity

```rust
fn start(self, format: &layout) -> usize {
    1 + ((self.generation - 1) % 2) as usize * (format.data_sectors + 1)
}
```

Where a record goes is not a decision taken beside the sequence number. It is a
**function of** the sequence number. So there is one source of truth about where
a record belongs instead of two that can disagree.

### Two intact records must be consecutive

```rust
// Two well-formed publication records must belong to consecutive
// generations. A torn replacement may leave an old marker on a new body.
if first.generation.abs_diff(second.generation) != 1 {
    return Err(error::corrupt);
}
```

0379 accepted any pair and took the higher. Under a strict alternation that is
too generous: the two copies always hold consecutive writes, so **a gap is
evidence of a fault rather than of history.**

## Decision

Adopt both, and credit them.

- `slot_for(sequence)` — even sequences in the first copy, odd in the second.
  `where_to_write` is now `slot_for(next_sequence(…))`.
- A record whose position disagrees with its sequence is
  `in_the_wrong_place` — a new, detectable fault.
- Two intact records that are not consecutive are
  `sequences_do_not_follow`.
- A misplaced record is **not** survivable the way a torn one is. A torn copy
  means a write was interrupted; a misplaced copy means something wrote
  without asking, and what else it wrote is unknown — so the intact half is
  not evidence that the machine is sound.

Because the alternation now makes consecutive copies differ in parity, 0379's
"same sequence in both copies" case cannot arise: two records with equal
sequences would belong to the same copy, and one of them is therefore in the
wrong place and caught as such. That branch, and the test asserting equal
copies were harmless, are gone. Repair is no longer a special case either —
rewriting a lost half is an ordinary write with the next sequence.

## A claim of mine that a control falsified

The first draft of this said the derivation made the alternation unforgeable. A
control replaced `slot_for(next_sequence(…))` with 0379's "the copy opposite the
one in use" — and **all eighteen tests still passed.**

They are equivalent, provably, for every pair that reads: `read_one` rejects a
record whose parity disagrees with its slot, so the copy in use always holds the
sequence its parity demands, so the opposite copy is always where the next
sequence belongs.

**Deriving the slot therefore buys no behaviour by itself.** It removes a second
source of truth, which is worth having, and that is all. What is new is the
other half — a misplaced record is **detected on read**. A caller can still
write to the wrong copy; it can no longer do so unnoticed.

That is a weaker claim than the one I started to write, and it is the true one.
The module's own notes now say so, so the next reader does not inherit the
overstatement. A control that cannot fail has told you something about the claim,
not about the code.

## The controls

| control | result |
|---|---|
| the slot stops following the sequence | **all 18 pass** — the equivalence above |
| the read-side parity check removed | 1 fails |
| non-consecutive sequences accepted | 1 fails |
| a misplaced record treated as survivable | 1 fails |

0379's controls still hold: writing to the copy in use fails the walk-through
test, a torn half losing the pair fails, unreported degradation fails, an
inverted comparison fails, and a torn copy read as fresh fails.

## Why this is a revision and not a correction notice

Nothing calls either module yet: there is no device, so no stored settings
exist anywhere to migrate, and the format can still change freely. Had this
shipped with a caller, the same finding would have been a migration rather than
an edit.

## What this does not do

Everything 0379 left open stays open — no device, no frozen format, an opaque
body, and a torn write that is **detected rather than contained**, which remains
a measurement to take against the real ATA path rather than an assumption.

`cargo test --package kernel --lib` passes 1254. fmt clean; three kernel builds
and five clippy runs silent, each as its own command; no warnings added. Pins
verify, six djinn suites pass, three images build, virtio probe ×3, plain ×6 and
idle ×6 pass.
