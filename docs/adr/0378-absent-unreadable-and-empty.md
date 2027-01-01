# ADR 0378 — Absent, unreadable, and empty

- Status: Accepted; the envelope and its three-way answer, committed to no device
- Date: 2026-12-30
- Follows: [ADR 0371](0371-a-grant-that-refuses-itself.md)

## Context

[ADR 0371](0371-a-grant-that-refuses-itself.md) ended by naming persistence as
upstream of everything: a grant has nowhere to live across a restart, and the
firewall's rules go back to what the boot path sets every time.

## What was found by looking, before deciding anything

- **There is a real block device.** `native_storage_device.rs` drives PIO ATA
  on the secondary channel in 512-byte sectors.
- **It may not be generalised.** [ADR 0063](0063-prove-native-durable-document-storage.md)
  is explicit: "The capacities of this proof cannot become filesystem, naming,
  path, or application-wide limits."
- **The storage direction is accepted and unbuilt.**
  [ADR 0184](0184-one-root-and-tagged-files.md) and
  [ADR 0062](0062-design-native-object-filesystem.md), with
  `specs/system/filesystem.md`, set one root and tagged files — and freeze **no
  disk layout, identifier encoding or integrity algorithm**.

So the thing to build is the piece that needs none of that, and nothing here
freezes a disk format or reaches a device. **This is framing in memory.** Where
a record is committed, and what its body means, are separate decisions this does
not take.

## Decision

A framed record: a magic, a format version, a body length, a sum, and an opaque
body, at most 512 bytes all told. Reading one answers **three** ways, not two.

| answer | means | what a caller should do |
|---|---|---|
| `nothing` | never written | a fresh machine; the boot defaults are right |
| `unreadable(why)` | written, and wrong | something is broken; tell the owner |
| `settings(body)` | framed correctly, format known | use it |

### The middle one is the whole point

**Collapsing `unreadable` into `nothing` is the fault this arc keeps finding.**
The firewall pane already has the same rule from the other end: an unreadable
report is not an empty policy, because showing no rules reads as "nothing is
allowed" — the most reassuring thing a broken display can say and among the
least likely to be true.

A machine that cannot read its own settings must not quietly behave as though it
never had any. For a firewall that is the difference between *fresh machine, use
the defaults* and *something is wrong, say so*.

And `settings(b"")` is a fourth thing again: **the owner decided nothing in
particular**, which is a decision, and not the same as a machine that has never
been set up. Tested as such.

### A later format is refused rather than read hopefully

A format this kernel does not know is a format whose fields are not where this
one would look. Reading it anyway is how settings become **silently wrong**
rather than loudly absent.

An *earlier* format is not refused for being earlier — refusing one would make
every upgrade lose the settings it was supposed to carry forward.

### Zero is read as nothing, and the ambiguity is named

A region never written and a region a failure filled with zeroes read
identically: all zeroes carries no magic to disagree with and no sum to fail. No
framing fixes that. Telling them apart needs **a device that can say whether a
region was ever written**, which is a question about storage, not about this
format.

Zero is read as `nothing` rather than as corruption because a fresh machine is
the common case by a wide margin, and **reporting a brand-new machine as broken
would teach everybody to ignore the report** — worse than the ambiguity.

### Bytes past the record do not belong to it

Found by a failing test that was itself wrong: a byte flipped past the end of a
fifteen-byte record did not disturb it, correctly, because a record declares its
own length.

That is not a detail. **Writing a short record over a longer one leaves the old
tail behind**, and if the tail were under the sum then every rewrite that shrank
the settings would produce an unreadable record — settings lost by saving them.
Now pinned by a test of its own.

### What the sum does and does not do

It catches a torn write. It does not catch a forgery: it is the internet
checksum, which that module's own notes call weak, and **anybody who can write
the region can write a correct sum over whatever they like.** Settings that must
resist an attacker need a signature, and
[ADR 0371](0371-a-grant-that-refuses-itself.md) records that there is no
signature primitive here.

`internet_checksum::checksum` is now reachable outside `arch` rather than
reimplemented. Its own notes say the arithmetic is easy to get wrong and
invisible when wrong; two implementations would be two chances to get it wrong.

## The controls

| control | result |
|---|---|
| `unreadable` collapsed into `nothing` | 2 tests fail, one reporting **"a torn record read as fresh"** |
| a later format read instead of refused | 1 test fails |
| the sum covering only the header | 4 tests fail, naming the body byte that went unnoticed |

Every body byte is flipped in turn and each must be noticed; every header byte
but the sum's own field likewise.

## What this does not do

- **It reaches no device.** Nothing writes or reads a record anywhere, and
  choosing where is a separate decision that has to respect
  [ADR 0063](0063-prove-native-durable-document-storage.md)'s prohibition and
  [ADR 0184](0184-one-root-and-tagged-files.md)'s direction.
- **It freezes no disk format.** The envelope is in memory; committing one to a
  medium is where a format decision would be made, and it is not made here.
- **The body is opaque.** Encoding the firewall's rules or a grant into it is
  its own brick, and that is where the content format gets argued.
- Nothing is torn-write *safe*: detecting a torn write is not surviving one,
  which wants two records and an order to write them in.

`cargo test --package kernel --lib` passes 1229 (up 16). fmt clean; three kernel
builds and five clippy runs silent, each run as its own command; three fewer
warnings in the test build than the baseline and none added. Pins verify, all
six djinn suites pass, all three images build, virtio probe ×3, plain ×6 and
idle ×6 pass.
