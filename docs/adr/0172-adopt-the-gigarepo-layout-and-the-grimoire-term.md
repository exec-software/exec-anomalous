# ADR 0172: Adopt the gigarepo layout and the grimoire term

- Status: Accepted
- Date: 2026-12-22
- Superseded in part: the versioning clause, by
  [ADR 0174](0174-adopt-the-rolling-version-scheme.md)

## Context

Anomalous has a lot of moving pieces, and storing all of them in one
mono-repo has stopped working. The repository already carries the kernel,
vessels, boot chain, desktop stack, the Eidolon codec project, the Archon
Matrix scanner, and planned subsystems, while supporting projects are being
split out across the organization: Antimatter, HAG, Beholdd, the NIL
framework family, and Lambda each have their own repository. Cloning one
repository and expecting everything to arrive together no longer matches how
the work is organized.

The vocabulary question is separate but blocking: services have a name —
**vessel** — but libraries (static and dynamic) had no Anomalous term, so a
naming scheme for extracted library repositories could not be written down.

A term introduced for a platform-level abstraction requires an ADR
([nomenclature](../nomenclature.md)), and a stable repository layout is an
architecture decision in its own right.

## Decision

### Gigarepo

The project adopts the **gigarepo** architecture: the core Anomalous
repository is the kernel and its closely held specs and records; everything
else that ships as part of the system lives in its own repository under the
`exec-software` organization and is pulled down as a git submodule on
checkout. `git clone --recurse-submodules` yields the full tree.

Repositories follow the naming scheme:

```text
exec-anomalous-<category>-<name>
```

The category determines where the repository is cloned inside Anomalous —
the submodule path is the category folder plus the name:

| Category | Meaning | Submodule path |
| --- | --- | --- |
| *(none — main repo)* | Kernel, boot chain, core specs and records | `.` |
| `vessels` | Services that run on the kernel and are part of the OS | `vessels/<name>` |
| `vesper` | Device drivers, added by [ADR 0243](0243-separate-display-discovery-from-composition.md) | `vesper/<name>` |
| `rite` | Independently packaged rites | `rite/<name>` |
| `reliquary` | Packaged applications such as Antimatter and Fission | `reliquary/<name>` |
| `applications` | Support applications that ship with the OS (Antimatter, etc.) | `applications/<name>` |
| `grimoire` | Foundational libraries (static and dynamic) | `grimoire/<name>` |

See the [package and symbol hierarchy](../package-layout.md) for the
current area names, Djinn workflow and version discovery plan.

The pipeline tool that automates fetching the full gigarepo — an
Unreal-Build-style orchestrator — is future work and not part of this
record. A final naming pass may adjust categories when the remaining
supporting projects move.

### Grimoire

**Grimoire** is the Anomalous term for a library, static or dynamic: a
collection of linked code that other artifacts bind against to gain
capability, without carrying execution authority of its own. Services are
vessels; libraries are grimoires. The term is recorded in
[nomenclature](../nomenclature.md).

### First extractions

Two repositories are created under this scheme, both **private** until they
are audited and reach a release candidate, both MIT-licensed like the other
public Execute repositories, both versioned with the organization's semver
tag scheme (`vX.Y.Z`, release candidates as `vX.Y.Z-rc.N`), initial tag
`v0.1.0`:

1. **`exec-anomalous-grimoire-effigy`** — the Effigy still-image codec
   specification ([ADR 0171](0171-adopt-effigy-as-the-native-still-image-codec.md)),
   moved from `specs/formats/codecs/image/effigy/` to `grimoire/effigy/`.
   Decision records for it stay here; the specification travels with its
   future implementation.
2. **`exec-anomalous-grimoire-matrix`** — the existing Matrix codex, moved
   from `archon/` to `grimoire/matrix/`: the Archon scanner scaffold, its
   Matrix source, fixtures, and roadmap. The Matrix codex is categorized as
   a grimoire because it is a foundational body of Matrix code that later
   tooling binds against; recategorizing it is part of the final pass.

The root Makefile's `archon-smoke` and `archon-check` targets are retargeted
to `grimoire/matrix` and keep working against the shared runtime at the
Anomalous root. The Matrix codex's Makefile defaults its runtime directory
to the embedded location and accepts an override for standalone use.

## Consequences

- A fresh clone of Anomalous without `--recurse-submodules` lacks the
  extracted codices; README and AGENTS.md state the required clone flag.
- The main repository is public while the new submodules are private, so
  outside clones see an incomplete tree until the codices are audited and
  released. That is the intended pre-release posture.
- CI is unaffected: the `check` and `smoke` targets do not invoke the
  Matrix codex targets, and the default checkout does not fetch submodules.
- Cross-repository references from a submodule back to Anomalous records use
  absolute `github.com/exec-software/exec-anomalous` URLs so they resolve
  both embedded and standalone; references from Anomalous into a submodule
  stay relative.
- Oculus and other bundled Matrix source remain in this repository until
  the final pass.
- Development notes recording this architecture live in the
  [gigarepo extraction log](../../notebook/Development/2026-12-22%20Gigarepo%20Extraction%20Log.md).
