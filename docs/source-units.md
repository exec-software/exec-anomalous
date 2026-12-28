# Work with Oculus and Eidolon

The normal Rust image and its QEMU boot test work from a plain Git clone.
Use the bundled `./djinn` for the operating system. Add the optional source
units for desktop development, trace tools or the full integration checks.

| Mount | Project | What it owns |
| --- | --- | --- |
| `oculus/` | [Oculus](https://github.com/exec-software/exec-anomalous-grimoire-oculus) | Matrix composition, layout tests and the Ny host adapter for Lambda |
| `eidolon/` | [Eidolon](https://github.com/exec-software/exec-anomalous-grimoire-eidolon) | Lossless framebuffer traces, the format draft, Ny codec and Python reference |

Each repository has its own license, release history, tests and Djinn package.
The first snapshots are `v1-rc.1`. Each Git link in Anomalous selects an
exact commit. A new tag or an update to a child’s default branch leaves that
selection unchanged.

## Get the sources

From the Anomalous root, run the following with Git and Python 3.11 or later.

```sh
./setup.sh --components
python3 -I -B tools/source_units.py verify
./djinn run -- eidolon-test-reference
```

Setup downloads only the missing units and checks the selected revisions.
The last command runs the Python reference tests without a separate language
SDK. To work with a single unit, use `python3 -I -B tools/source_units.py init oculus`
or substitute `eidolon`. Inspect all four pins without downloading anything
with `python3 -I -B tools/source_units.py list`.

- `./djinn check`, the `oculus-*` targets and the Ny vessel use Oculus. The
  [runtime guide](optional-runtime.md) distinguishes the standalone SDK
  from the exact toolchain used for the guest.
- The [Uniscreen guest](optional-runtime.md#uniscreen-guest) also needs
  `vesper/radeon`, `vesper/edid` and `vessels/atoma`. The hosted desk,
  profile and display tests use `vessels/cleanup`. Initialize it with
  `python3 -I -B tools/source_units.py init vessels/cleanup`.
- `./djinn ci` and the Djinn provider tests need both units. For the full
  set of host inputs, see [Choose a check](djinn.md#choose-a-check).
- `./djinn doc` includes the manuals present at build time. Rebuild after
  initializing a unit to follow its pages offline.

Each pinned unit is one record in `tools/source_units.py`, declaring its
revision, the release expected of it, and whether it carries this
repository's package identity or its own. `.gitmodules` is rebuilt from those
records and compared byte for byte, so a unit cannot be pinned without saying
how it is released.

Run `./djinn run -- pins` to compare each pin with its published default branch.

Leave `grimoire/effigy` and `grimoire/matrix` uninitialized in the image
checkout. These separate dependencies keep their existing pins and access
requirements. Use a separate checkout for [Archon](djinn.md#optional-components).
The [source audit](djinn.md#scan-source-and-history) includes the Git pins and
the files of any mounted Oculus or Eidolon checkout. Review each child’s
history separately before updating it.

## Check and package a release candidate

For independent packages, use the [Execute Starter Kit project driver](https://github.com/exec-software/exec/blob/5f880859900cf49c1354f3dcfccb021eaa351021/docs/projects.md)
on x86-64 Linux. Keep the starter outside the Anomalous checkout.
These commands assume both units are present.

```sh
KIT="$PWD/../execute-anomalous-kit"
git clone https://github.com/exec-software/exec.git "$KIT"
git -C "$KIT" checkout --detach 5f880859900cf49c1354f3dcfccb021eaa351021
DJINN="$KIT/.execute/djinn.an"
for unit in oculus eidolon; do
    "$DJINN" check --project "$PWD/$unit"
    "$DJINN" package --project "$PWD/$unit"
done
```

The external `check` verifies the selected unit’s package declarations and Git revision.
Use the local `./djinn check` for system tests. Each `package` command
creates a source archive under the selected project’s
`.execute/djinn-void/packages/`. It reads the Git index and checks that the
selected files are staged and match the checkout. Nothing is published.

With a compatible `nilcompiler` and `nilinterpreter` on `PATH`, run the
standalone build before the test.

```sh
for unit in oculus eidolon; do
    "$DJINN" build --project "$PWD/$unit"
    "$DJINN" test --project "$PWD/$unit"
done
```

Oculus builds and runs `oculus-hello.nil`. Eidolon builds `eidolon-cli.nil`
and tests the Python reference independently. See the
[Oculus qualification notes](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/docs/source-unit.md)
and [Eidolon compatibility notes](https://github.com/exec-software/exec-anomalous-grimoire-eidolon/blob/main/docs/source-unit.md)
for the additional evidence needed for release.

## Update or roll back

1. Save any local work in each child repository. For an existing checkout
   that predates the split, move aside generated files left in `oculus/` or
   `eidolon/` before initializing the new submodules.
2. After switching the parent revision, review `git submodule status`. When
   the mounts are clean, run `git submodule update --init --checkout -- oculus eidolon`
   to follow the recorded revisions. Verify them with
   `python3 -I -B tools/source_units.py verify`. Setup deliberately refuses to
   move an existing checkout to a different commit.
3. To propose a new revision, review and publish the child first. Its
   `version` and `djinn.*.nildata` must agree. Select the reviewed commit
   in the mount, update the inventory in [source_units.py](../tools/source_units.py)
   and the independent [audit fixtures](../tools/test_audit_secrets.py), then
   stage the mount and the two files together.
4. Review `git diff --cached --submodule=log`, run verification, the source
   audit, the affected [component tests](djinn.md#optional-components) and
   the relevant system checks. Revert the reviewed pin change as a unit to
   roll back, then repeat step 2.

[ADR 0235](adr/0235-version-oculus-and-eidolon.md) records the ownership
boundaries and the initial source revisions.
