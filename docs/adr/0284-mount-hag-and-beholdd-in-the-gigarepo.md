<!-- Copyright (C) 2008 - 2026 Execute Software.  All rights reserved.
SPDX-License-Identifier: MIT -->

# ADR 0284 — Mount HAG and Beholdd in the gigarepo

- Status: Accepted
- Date: 2026-12-29
- Related: [0009](0009-separate-ai-semantics-from-hardware-mechanisms.md),
  [0045](0045-select-native-antimatter-ny-and-hag-direction.md),
  [0172](0172-adopt-the-gigarepo-layout-and-the-grimoire-term.md),
  [0174](0174-adopt-the-rolling-version-scheme.md),
  [0179](0179-bring-hag-onto-anomalous-as-a-governed-device-capability.md),
  [0282](0282-name-the-inference-vessel-augur.md),
  [0283](0283-require-djinn-management-for-every-part-repository.md)

## Context

[ADR 0172](0172-adopt-the-gigarepo-layout-and-the-grimoire-term.md) named HAG
and Beholdd among the supporting projects being split out, and left them
outside the tree. [ADR 0179](0179-bring-hag-onto-anomalous-as-a-governed-device-capability.md)
recorded the architectural direction for HAG and stated plainly that
"`exec-anomalous` does not reference `exec-hag` in any manifest or source
file. Not as a dependency, not as a submodule, not by name." That was still
true when this record was written.

Both projects are now packaged. HAG carries `djinn.hag.nildata` at `v4` and
Beholdd carries `djinn.beholdd.nildata` at `v6`, each declaring `versionFile`,
`licenseFile` and `cargoWorkspace`. The external driver from the Execute
Starter Kit reports `djinn check: hag v4` and `djinn check: beholdd v6`. What
remained was the parent side: a path, a pin, an inventory entry and a readable
selection.

Two facts shaped how that is done.

**The repositories predate the naming scheme.** The scheme is
`exec-anomalous-<area>-<project>`, and [package-layout](../package-layout.md)
asks for the same spelling in the repository name, the gitlink and the
documentation. HAG and Beholdd were published as `exec-hag` and `exec-beholdd`
and have consumers: Beholdd vendors HAG, and Antimatter and Lambda reference
both. Renaming is the "final naming pass"
[ADR 0172](0172-adopt-the-gigarepo-layout-and-the-grimoire-term.md)
anticipates, and it is not this record.

**The inventory could not express that.** `unit_url` in
`tools/source_units.py` derived every URL from the mount path, so
`grimoire/hag` could only ever mean `exec-anomalous-grimoire-hag.git`, which
does not exist. `inventory()` then rejects any `.gitmodules` that does not
match byte for byte, so the deviation could not be written by hand either.

## Decision

**Mount both as guest units at their area paths, pinned from the repositories
their consumers already use.**

| Unit | Path | Repository | Release |
| --- | --- | --- | --- |
| HAG | `grimoire/hag` | `exec-hag` | `v4` |
| Beholdd | `vessels/beholdd` | `exec-beholdd` | `v6` |

1. **HAG mounts at `grimoire/hag`.** It is a library — a **Dimension** in the
   current vocabulary — with its own Cargo workspace, its own lockfile and the
   separate `exec-hag-capi` member. That is the grimoire area, alongside
   Effigy, Matrix, Eidolon and Oculus, and not `crates/`, whose units build
   from this repository's shared root lockfile.

2. **Beholdd mounts at `vessels/beholdd`.** It is an **augur** by
   [ADR 0282](0282-name-the-inference-vessel-augur.md) — the first one — and
   an augur is a kind of vessel, so the area is unchanged.

3. **Both are guest units.** `own` is false: each is an independent Execute
   Starter Kit project declaring its bare project name, as `vesper/radeon` and
   `vessels/atoma` already do. They join the `--components` selection, which
   goes from 53 public projects to 55; plain `./setup.sh` stays at 47 and a
   kernel build is unaffected.

4. **The inventory records the repository explicitly.** `unit` gains an
   optional `repo` field, and `unit_url` honours it. The deviation from the
   naming scheme is now a named value in the reviewed table rather than
   something inferred, and `inventory()` keeps rebuilding `.gitmodules` byte
   for byte.

5. **No source dependency is created.** This record adds paths, pins and
   inventory entries. It does not add HAG to a build graph, make the kernel
   or any vessel link against it, or activate a package. The engineering
   sequence for HAG remains the one in
   [ADR 0179](0179-bring-hag-onto-anomalous-as-a-governed-device-capability.md):
   the `no_std` portable core first, the transport trait second, the governed
   device grant after that.

## Alternatives

- **Rename both repositories to the scheme.** Fully conformant and the right
  eventual end state. Rejected for now: it is outward-facing, breaks every
  consumer's remote, and is a naming pass of its own rather than a
  precondition for mounting.
- **Create new `exec-anomalous-<area>-<name>` repositories alongside the
  originals**, as was done for `exec-anomalous-reliquary-antimatter`.
  Conformant names with no consumer breakage, at the cost of two repositories
  per project and a standing content-sync obligation.
- **Mount HAG at `crates/hag`.** Would require joining the root Cargo
  workspace and surrendering an independent lockfile and release cadence,
  which is the opposite of what an independently versioned unit is for.
- **Wait for the `no_std` core before mounting.** Keeps the tree honest about
  what HAG can do on Anomalous today, but leaves the parent unable to state
  which HAG it means, which is the thing a pin is for.

## Consequences

Anomalous now references both projects by path, URL and exact commit, and
`verify --components` checks all 55 units including these two. A fresh
`./setup.sh --components` fetches them at the reviewed pins.

**Beholdd vendors HAG `v3` while `grimoire/hag` pins `v4`.** The gigarepo
therefore carries two HAG revisions: one as a unit, one inside
`vessels/beholdd/vendor/exec-hag/`. This is recorded rather than resolved —
collapsing it means either Beholdd depending on the mounted unit or the
vendored snapshot advancing, and both are decisions for Beholdd. Until then a
reader must not assume the two agree.

`grimoire/hag` is the first grimoire unit mounted at its area path;
Eidolon and Oculus remain at the repository root by the earlier decision in
[source-units](../source-units.md), which `package()` still special-cases.

Mounting HAG does not make the desktop faster or GPU-backed. Anomalous still
draws in software, by decision 5 of
[ADR 0179](0179-bring-hag-onto-anomalous-as-a-governed-device-capability.md),
and nothing here changes what `require_native_compute()` returns.
