# ADR 0370 — Who is asking

- Status: Accepted as the model; built in pieces, and most of it is not built
- Date: 2026-12-29
- Follows: [ADR 0356](0356-half-a-channel.md)

## Context

[ADR 0356](0356-half-a-channel.md) left a channel that carries rules out and
takes nothing in, and justified that with a sentence: a serial port that
accepted commands would be an unauthenticated way to set a firewall on anything
that could reach it. True, and a local judgement standing in for a model that
does not exist. This is the model.

Anomalous treats an operating system as a harness for agents, which changes who
is at the keyboard. It does not stop people needing the machine to work the way
machines work — **a system nobody can get into the ordinary way is a system
people cannot use**, and the ordinary ways are not going to be given up because
the architecture is new.

## The thing the serial port got wrong

Not that it carried commands. **That a command arriving there had no author.**
Nothing it said could be attributed, scoped or revoked, so the only safe answer
was to accept nothing.

That is the same shape as [ADR 0353](0353-rules-an-order-and-a-default.md) one
level up. There, a packet is asked two questions in order: is it *wanted*
(policy), and can anything *act* on it (capability). Here, a request is asked:
**whose is it**, and then **what may that party do**. A transport stops being a
trust boundary and becomes a transport with a party attached.

The kernel already says the governing half of this, about table slots:

> Possessing an identity is not authority.
>
> — `kernel/src/identity.rs`

## Decisions

### Every way in has a party

Including the ones that have no way to prove anything. The party of an
unauthenticated wire is **nobody**, and nobody can read and cannot write. That
is what `writable: false` already is — the same artifact, now with a reason that
generalises rather than a judgement about serial ports.

It also gives devs most of what they actually want from a serial console, which
is **somewhere to look when the interface is dead**, at no new risk.

### Owner, agent, guest — as grant-sets, not a ladder

- **Owner** installs the machine and is established once, through the first-run
  wizard, with presence proved. The default party.
- **Agent** is a first-class user of this system rather than a lesser one, and
  needs its own answer rather than the owner's with pieces removed.
- **Guest** is limited and sandboxed.

These are **default sets of grants**, not rungs. A rung invites the question
"how do I get to the next one", which is the question root exists to answer
badly.

### Root dissolves into three separate answers

Root was needed for three unrelated things, and merging them is what made it a
liability:

1. **Own the hardware.** The kernel owns it. There is no user to represent it
   and no replacement needed — this one is simply gone.
2. **Override policy.** Grants, below.
3. **Recover a broken machine.** Its own answer, below.

So "root is not a thing on Anomalous" is precise rather than a slogan: three
uses, three answers, none of them a user with everything.

### Grants, not a weaker root

Root's fault is not power. It is that power is **ambient**: once you are root
everything you touch is root-authorized, and nothing records which act you
meant. So authority attaches to **acts**, not parties. A grant names:

- the **act class** it permits,
- the **scope** it permits it over,
- an **expiry**.

Every act taken under a grant is attributable to that grant. Revoking is one
act, rather than auditing everything that happened since.

This is not sudo, in three ways worth being able to state:

| | sudo | a grant |
|---|---|---|
| what is elevated | a party, ambiently, for a command | one act class, over one scope |
| consequence | a sudo to edit a firewall can also read the disk | it cannot |
| the authority | a password: copyable and delegable without the owner knowing | a presence proof, or a signature over named terms |
| the timeout | a convenience | a bound |

### An agent never asks and receives

Agents are why this system exists, and an agent is at once the party **least**
able to prove presence and **most** able to be talked into acting by text it has
just read. **An agent must never be able to request its own escalation**, because
a prompt-injected agent would ask, politely and plausibly. The owner grants.

The same conclusion was reached independently from the other end of the stack,
in Antimatter's `lambda/core/policy.ts`: `attended` carries almost all of the
policy, because a person who can see what is happening can stop it and an
unattended agent at three in the morning cannot be stopped by anyone. That is
reusable as it stands.

### The owner store, and why it is not only for grants

A **presented token** carrying signed grants, and the other things an owner
would lose with the machine: keys, settings, what a reinstall would otherwise
destroy. Backing up grants alone would be building the hard part and leaving the
useful part out.

**The medium is not the design.** A USB stick is what this is today. Internal
HID tags, injected into the hand, are a thing to expect rather than to be
surprised by, and the design is about **what is presented and how it is
checked** — not about what it is presented from. Nothing in the model should
have to change when the stick becomes an implant.

