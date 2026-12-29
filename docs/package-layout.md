# Repository and symbol hierarchy

Anomalous uses a microservice-inspired breakdown. A driver, rite package,
application or other independently shipped component owns a repository,
a build and a version. The kernel, Threshold, core specifications and
decision records stay in the root. A package may be linked into another
service. Packaging alone implies no new process or privileges.

## Name the area first

Use `exec-anomalous-<area>-<project>` and mount the package at
`<area>/<project>`. Keep the same spelling in the repository name, gitlink,
build inputs and documentation. The area names the family. The project
identifies one member. Search or sort by a common prefix to list a family.

| Area | Repository prefix | Example or purpose |
| --- | --- | --- |
| Vesper | `exec-anomalous-vesper-` | [Radeon](https://github.com/exec-software/exec-anomalous-vesper-radeon) at `vesper/radeon` and [EDID](https://github.com/exec-software/exec-anomalous-vesper-edid) at `vesper/edid` |
| Libraries | `exec-anomalous-crates-` | [ABI](https://github.com/exec-software/exec-anomalous-crates-abi) at `crates/abi` |
| Tools | `exec-anomalous-tools-` | [Android NDK](https://github.com/exec-software/exec-anomalous-tools-android-ndk) at `tools/android-ndk` |
| Assets | `exec-anomalous-assets-` | [Desktop frames](https://github.com/exec-software/exec-anomalous-assets-frames) at `assets/frames` |
| Rite | `exec-anomalous-rite-` | [Covenant plan](source-units.md#covenant) at `rite/covenant-plan` |
| Vessels | `exec-anomalous-vessels-` | [Atoma](https://github.com/exec-software/exec-anomalous-vessels-atoma) at `vessels/atoma` and [Covenant](source-units.md#covenant) at `vessels/covenant` |
| Reliquary | `exec-anomalous-reliquary-` | Antimatter and Fission applications |
| Grimoire | `exec-anomalous-grimoire-` | Effigy and Matrix codices, and [HAG](https://github.com/exec-software/exec-hag) at `grimoire/hag` |

A **familiar** is a driver vessel. An **augur** is an inference vessel. **Vesper**
is the repository area for drivers. A **rite** describes an operation. Its
invocation still needs the appropriate rights. These names do not change
authority.

Two mounted units predate this scheme and keep their published repository
names, because their consumers already reference them: HAG is pinned from
`exec-hag` at `grimoire/hag`, and Beholdd from `exec-beholdd` at
`vessels/beholdd`. The inventory records each deviation in the unit's `repo`
field rather than deriving it from the path. See
[ADR 0284](adr/0284-mount-hag-and-beholdd-in-the-gigarepo.md).

## Sort code the same way

Put the broadest scope first in module paths, identifiers, functions and
tests. Use underscores in code and hyphens in repository names. Put the
specific subject or operation last. For example, these names group by
subsystem, then by object.

```text
exec_rendering_audio_world_*
exec_rendering_scene_actor_claude
exec_rendering_scene_actor_nathan
```

The asterisk denotes a search pattern. A search for
`exec_rendering_scene_actor_` lists both actors. Likewise, filter by
`exec_anomalous_vessel_` for vessel symbols, then by the vessel name.
Radeon's Ny module is `vesper.radeon`. Its operations include
`exec_anomalous_vesper_radeon_probe` and
`exec_anomalous_vesper_radeon_description`. The monitor timing decoder
is `exec_anomalous_vesper_edid_timing` in `vesper.edid`. In the desktop, search for
`exec_anomalous_oculus_` and narrow to `exec_anomalous_oculus_unibar_`
or `exec_anomalous_oculus_shortcut_`. Preserve names mandated by
an external interface. Coordinate callers and tests when changing a symbol.

## Package and consume a component

1. Start new packages with the [Execute Starter Kit](https://github.com/exec-software/exec).
   Use its
   [external project driver](source-units.md#check-and-package-a-release-candidate)
   for a source unit or initialize the full starter for a standalone application.
   Keep the project's Djinn manifest, license and version with the code.

   **Every part repository declares `djinn.<name>.nildata` with `versionFile`
   and `licenseFile`.** That declaration and the file it names are what
   Covenant reads to select a release; the starter kit is a way to obtain
   them, not the mechanism itself. Choose the route by how the unit is built,
   which is the question *can someone who clones this alone build it?* A unit
   mounted here declares `driver is "project-unit"` and is built by this
   repository's Djinn, so it does not vendor the kit. An independent guest
   project builds standalone and vendors the full starter whenever the Execute
   toolchain is its build; it uses the external driver only when it already
   carries a self-sufficient toolchain, as a Cargo workspace does. Tooling
   reads the declared file name rather than assuming one. See
   [ADR 0283](adr/0283-require-djinn-management-for-every-part-repository.md).
2. Run Djinn inspection, the integrity and secret audit, and the component
   tests. Publish the component revision and verify a clean checkout.
3. Pin that revision in Anomalous, update the build entry, and exercise the
   consuming artifact. Record the path, URL and commit in the
   [source inventory](../tools/source_units.py) and `.gitmodules`. To build the [Uniscreen
   guest](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#boot-the-uniscreen-in-anomalous),
   initialize Oculus, the display drivers and the default agent with
   `./setup.sh --components`.

The planned CI pipeline will discover packages by area and collect their
versions. Planned system updates will use those packages. Today the root
gitlink selects the tested revision. A repository name is neither a
release nor proof that a package is installed.

See [ADR 0172](adr/0172-adopt-the-gigarepo-layout-and-the-grimoire-term.md),
[versioning](adr/0174-adopt-the-rolling-version-scheme.md) and the
[driver boundary](adr/0243-separate-display-discovery-from-composition.md).
[ADR 0244](adr/0244-name-packages-and-symbols-by-hierarchy.md) records
the naming decision and how to check a new integration.
