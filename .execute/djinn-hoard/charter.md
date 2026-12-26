# Charter — what Djinn is

Djinn is the **one managed pipeline** for every Execute project. It is cloned
in, it generates `.djinn/`, and from then on it owns the parts of a project
that every project has and no project should answer differently.

## What it owns

| Concern | What Djinn does |
| --- | --- |
| **Build** | one build system for every language, replacing per-project CMake / SCons / shell |
| **Naming** | enforces `exec-<project>-<area>-<subsystem>` |
| **Version** | every unit carries an Execute version number, and Djinn refuses a build without one |
| **Documentation** | generates it, and fails the gate when it has rotted |
| **Secrets** | the vault — sealed in-repo storage, and the scan that keeps real keys out |
| **Scanning** | lean, explicit, hack-free, no vendored surprises, no known-vulnerable dependency |
| **The void** | `devnull/` — temporary clones, scratch, trash |
| **Audit** | every gate, scan and decision is logged, testable and replayable |

## The microservice idea, applied to a repository

Large projects are built out of individually managed units that together make
the whole. We exploit Git to do it: a unit is a repository, the void is where
units are cloned on demand, and the managed pipeline is what lets a tree of
independently versioned units build as one thing. This is the
microservice-architecture insight pointed at source layout rather than at
running services.

The consequence that matters: **a unit must be buildable alone.** If it only
builds inside the parent tree, it is not a unit.

## Rolling release

All of our software builds on each other and works together. Much of it is a
subsystem of Anomalous — which has a genuinely unusual way of looking at
programs and data, with its own packaging and update system, and which is not
like anything the current generation of operating systems offers. Djinn's
version discipline exists to make a rolling release across that estate
tractable: one whole number per unit, advancing per qualified release.

## What it refuses to be

- **Not a replacement for the compilers.** `nilbuild` builds NIL. Djinn
  orchestrates; it does not compile.
- **Not a package manager.** The void clones; Enigma stores; neither resolves
  a dependency graph for a foreign ecosystem.
- **Not a secret manager for high-risk material.** The vault holds what must
  stay hidden but is *not* high-risk, *not* IP and *not* PII. The boundary is
  in `docs/secrets.md` and it is drawn tightly on purpose.
- **Not Unreal Build Tool, and not a JetBrains project.** Those are the
  comparison for *what a managed project feels like*, in theory and concept.
  We are not reproducing their design.
- **Not a policy engine.** It reports and it refuses. It does not adjudicate.

## Surfaces

One core, three faces:

- **CLI** — `djinn`, the primary surface, and the one CI uses.
- **GUI** — a wrapper over the same core using NIL's native UI kits.
- **Dashboard** — the unified view across every managed project in the estate.

The CLI is primary because CI has no other option, and because a surface that
cannot be scripted cannot be audited.