Dongle-bound identity is unpopular and inconvenient. It is also why iLok is
still standing in music software: it is about as good as this gets, and the
alternative is a secret that can be copied. **Said plainly rather than sold:** a
thing you must carry is a genuine cost to the person carrying it, and it is the
only mechanism here that answers "are you who you say you are" without trusting
something copyable.

### Signed grants, not bearer tokens

If the token **holds** the authority then whoever holds the token is the owner,
and "physical access to the machine" has merely become "physical access to the
stick". Better — a stick lives in a safe, travels separately, can be revoked —
but still bearer.

So the token carries a **signed grant**: the machine holds the public key, and
the signature covers **this machine's identity, this act class, this scope, this
expiry**. A stolen token is then useful only on the machine it names and only for
what it names. Small to implement, and the whole difference between a key and a
key-shaped file.

### Recovery can be checked after all

An earlier draft of this argument held that a machine which will not boot cannot
check a grant. That is only true when the grant lives inside the broken thing.
Firmware reads the system partition before any of this kernel runs, so **a grant
presented at boot is checkable pre-OS**, and recovery becomes an instance of
this model rather than an exception to it.

**Replay is the hard part**, and it is specific to recovery: a recovery grant is
used exactly when the machine cannot reliably remember having honoured one, and
counters and nonces need the persistence that is broken. Two answers, and the
second is the baseline:

- Bind to a **firmware challenge** — a monotonic counter or an authenticated
  variable. Clean, and it inherits the firmware's quality, which is uneven
  across vendors. **To be measured on the target boards, not assumed.**
- **Bound the blast radius.** A recovery grant authorizes *recovery*: it reaches
  a repair surface and nothing else. Anything further needs a fresh,
  presence-proved grant. Replayed a thousand times it still only ever reaches
  the repair surface.

The second needs no firmware assumptions and survives a bad implementation. The
first is hardening to add once measured, never the thing the design rests on.

### No silent fallback, in either direction

The store is optional, so a machine has two very different recovery postures,
and **they must not look the same**.

- **With no store, recovery must not quietly become unconditional.** An attacker
  does not defeat an optional protection; they arrive at a machine that never
  opted in, or pull the token out. The fallback is the visible, owner-notified
  unconditional recovery — never a quiet one.
- **With a store, the machine refuses to fall back.** Otherwise "I forgot my
  token" and "I stole this laptop" are the same request, and the machine grants
  both.

This is [ADR 0353](0353-rules-an-order-and-a-default.md)'s rule again: a thing
that reports confidently and wrongly is worse than one that says nothing.

So it is surfaced in three places, not one: the **boot menu** states the posture
every boot rather than only when something is wrong; the **owner's settings**
show whether a store is configured and when it was last verified; and a
**recovered machine says so on next boot** — under which grant, or without one.
The third is the one that gets forgotten, and the one that makes the optional
posture tolerable.

### Restoring identity is not performing a recovery

Using a grant to make one repair is narrow. **Restoring owner identity**, after
a reinstall or a board swap, is *become the owner* — the most powerful act the
machine has. If that is a file copy then the token is a master key and this is
bearer tokens with extra steps.

So a restore **re-runs enrolment**: the token proves the owner *authorized* a
restore, and the person in front of the machine still has to prove they are the
owner.

### The boot menu grants nothing

It is a **boot utility menu** that will accumulate other jobs, and one rule
holds whatever else lands there: **it must not be able to grant any authority.**
It *presents* a grant; the machine checks it. The check stays in the part that
cannot be re-skinned.

Whatever renders it runs before this system's protections exist, which makes it
the most privileged interface here. It should therefore do **less** than the
desktop, not more. Pretty is a real goal and it is second.

## What is not built

Most of this. Named so the model is not mistaken for a mechanism:

- **Nothing persists.** Grants have nowhere to live across a restart; the
  firewall's own rules do not survive one either. Persistence is upstream of all
  of this.
- **There is no signature primitive in this kernel.** `sha2` is a dependency but
  it is optional, enabled only by particular test features, and it is a hash
  rather than a signature; `linux_loader_source.rs` records in as many words
  that firmware bytes arrive with "no cryptographic signature or
  authentication". **Choosing one is its own decision with its own ADR, and it
  will not be hand-rolled in passing on the way to a settings pane.**
- No first-run wizard, no biometric enrolment, no store format, no boot menu.
- The firmware counter question above is open and is a measurement.

## What is built, in this commit

The first piece that can be built honestly without any of the above: **a grant
document and every check on it that is not the signature.** The signature is a
boundary that refuses, so nothing can mistake an unchecked grant for a checked
one. See [ADR 0371](0371-a-grant-that-refuses-itself.md).
