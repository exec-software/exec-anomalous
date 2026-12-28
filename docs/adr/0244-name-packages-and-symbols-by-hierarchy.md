# ADR 0244 — Name packages and symbols by hierarchy

Accepted 2026-12-27.

## Context

The first AMD package put the name for a kind of vessel in the area
position. That left no stable prefix for finding every driver or telling
one driver from another. The same problem occurs when a function starts
with a verb and moves the owning subsystem to the end.

## Decision

Follow the [package and symbol hierarchy](../package-layout.md) for new
components. Name repositories `exec-anomalous-<area>-<project>` and mount
them at `<area>/<project>`. Use `vesper` for all drivers and `rite` for
all rite packages. A familiar is still a driver vessel. The Radeon
project owns the AMD implementation.

Use the Execute Starter Kit and keep the version in the project's Djinn
manifest. Pin the tested revision in the root. This gives planned CI
discovery and system updates a stable family to enumerate and a version
to read. A package can link into an existing service without becoming a
new process or acquiring a grant.

Name code from broad to specific too. For example, all workspace vessel
imports start with `exec_anomalous_vessel_workspace_` and all guest
UNIBAR functions start with `exec_anomalous_oculus_unibar_`. Keep names
required by the language or a published interface. Change existing names
with their consumers and tests.

## Consequences

Longer identifiers and coordinated moves cost some space in source and
review. In return, sorted prefix searches reveal siblings across projects.
Existing pins remain reproducible. The initial driver repository was
renamed in place to retain its history.

## Verification

Initialize `vesper/radeon`, compare its origin to the URL in
`.gitmodules` and run `./djinn run -- vesper-smoke` and `./djinn run -- uniscreen-smoke`. Inspect the
Djinn and NIL manifests in the checkout. Check both sides of the private
imports with `git grep -h exec_anomalous_vessel_workspace_ -- oculus vessels tools/xtask | sort`.
The guest link check rejects unknown imports.
