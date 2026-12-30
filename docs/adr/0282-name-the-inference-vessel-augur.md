<!-- Copyright (C) 2008 - 2026 Execute Software.  All rights reserved.
SPDX-License-Identifier: MIT -->

# ADR 0282 — Name the inference vessel Augur

- Status: Accepted
- Date: 2026-12-29
- Related: [0009](0009-separate-ai-semantics-from-hardware-mechanisms.md)
  (AI semantics above the kernel ABI), [0172](0172-adopt-the-gigarepo-layout-and-the-grimoire-term.md)
  (the gigarepo and the grimoire term), [0250](0250-select-atoma-as-the-default-agent.md)
  (Atoma as the default agent), [0284](0284-mount-hag-and-beholdd-in-the-gigarepo.md)
  (the first one mounted)

## Context

Anomalous names a service a **vessel**, and then names the specialised kinds
it cares about: an **oracle** is the observability vessel, a **familiar** is
the driver vessel, a **veil** is the foreign-platform compatibility
subsystem. Each of those terms exists because the general word stopped being
useful once the kind had its own obligations.

A vessel that serves model inference has those obligations and had no name.
It is not an oracle: an oracle reports what the system did, and an inference
vessel answers a question the system asked. It is not a familiar: a familiar
mediates a device protocol, while inference is a capability that may run on
a device, on the host CPU, or not at all. Calling it "the inference service"
in prose worked only while there was exactly one and it lived outside the
tree.

That condition has ended. [ADR 0250](0250-select-atoma-as-the-default-agent.md)
selected a default agent, [ADR 0009](0009-separate-ai-semantics-from-hardware-mechanisms.md)
placed model semantics above the kernel ABI and left accelerator familiars to
translate the mechanisms beneath, and Beholdd is now mounted in the gigarepo
by [ADR 0284](0284-mount-hag-and-beholdd-in-the-gigarepo.md). An agent that
selects a model, a mechanism layer that budgets the hardware, and a server
that executes the model are three different things, and the middle one was
the only one of the three with a word for it.

A term introduced for a platform-level abstraction requires an ADR
([nomenclature](../nomenclature.md)).

## Decision

**Augur** is the Anomalous term for a vessel that serves model inference: it
accepts a request, executes a model under an explicit resource budget, and
returns a result or a refusal.

An augur is a kind of vessel and gains no authority from the name. It is
supervised and restartable like any other vessel, its device access is
governed by the rules in
[ADR 0179](0179-bring-hag-onto-anomalous-as-a-governed-device-capability.md),
and its resource budgets are accounted rather than assumed.

Three boundaries the word is chosen to keep clear:

| Term | Answers | Not |
| --- | --- | --- |
| **Augur** | "Run this model and give me the result." | Choosing which model, or owning the device |
| **Oracle** | "What did the system do?" | Anything predictive |
| **Familiar** | "Translate this mechanism for this device." | Model or inference semantics |

An **agent** selects models and composes their results; an augur executes
one. Atoma is the default agent; Beholdd is the first augur. A single
process may be both, and naming them separately is what makes that a
statement about one process rather than a confusion of two roles.

The term is recorded in [nomenclature](../nomenclature.md). The repository
area is unchanged: an augur is a vessel and mounts at `vessels/<name>`, so
this record adds no category to
[ADR 0172](0172-adopt-the-gigarepo-layout-and-the-grimoire-term.md).

## Alternatives

- **Leave it unnamed and say "inference vessel".** Works in prose and fails
  in code and symbols, which is where `oracle` and `familiar` earn their
  keep. The hierarchy in [package-layout](../package-layout.md) sorts by
  area then subject, and an unnamed kind sorts under nothing.
- **Reuse "oracle".** Already taken for observability, and the collision is
  not merely nominal: an oracle is trusted to report facts, while an augur
  returns a model's output, which is not a fact and must not be read as one.
- **Call it a "model vessel".** Describes the payload rather than the role,
  and leaves the agent and the mechanism layer sharing the adjective.
- **Name the capability rather than the vessel.** The capability is already
  covered — [ADR 0009](0009-separate-ai-semantics-from-hardware-mechanisms.md)
  governs model semantics and the Reliquary records models and provenance.
  What was missing was the noun for the thing that runs one.

## Consequences

Symbols get a stable prefix: an augur's operations sort under
`exec_anomalous_augur_` and narrow by name, the way `exec_anomalous_vesper_`
does for drivers.

Claiming the name is a claim about behaviour. A vessel is an augur only if it
refuses what it cannot serve rather than substituting a different model or a
different backend — the property Beholdd already states, and the reason it is
the first to carry the term.

Nothing is renamed by this record. Beholdd keeps its repository, its
`beholdd` project name and its published version; the term describes what it
is, not what it is called.
