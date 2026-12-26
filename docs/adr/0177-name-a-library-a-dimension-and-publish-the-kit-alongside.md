# 0177: Name a library a dimension, and publish the kit alongside the system

- Status: Accepted
- Date: 2026-12-23
- Supersedes: none
- Superseded by: none
- Related: ADR 0172 (gigarepo layout and the grimoire term), ADR 0173 (canon), ADR 0176 (rites for the links)

## Context

Anomalous has no public developer-facing interface. The kernel's rites are
declared in `anomalous-abi`, the ABI numbers move when the kernel moves, and
the only programs reaching any of it are vessels inside this tree. Somebody
outside the organization has nothing to build against, and nothing describing
what the system lets them say.

Two problems follow from waiting, and they compound:

**A kit reconstructed afterwards is a kit that documents the wrong thing.** The
reasoning behind an interface is lost between deciding it and shipping it, and
what gets written down later is the shape of the code rather than the question
it answers. ADR 0176 is a case in point: the useful fact about `port_declare`
is not its number or its payload struct, it is that holding it does *not* let a
program widen what it may offer. Nobody reading the ABI six months from now
recovers that.

**Reach decays silently.** Something declared, enabled, tested and unreachable
reads exactly like something that works. That has now happened seven times in
this line of work — most recently `Escalation::stage` in the Lambda attention
model, declared since the model was written and consumed by nothing. A kit
written after the fact inherits every one of those as though it were a feature.

Separately, the vocabulary has a gap the term `grimoire` does not fill. ADR
0172 defined **grimoire** as "library (static or dynamic): linked code other
artifacts bind against, carrying no execution authority of its own". That is
accurate and it is static. It has no verb. A developer does not *grimoire* a
library — and on a system where capability is discovered at run time rather
than fixed at compile time, the act of acquiring capability is the part that
needed a name.

## Decision

### 1. A library is a dimension

**Dimension** is the Anomalous term for a collection of APIs and code that a
program enters to gain capability. It covers library, framework and SDK,
static and dynamic, and replaces all three.

The verbs are the reason:

```text
open a dimension      bind it, reflect over it, load it at run time
close a dimension     release it, and everything reached through it
```

You open a dimension and what it describes becomes sayable; you close it and
it stops being sayable. A library is a book you read from; a dimension is a
space you enter and leave. Reflection is constitutive rather than an added
feature: what a program may say after opening one is discoverable at run time.

It also follows the shape architecture. Data here is a shape rather than a pile
of individual units, and the question worth asking of a thing is what it gives
you and where else it can be used. A dimension is that applied to capability —
a region of what can be said, not a list of symbols to link against.

**Dimension supersedes grimoire as the term.** The nomenclature register is
updated; `grimoire` stays in it marked as superseded, because nothing is ever
fully retired.

**The category is not renamed.** `exec-anomalous-grimoire-<name>` and the
`grimoire/<name>/` submodule path stay as they are. Two live repositories sit
under that category and renaming it moves repositories and breaks submodule
paths — mechanical work with a blast radius, deliberately not bundled with a
vocabulary decision. Until that happens the term is `dimension` and the
category is `grimoire`, and both the register and the kit's own standards page
say so rather than leaving the contradiction unmarked.

### 2. The kit is a repository, created now

**`exec-software/exec-anomalous-dimension`**, public, MIT, scaffolded from
`exec-anomalous-canon-template` with its history started fresh — the template
is private and its commit messages are internal.

It is named against the ADR 0172 scheme, with no category, on purpose: the kit
is not one library among others, it is the public face of all of them.

Ambition is the Windows SDK rather than Linux headers — tools, records and
explanation as well as declarations. Each dimension is a directory under
`code/`, carrying its own manifest, its interfaces in Ny, Matrix or both, and
the records that say why it is shaped as it is.

### 3. A dimension states its reach

Every manifest splits what it offers into `reach.proven` — performed by the
running system with proofs behind it — and `reach.specified` — declared and
implemented but not yet reachable from anything shipped.

This is the convention that makes the kit honest, and it exists because of the
seven-times problem above. A developer must never have to discover by trying
that an interface has nowhere to be called from.

### 4. A dimension publishes reach, not layout

No dimension publishes operation numbers, right bits or payload kinds. Those
live in `anomalous-abi` and are unstable by intent: the three link operations
took numbers 9, 10 and 11 this month, and `rite_payload_kind::is_known`
widened from `0..=10` to `0..=15` in the same change.

What a dimension supplies is the ability to reach the system, not bindings to
its layout — the position `vessels/anomalous-ny-vessel/vessel.ny` already
takes, and a further reason the word is *open* rather than *link*.

### 5. Standing rule: build the kit as the work happens

**A capability is not finished when the system can perform it. It is finished
when somebody outside this organization can reach it.**

Any change that adds, removes or alters a developer-facing interface updates
`exec-anomalous-dimension` in the same breath — the declaration, the record of
why, and the reach. A change that leaves the kit behind is incomplete in the
same way a change that leaves its tests behind is incomplete.

Recorded as a standing rule in `AGENTS.md`.

## Consequences

The kit starts with one dimension, `anomalous.rite`, opening onto the kernel:
eleven operations, eight proven and three specified. `open.ny` compiles today
against `runtime/nilcompiler` as module `anomalous::rite`.

What this buys is a forcing function. Writing the interface down for somebody
outside is what surfaces the questions the implementation let us leave open —
ADR 0176's distinction between a rite and an exposure became legible precisely
because it had to be explained to a stranger.

What it costs is a second place to keep in step, and the honest risk is that
the kit drifts behind and becomes a lie about the system rather than a
description of it. The `reach` split is the mitigation: a dimension that
overstates itself is wrong in a way that shows, because `reach.proven` is a
claim that something has proofs behind it and that claim is checkable.

Three things are claimed in the first manifest and absent from the tree — the
Matrix interface, the C interop, and `close` itself. A dimension that cannot
be closed is a library with a better name, so the reflective half of the idea
is unbuilt and the seed file says so.
