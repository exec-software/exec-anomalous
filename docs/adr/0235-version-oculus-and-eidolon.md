# ADR 0235 — Version Oculus and Eidolon independently

- Status — Proposed
- Date — 2026-12-27
- Related decisions — [0172](0172-adopt-the-gigarepo-layout-and-the-grimoire-term.md),
  [0174](0174-adopt-the-rolling-version-scheme.md) and
  [0230](0230-use-djinn-for-anomalous-builds.md)

## Context

The Matrix layout engine and trace codec both have runnable host examples
and their own compatibility checks. Neither needs a new kernel build to
publish a source release. The Ny vessel, the optional host controller and
existing Djinn commands rely on stable paths to those sources.

## Decision

Create independent MIT-licensed source repositories for the two libraries.
Keep the existing `oculus/` and `eidolon/` mount points as exceptions to
the category-directory convention in ADR 0172. Moving them under `grimoire/`
would also change paths in the build and test contracts.

Both initial candidates derive from Anomalous
`698ec8ed4109c1c70acd1e94fd08d796b2734e70`, a revision of the history this
repository carried before the 2026-12-27 cutover. That history is archived
privately as `exec-anomalous-private-history-20261227`, so the revision
identifies the source of the two libraries without resolving here.
[Oculus 9ac7058](https://github.com/exec-software/exec-anomalous-grimoire-oculus/tree/9ac705832deb57e01368181de5a64d20228b23d9)
owns composition sources and desktop host adapters.
[Eidolon 7d87b41](https://github.com/exec-software/exec-anomalous-grimoire-eidolon/tree/7d87b41978b850c72488db1fdcb424e3762e4f7b)
owns its codec implementations, fixtures and format documents. Earlier
history stays in that archive rather than in this repository. Each library
starts at `v1-rc.1` and advances
independently. The Rust workspace, vessels, boot tests, SDK selections and
the existing Matrix and Effigy pins remain with the system.

## Consequences

A plain clone can still build and boot the normal image. Explicit setup
fetches the libraries needed for the integrated suite. A full recursive
clone would also request unrelated external repositories. Tracking
branch tips would make a given system revision select different sources
over time. Instead, review each Git pin, version and compatibility result
together using the [source unit workflow](../source-units.md).

The parent’s source audit checks the reviewed pins and exports mounted
library files for scanning. It rejects a changed or unexpected checkout.
Each repository remains responsible for its own history and release evidence.
Neither a passing host test nor a source package qualifies a new guest or
runtime for release.
