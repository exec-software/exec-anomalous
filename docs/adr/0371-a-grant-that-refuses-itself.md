# ADR 0371 — A grant that refuses itself

- Status: Accepted; the document and every check that can be made, and no grant is honoured
- Date: 2026-12-29
- Follows: [ADR 0370](0370-who-is-asking.md)

## Context

[ADR 0370](0370-who-is-asking.md) is a model with almost nothing built under
it. This is the first piece that can be built honestly: a grant document, and
every check on one that does not need machinery this kernel lacks.

## Decision

`kernel/src/grant.rs`. A grant names a party, an act class, the machine it was
written for, an expiry, and a signature. `honour` either returns the act or says
why not, in named terms.

### It cannot return `Ok`, and that is the deliverable

Two of the checks cannot be made here, and both were established by looking
rather than by assuming:

- **The signature.** There is no signature primitive in this kernel. `sha2` is a
  dependency, but it is optional — enabled only by particular test features —
  and a hash is not a signature. `linux_loader_source.rs` already records that
  firmware bytes arrive with "no cryptographic signature or authentication".
- **The expiry.** `kernel/src/time.rs` offers a `monotonic_instant` tied to a
  timebase **generation**: ticks since this boot, under an identity that does
  not survive a restart. A grant is written before boot and carries an absolute
  moment. **There is no wall clock here to compare it against**, and comparing
  an absolute moment to the time since this boot would be comparing it to a
  number that says nothing about whether it has expired.

Both refuse. A grant is honoured only when every check says yes, so **no grant
is honoured at all today** — including a perfectly formed one, for this machine,
for the owner, for something this build can do, expiring a thousand years from
now.

That is not a limitation being documented. It is the thing being built: a
refusal that cannot be removed by accident.

### The order of the checks

What can be **decided** is asked before what cannot. Asked the other way round,
every grant would come back `signature_unchecked` and one written for somebody
else's machine would never be seen for what it is. **A refusal that names the
real problem is worth more than one that names the first problem.**

So: the machine, then the party, then the capability, then the two that are
merely unavailable.

### A grant cannot build the thing it authorises

[ADR 0353](0353-rules-an-order-and-a-default.md)'s pin, one level up. There a
rule may say a packet is *wanted* but never that anything can *act* on one. Here
a grant may say an act is wanted, and **a grant to recover does not build a
repair surface.** Nothing in this build reaches one, so `can_do::as_built()`
says `recover: false` and even the owner's recovery grant is refused by
capability — not by the signature, and not by politeness.

### Two refusals that are judgements rather than gaps

- **`nobody` cannot hold a grant.** A party that can prove nothing cannot have
  authority delegated to it. This is the serial port's case and the answer to it.
- **Recovery is owner-only.** Granting a guest the power to reach a repair
  surface is not a narrower version of anything; it is incoherent.

## The controls

| control | result |
|---|---|
| somebody implements the signature and nothing else | the tests fail, reporting **`Err(expiry_unjudgeable)`** |
| somebody implements both | **five tests fail**, `no_grant_is_honoured_in_this_kernel` among them |

The first is the one worth having. A signature primitive arriving does not make
an expiry judgeable, and without this the grant checks would have started
honouring grants whose expiry still could not be judged, with nothing saying so.
Instead the failure **names the remaining hole**.

The second is the tripwire: the day both exist, a human has to come and read
this file before any grant is honoured. That is deliberate, and the tests say so
in their own text rather than only here.

Separately, the expiry and the signature are each filled with several different
values and the answer must not change — because an answer that changed would
mean something read a field this kernel cannot judge.

## What is not built

Everything else in [ADR 0370](0370-who-is-asking.md): no store, no presentation,
no persistence, no enrolment, no boot menu, no first-run wizard. Nothing reads a
grant from anywhere, and nothing constructs one outside a test — `honour` is
called by no shipped path, which is why the module carries no live counters.

The signature primitive is its own decision and its own ADR. **It will not be
hand-rolled in passing**, and the placeholder length here is sized for the likely
choice rather than being that choice.

`cargo test --package kernel --lib` passes 1213 (up 11). fmt clean; three kernel
builds and five clippy runs silent, each run as its own command. Pins verify,
all six djinn suites pass, all three images build, virtio probe ×3, plain ×6 and
idle ×6 pass.
