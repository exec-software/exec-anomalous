<!-- Copyright (C) 2008 - 2026 Execute Software.  All rights reserved.
SPDX-License-Identifier: MIT -->

# ADR 0283 — Require Djinn management for every part repository

- Status: Accepted
- Date: 2026-12-29
- Related: [0172](0172-adopt-the-gigarepo-layout-and-the-grimoire-term.md)
  (the gigarepo), [0174](0174-adopt-the-rolling-version-scheme.md) (rolling
  versions), [0230](0230-use-djinn-for-anomalous-builds.md) (Djinn for
  Anomalous builds), [0244](0244-name-packages-and-symbols-by-hierarchy.md)
  (naming and checking an integration)

## Context

The gigarepo has 57 part repositories. Covenant selects complete sets of
component releases, which requires that every part be able to state what
version it is — and a repository name is neither a release nor proof that a
package is installed.

The rule was believed to be "build every part off the Execute Starter Kit",
and the state of the tree was read as widespread non-compliance: six
repositories carry a vendored `.execute/` runtime and fifty-one do not.
**Checked before writing this, that reading was wrong on both halves.**

- Every one of the 57 repositories already carries a
  `djinn.<name>.nildata` manifest and a version file. There is no
  unmanaged part repository.
- The kit documents two supported routes, and the split in the tree follows
  the toolchain rather than the calendar. Its
  [project guide](https://github.com/exec-software/exec/blob/397eea4/docs/projects.md)
  opens by saying an existing repository "can keep its directories, language
  tools and license" and that no kit copy or setup script "is required in the
  selected repository".

The split tracks **how a unit is built**, which the inventory already records
as `own`:

| | Vendored kit | No vendored kit |
| --- | --- | --- |
| **Own units** (mounted parts of this repository) | 0 | 47 |
| **Guest units** (independent projects) | 6 | 4 |

Not one of the 47 own units vendors the kit, and every public guest does. The
four guests that do not are Effigy and Matrix, which stay uninitialized in
both public selections, and HAG and Beholdd.

The reason is buildability rather than policy. An own unit declares
`driver is "project-unit"` and is built by this repository's Djinn —
`./djinn run -- crate-test abi` — so a vendored kit would be a second copy of
a toolchain it already reaches. A guest has to build standalone, and for the
six Ny/NIL guests the Execute toolchain *is* the build, so the kit is what
makes a lone clone buildable at all.

That also explains why a Cargo guest is different: Cargo is already a
self-sufficient build system, so the kit would add a toolchain the project
does not need. No full-starter repository hosts a Cargo workspace; `vesper/radeon`
contains Rust and still is not one, driving `rustc` directly from `scripts/`.
"Vendor the kit everywhere" would therefore have put every Cargo project on a
path no part repository has used, and copied a 4.6 MB `djinn.an` into each.

The premise behind the rule was also slightly off. The starter kit is *a way
to obtain* the manifest and version file; it is not what Covenant reads.
What Covenant reads is the manifest's declared `versionFile` and the file it
names. Both routes supply those, which is why both routes already work.

One real defect sat underneath the confusion. `verify_checkout` in
`tools/source_units.py` looked for a lowercase `version` file by hard-coded
name while the manifest declares its own `versionFile`. A project that ships
`VERSION` — which both HAG and Beholdd do — was correctly packaged and would
still have failed the integration check, for its spelling.

## Decision

**Require of every part repository what Covenant actually consumes, and
choose the packaging route by toolchain rather than by preference.**

1. **Every part repository declares a Djinn manifest.** `djinn.<name>.nildata`
   at the repository root, `schema is "djinn.project.v1"`, naming the project
   and its version. This is the standing requirement, and it is already met
   everywhere.

2. **Every manifest declares `versionFile` and `licenseFile`.** The version
   file carries one rolling version per
   [ADR 0174](0174-adopt-the-rolling-version-scheme.md) and is the single
   source of that version. Its spelling is the repository's to choose, and
   tooling reads the declaration rather than guessing the name.

3. **The route follows how the unit is built.** An **own unit** of this
   repository declares `driver is "project-unit"` and is built by this
   repository's Djinn; it does not vendor the kit. A **guest unit** builds
   standalone, and so vendors the full starter when the Execute toolchain is
   its build — which is every Ny, NIL or Matrix guest — and uses the external
   driver only when it already carries a self-sufficient toolchain of its own,
   as a Cargo workspace does. Neither route is a lesser form of the other.

   Stated as a question: *can this repository be built by someone who clones
   it alone?* If the answer depends on the Execute toolchain, vendor the kit.

4. **Declare the audit block wherever the route allows it.** `secrets` and
   `integrity` detectors with `gateBuild`, as `vesper/radeon` does. An
   external-driver project may rely on its own equivalent checks, and names
   them in its readme when it does.

5. **Tooling reads declarations, never conventions.** A check that assumes a
   filename the manifest is entitled to choose is a defect in the check. The
   `versionFile` fix lands with this record.

## Alternatives

- **Require the vendored kit everywhere.** This was the original intent, and
  for guest units it is very nearly what this record adopts. Rejected only as
  a blanket rule: it mistakes the kit for the mechanism, would give all 47 own
  units a second copy of a toolchain the parent already runs for them, and
  would put Cargo projects on a path no part repository has used.
- **Require nothing beyond a version tag.** Tags are not retained selections;
  Covenant needs an exact declared version inside the checkout, which is what
  the manifest provides.
- **Normalise every repository onto a lowercase `version`.** Fifty-seven
  repositories changed to satisfy a check that should have read the
  declaration. Rejected: it is the check that was wrong.

## Consequences

The rule is now stated in terms that can be verified, and
`python3 -I -B tools/source_units.py verify --components` is the verification:
it reads each unit's manifest, resolves the declared `versionFile`, and
compares it to the reviewed pin.

The 47 own units are compliant as they stand and no migration is owed. The
rule does leave HAG and Beholdd as the only guests building standalone
without the kit; that is sound because Cargo is their build, and it is the
one place a future reviewer should check the reasoning rather than assume it.

Choosing by toolchain means the two routes persist, and contributors must know
which one a repository uses before adding files to it. The manifest answers
that: a `driver` of `project` is the external route, `project-unit` is a
mounted unit of this repository, and a vendored `.execute/` is visible at the
root.
