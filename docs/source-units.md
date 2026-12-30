# Assemble the Anomalous workspace

Clone [Anomalous](https://github.com/exec-software/exec-anomalous) normally.
The root contains Threshold, the kernel, specifications, decisions, integration
tests and the Djinn image build. Setup checks out independent public projects
at the commits recorded by the parent. A new release or a change to a child’s
default branch leaves that selection unchanged.

| Selection | Contents |
| --- | --- |
| `./setup.sh` | 48 projects including 21 libraries, 19 vessels, four tool suites, the frame references, the Darwin grimoire, Oculus and Eidolon |
| `./setup.sh --components` | All 56 public projects, adding Radeon, EDID, Atoma, Cleanup, both [Covenant units](#covenant) and both [guest projects](#hag-and-beholdd) |
| Separate private checkout | Effigy and Matrix stay uninitialized in both public selections |

The [inventory](../tools/source_units.py) records each version and commit.
[Repository URLs](../.gitmodules) follow the [package hierarchy](package-layout.md).
Djinn pins use [rolling releases](adr/0174-adopt-the-rolling-version-scheme.md):
one whole number per unit, `v1` through `v10000`, incremented per release and
never carrying a candidate suffix — see
[ADR 0386](adr/0386-a-version-is-only-a-number.md). Anomalous's own
[VERSION](../VERSION) is made of these pins, so updating a unit means
incrementing the unit and incrementing Anomalous. Units extracted before that
record still read `v1-rc.N`, which stays correct while their own files say the
same; new units do not. Each of those rolls to the first version plus the
revisions counted since it — `v1-rc.13` becomes `v14`, by
[ADR 0387](adr/0387-the-number-a-candidate-becomes.md) — which `rolls_to()` and
`RENUMBERING` in the inventory derive, so Djinn can report what each unit is
tracked as becoming without a second table to maintain. Cargo keeps its own
package version: `crates/abi` still builds as `anomalous-abi` version `0.1.0`
using the shared root lockfile.

## Covenant

The [package manager](../specs/system/package-management.md) has two
independently pinned units. The [plan rite](https://github.com/exec-software/exec-anomalous-rite-covenant-plan)
checks the component graph. The [Covenant vessel](https://github.com/exec-software/exec-anomalous-vessels-covenant)
owns the Linux command line and generation state.

```sh
python3 -I -B tools/source_units.py init rite/covenant-plan vessels/covenant
python3 -I -B tools/source_units.py verify rite/covenant-plan vessels/covenant
```

These commands verify sources without activating a package. Standard
setup omits both units. Use `./setup.sh --components` to fetch them with
the other public projects. For the hosted CLI, follow the [Linux prerequisites](https://github.com/exec-software/exec-anomalous-vessels-covenant/blob/c669d949282bdb47c8129a47f6aec56549fb56d9/readme.md#build-the-bootstrap)
and run `vessels/covenant/scripts/prepare.sh` from the OS root. It checks
the adjacent rite and builds both Ny programs. Run
`vessels/covenant/covenant --help` to inspect the commands.

### Preview a single component change

Export `NIL_SDK` with the absolute directory of the Linux
[development SDK](https://github.com/exec-software/exec-nilf/tree/76668871ca2a4da85434397f6640cb777ea52cdb).
Run the plan rite on its sample manifests without opening a live store.

```sh
rite/covenant-plan/scripts/build.sh .execute/djinn-void/covenant-plan.nil
"$NIL_SDK/nilinterpreter" --no-ai --strict-bounds .execute/djinn-void/covenant-plan.nil -- \
    plan rite/covenant-plan/tests/initial.covenant rite/covenant-plan/tests/update.covenant
```

The example changes `nilf-compiler` from `v1-rc.1` to `v1` and keeps
`nilf-interpreter` at `v1`. The sample digests are illustrative. The
[hosted manager](../specs/system/package-management.md#operator-workflow)
checks signed releases and actual objects before installation.

## HAG and Beholdd

Two guest projects are pinned from the repositories their consumers already
reference rather than from the `exec-anomalous-<area>-<project>` scheme, so the
inventory names each one in the unit's `repo` field. Both are independent
Cargo workspaces packaged through the Execute Starter Kit's external project
driver, and neither is a build input of this repository.

| Unit | Repository | Release | What it is |
| --- | --- | --- | --- |
| `grimoire/hag` | `exec-hag` | `v4` | Budgeted native hardware resources and experimental GPU execution |
| `vessels/beholdd` | `exec-beholdd` | `v6` | The first [augur](nomenclature.md): a vessel that serves model inference |

```sh
python3 -I -B tools/source_units.py init grimoire/hag vessels/beholdd
python3 -I -B tools/source_units.py verify grimoire/hag vessels/beholdd
```

Mounting either one adds a path, a pin and an inventory entry. It creates no
dependency: nothing in the kernel or any vessel links against HAG, and the
engineering sequence stays the one in
[ADR 0179](adr/0179-bring-hag-onto-anomalous-as-a-governed-device-capability.md)
— the `no_std` portable core, then the transport trait, then a governed device
grant. The first of those is what `v4` is: `std` sits behind a default-on
feature and the C ABI moved to the `exec-hag-capi` crate, so the budget
accounting builds against `core` and `alloc` alone. The transport trait and
the device grant are still ahead, and Anomalous still draws its desktop in
software.

`v4` is the revision both projects integrate into the kernel. Beholdd vendored
`v3` in `vessels/beholdd/vendor/exec-hag/` when these units were first
mounted; its snapshot advances to the commit `grimoire/hag` pins in
[exec-beholdd#6](https://github.com/exec-software/exec-beholdd/pull/6), and
`vessels/beholdd` is repinned to the resulting `v7` once that merges. Until
then the two trees do not agree. See
[ADR 0284](adr/0284-mount-hag-and-beholdd-in-the-gigarepo.md).

## Get the sources

From the Anomalous root, run the following with Git and Python 3.11 or later.

```sh
./setup.sh --components
python3 -I -B tools/source_units.py verify --components
./djinn run -- eidolon-test-reference
```

Setup validates existing mounts before fetching missing units. It refuses
to move a populated checkout, overwrite edits or initialize private units.
For a kernel build, plain `./setup.sh` and the default `verify` suffice.
The last command runs the Python reference tests without a separate language
SDK. To work with a single unit, use `python3 -I -B tools/source_units.py init oculus`
or substitute `eidolon`. List all declared pins without downloading sources
with `python3 -I -B tools/source_units.py list`.

- `./djinn check`, the `oculus-*` targets and the Ny vessel use Oculus. The
  [runtime guide](optional-runtime.md) distinguishes the standalone SDK
  from the exact toolchain used for the guest.
- To boot the [Uniscreen guest](optional-runtime.md#uniscreen-guest), use
  `./setup.sh --components`. Cargo loads the workspace before building
  the image with Oculus, Vesper Radeon, Vesper EDID and Atoma. For a
  standalone raster check, initialize only `vessels/workspace-service`.
  The five strict VM checks need only `oculus` and `vessels/atoma`.
- The hosted desk, profile and display tests use `vessels/cleanup`. Initialize it with
  `python3 -I -B tools/source_units.py init vessels/cleanup`.
- `./djinn ci` and the Djinn provider tests use Oculus and Eidolon. For the full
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
the tracked files in every initialized public unit. Review each child’s
history separately before updating it.

## Check and package a release candidate

For independent packages, use the [Execute Starter Kit project driver](https://github.com/exec-software/exec/blob/b1544f1ca078d34c90cca51ac9e07c5f2b9795e1/docs/projects.md)
on x86-64 Linux. Keep the starter outside the Anomalous checkout.
Use the mounted workspace for builds and tests. You can inspect, check
and package a source unit separately in a standalone clone. Instructions
live in the unit readme or `package.md` alongside an existing readme.

```sh
KIT="$PWD/../execute-anomalous-kit"
git clone https://github.com/exec-software/exec.git "$KIT"
git -C "$KIT" checkout --detach b1544f1ca078d34c90cca51ac9e07c5f2b9795e1
DJINN="$KIT/.execute/djinn.an"
for unit in crates/abi vessels/ny-vessel tools/android-ndk assets/frames oculus eidolon; do
    "$DJINN" inspect --project "$PWD/$unit"
    "$DJINN" check --project "$PWD/$unit"
    "$DJINN" package --project "$PWD/$unit"
done
```

The external `check` verifies the selected unit’s package declarations and Git revision.
Use the local `./djinn check` for system tests. Each `package` command
creates a source archive under the selected project’s
`.execute/djinn-void/packages/`. It reads the Git index and checks that the
selected files are staged and match the checkout. Nothing is published.

For a library, populate the Cargo cache once with `cargo fetch --locked`
from the root. Run `"$DJINN" test --project "$PWD/crates/abi"` to test
the mounted ABI. The recipe calls `./djinn run -- crate-test abi` in the
parent workspace. Vessel recipes use the corresponding system targets and
require the same SDKs, fixtures or QEMU as those targets.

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

1. Keep the old checkout while migrating. Use a fresh clone for the first
   setup if local outputs or edits remain in directories that became mounts.
   Check `git status` inside each changed repository and preserve that work.
2. After switching the parent revision, review `git submodule status`. For
   each clean mount that needs to change, use a scoped command such as
   `git submodule update --init --checkout -- crates/abi`. Repeat setup
   and verify the chosen selection. Setup leaves existing revisions alone.
3. Review, test and publish a child release first. Its `version` and
   `djinn.*.nildata` must agree. Select the child commit in the mount,
   update [the inventory](../tools/source_units.py) and stage both the
   gitlink and inventory. For a new mount, include `.gitmodules` too.
4. Review `git diff --cached --submodule=log`, run verification, the source
   audit, the affected [component tests](djinn.md#optional-components) and
   the relevant system checks. Revert the reviewed pin change as a unit to
   roll back, then repeat step 2.

[ADR 0235](adr/0235-version-oculus-and-eidolon.md) records the ownership
boundaries and the initial source revisions. [ADR 0265](adr/0265-assemble-the-public-workspace-during-setup.md)
records the wider cutover and the import checks.
