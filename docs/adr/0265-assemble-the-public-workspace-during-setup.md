# ADR 0265 — Assemble the public workspace during setup

- Status — Accepted
- Date — 2026-12-28
- Related — [ADR 0172](0172-adopt-the-gigarepo-layout-and-the-grimoire-term.md), [ADR 0235](0235-version-oculus-and-eidolon.md), [ADR 0244](0244-name-packages-and-symbols-by-hierarchy.md)

## Context

Vessels, shared libraries, compatibility tools and desktop frame references
used to ship as directories in the kernel repository. A root revision
could select only one combined tree. The release review also found that
three Android changes had merged into a development branch after its
earlier contents reached the default branch. A merged review alone cannot
establish which code a particular image uses.

## Decision

The root retains Threshold, the kernel, the Cargo workspace and lockfile,
Djinn orchestration, image assembly, integration proofs, specifications and
architecture decisions. Move 19 vessels including the preferences probe,
21 shared libraries, four host tool suites and the generated frame package
to 45 public repositories using the [area naming rules](../package-layout.md).
The six existing public pins retain their ownership. Neither private codex
participates in the public build.

Each new repository declares a Djinn `project-unit`, a version, license,
source package and explicit build and test recipes. Follow
[ADR 0174](0174-adopt-the-rolling-version-scheme.md) for the Djinn version.
The initial `v0.1.0` tags on the Rust imports stay in history. The first
parent selection for development uses rolling candidates, starting at
`v1-rc.1`, independently of Cargo package versions. Package the sources
independently with the Execute Starter Kit. Build them in the assembled
workspace so Rust dependencies, guest linker settings, image layouts and
SDK choices stay consistent. The Ny guest and Darwin veil follow the
same rule as Rust vessels. This changes no guest authority or ABI.

The parent index pins commits. [The inventory](../../tools/source_units.py)
checks the URLs, identities and expected release versions against Git.
Default setup checks existing units before fetching any missing projects.
It stops on local changes or a different checkout. The optional
`--components` selection includes both display drivers, Atoma and Cleanup.
This replaces earlier instructions to build the Rust image from a plain
clone or initialize everything recursively.

## Provenance and tradeoffs

[The source snapshot](https://github.com/exec-software/exec-anomalous/tree/bf6f6efb24af3ba1030d6426e3b54ba278bbeab0)
retains the history of all 651 extracted files. Each child links to its old
directory. The first commit in 44 repositories has the old directory's exact
Git tree. In the program manifest repository, one compiler record uses
fixture-relative paths to avoid redistributing local workstation paths.
The original arguments, compiler identity, fixture sizes and output hashes
can be checked against the source snapshot.

The new mount paths shorten the crate and vessel directory names. Package
names and fixture bytes remain stable. Three proof scripts locate fixtures
through new paths. The proof chain pins the resulting source hashes through
each dependent harness. No test accepts both old and new hashes.

A first setup now needs access to the public child repositories. Later
builds use local checkouts. Updates take two steps, a child release followed
by a reviewed parent pin. Reverting that selection and checking out the
previous revision restores the earlier source set. This decision covers
source assembly only. Installing updates into a running system is separate.

## Verification

Follow the [source unit guide](../source-units.md) in a fresh clone.
Check default setup, repeat with all public components and confirm both
private directories remain empty. The setup tests include a dirty checkout
and a mismatched revision. For each child, inspect the manifest, check it,
package the indexed sources and compare relative paths, bytes and executable
modes. Check the tag and remote branch separately from the parent gitlink.

Run `./djinn format --check`, `./djinn scan`, `./djinn doc`,
`./djinn doc check`, `./djinn test` and `./djinn run -- frame-assets-check`.
Run the [integrated checks](../djinn.md#choose-a-check) with their pinned
inputs. Exercise the normal boot and the targets for any changed vessel.
