# ADR 0379 — Two copies, and an order to write them in

- Status: Accepted; the pair and the write rule, committed to no device. The slot rule and the acceptance of non-consecutive sequences are revised by [ADR 0380](0380-the-slot-is-not-a-decision.md), which adopts `native_conversation_store`'s parity derivation and adjacency check.
- Date: 2026-12-30
- Follows: [ADR 0378](0378-absent-unreadable-and-empty.md)

## Context

[ADR 0378](0378-absent-unreadable-and-empty.md) framed a record that says
whether it is intact, and closed by naming its own limit: **detecting a torn
write is not surviving one.** A record that fails its own sum is a record that
is gone, and if it was the only copy then so are the settings — the machine
comes up having forgotten the firewall it was told to run.

## Decision

Two copies, and one rule.

### A write goes to the copy that is not in use

Then a write interrupted at the worst possible moment destroys the copy nobody
was relying on, and the one the machine would actually read is untouched.

**Writing to the copy in use is the obvious implementation** — overwrite the
thing you just read — and it is the one that loses settings. So
`where_to_write` returns the slot, and a caller that asks cannot get the order
wrong.

**A caller that does not ask still can.** Nothing here does the writing, so
nothing here can enforce it. That is a real limit of this module rather than a
thing to gloss: when a device arrives, the writing path has to be the only way
to write, and has to ask.

### The sequence number lives in the header, under the sum

Reading the pair means telling two copies apart, which needs a number that says
which is later. Outside the sum, a torn write could corrupt that number without
anything noticing, and **the reader would choose the wrong copy while every
check it made said the record was fine.**

Sixty-four bits, because a counter that cannot wrap in the lifetime of the
hardware is simpler than arithmetic that handles wrapping, and that arithmetic
is famously easy to get wrong. It saturates rather than wraps: a sequence that
wrapped would make the oldest copy look like the newest, which is the one thing
the number exists to prevent.

Nothing has ever committed a record to any medium — verified by searching for
callers, of which there are none — so extending the format breaks nothing, and
the version is **not** bumped performatively.

### Surviving on one copy is a state worth reporting

When one half is torn and the other is fine, the machine works, and **has no
redundancy left.** If nothing says so it runs that way until the second half
fails too, and then the settings are gone with no warning ever having been
given. So a good read still reports a broken other half.

### What the pair answers

| first | second | answer |
|---|---|---|
| blank | blank | `nothing` — never written |
| readable | readable | the later sequence, from that slot |
| readable | blank | the readable one; **not** "degraded" — a never-written copy is not a broken one |
| readable | torn | **the readable one, and the other half reported broken** |
| torn | blank | `unreadable` — something was written here and it is gone |
| torn | torn | `unreadable`, naming both |
| same sequence, same body | | fine — a rewrite, or a repair that filled the broken half back in |
| same sequence, different body | | **refused** |

That last row is the one judgement worth arguing about. Two copies claiming to
be the same write and holding different things: one is a lie and **nothing here
can say which**, because the sequence is the only evidence of order and both
present the same evidence. Choosing by slot would make the machine's settings
depend on which half the writer happened to reach first, silently.

"Torn against blank" is [ADR 0378](0378-absent-unreadable-and-empty.md)'s
collapse one level up — a machine reporting that as fresh would quietly come up
on the boot defaults having lost what the owner decided.

## The controls

| control | result |
|---|---|
| write to the copy **in use** | 4 tests fail, one reporting **"round 1 wrote over the copy in use"** |
| a torn half loses the whole pair | 2 fail |
| surviving on one copy not reported | 2 fail, one reporting **"surviving on one copy went unreported"** |
| the comparison inverted, so the earlier copy wins | 4 fail |
| a torn copy against a blank one read as fresh | 1 fails: **"a torn pair read as fresh"** |

One test walks six writes through the mechanism as a caller would and checks
that no write ever lands on the copy being read; another simulates the failure
the rule is for — a record in flight left a smear, the machine restarts — and
asserts the settings came back.

## A test helper that was wrong, again

The tear helper flipped the *second* body byte, which for a one-byte body lands
past the end of the record and tears nothing: the record stayed valid and the
test expecting a failure was itself at fault — exactly as
[ADR 0378](0378-absent-unreadable-and-empty.md)'s
`bytes_past_the_record_do_not_belong_to_it` says it should be. That is the
second time in two bricks that **a test asserting a failure did not produce
one**, so the helper now checks that the record it returns really is torn
before any test relies on it.

## What this does not do

- **It reaches no device.** Two regions of memory, handed in. Where they live
  is still the open decision, and still bound by
  [ADR 0063](0063-prove-native-durable-document-storage.md)'s prohibition.
- **It cannot enforce the write order**, as above.
- **It assumes a torn write is detected, not that it is contained.** A device
  that reorders or partially commits across both copies at once would defeat
  this, and whether the ATA path can do that is a measurement to take, not an
  assumption to make.
- The body is still opaque: nothing yet encodes a firewall rule or a grant.

`cargo test --package kernel --lib` passes 1246 (up 17). fmt clean; three kernel
builds and five clippy runs silent, each as its own command; three fewer
warnings in the test build than baseline and none added. Pins verify, six djinn
suites pass, three images build, virtio probe ×3, plain ×6 and idle ×6 pass.
