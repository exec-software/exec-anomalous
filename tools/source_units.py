#!/usr/bin/env python3
# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT
"""List reviewed submodule pins or initialize and verify the public source units."""

import argparse
import re
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import NamedTuple
import subprocess
import sys


# One record per pinned unit, reviewed with the gitlinks. Keep the order of
# .gitmodules: inventory() rebuilds that file from here byte for byte.
#
# Every table below is derived. Four hand-maintained tables keyed on these same
# names is what let vessels/cleanup sit in the pins and in .gitmodules while
# being absent from the releases, so mounting it — which the readme and
# docs/source-units.md both instruct — failed the source audit. A unit cannot
# be added here without saying how it is released and whose identity it carries.
class unit(NamedTuple):
    pin: str
    # The release this repository expects, or None when the image checkout
    # leaves the unit uninitialized by the decision in docs/source-units.md.
    release: str | None
    # True for this repository's own units, which carry the full
    # exec-anomalous-<area>-<project> identity. A guest unit is an independent
    # Execute Starter Kit project and declares its bare project name.
    own: bool
    # The repository a unit is pinned from, when it is not the one unit_url()
    # derives from the mount path. A guest project that was published before
    # the gigarepo naming scheme keeps the name its consumers already use, so
    # the deviation is recorded here instead of being inferred from the path.
    repo: str | None = None


UNITS = {
    "grimoire/effigy": unit("e0ed5963ffa77cb14ae43688b2ebc9ab6562ff43", None, False),
    "grimoire/matrix": unit("6fccf42111aaf8a383719dbd8067e9e752416311", None, False),
    "eidolon": unit("7d87b41978b850c72488db1fdcb424e3762e4f7b", "v1-rc.1", True),
    "oculus": unit("69407a9efd5f8fbc3fd01f5b1d301cc4385b7e0b", "v1-rc.4", True),
    "vessels/cleanup": unit("aca96c4455038b35df35363b25922cae7e92fce1", "v1-rc.1", False),
    "vesper/radeon": unit("6e740c4d55f3aa37c464af42db4b45b3a7e45855", "v1-rc.13", False),
    "vesper/edid": unit("0b0fcbd1b4465c3fd26ae667af8aa30c1f9d7d1e", "v1-rc.1", False),
    "vessels/atoma": unit("a4855a3a341368fe4b8c667eeb46d1573841e2d4", "v1-rc.1", False),
    "rite/covenant-plan": unit("5564a8fc3f5db22d84c20db6a4c220ff3efa2808", "v1-rc.1", False),
    "vessels/covenant": unit("c669d949282bdb47c8129a47f6aec56549fb56d9", "v1-rc.1", False),
    "crates/abi": unit("6fa57b72cc6cfe1cf16ed5875a8143273d977722", "v1-rc.1", True),
    "crates/desktop-compositor": unit("aa0b589c14cfe55c3d7df96c8e2a81ac2b24ad8b", "v1-rc.1", True),
    "crates/desktop-recovery": unit("b9b2e0ae735dafe000580d3027775bc439781d36", "v1-rc.1", True),
    "crates/desktop-renderer": unit("e56c86969e52dfac56e623208856bae9a314bd3d", "v1-rc.1", True),
    "crates/desktop-scene": unit("5d0585190c38b19a9683259de934e14f90417c68", "v1-rc.1", True),
    "crates/desktop-service": unit("137635e80d3c587bbf0c3fb0488febf93e16a820", "v1-rc.1", True),
    "crates/desktop-theme": unit("c8ddfb9412e25aeaf9bdcbe9936f75f455258b49", "v1-rc.1", True),
    "crates/desktop-transport": unit("68f6a9ecbf4cd2d33a48f4ce135c72ed0c99f1d7", "v1-rc.1", True),
    "crates/desktop-workspace": unit("7c736c157c63a6873a69005fcba16fbdac3774ed", "v1-rc.1", True),
    "crates/document-protocol": unit("1dcd0934a432a27034507932db12d0968e4d5183", "v1-rc.1", True),
    "crates/editor-contract": unit("82668bd8495b3ffb3b30397d9ad78a4cc2c6de79", "v1-rc.1", True),
    "crates/elf-adapter": unit("36a6c808fd56de542ca050040617d95107aacd5b", "v1-rc.1", True),
    "crates/macho-adapter": unit("bbdab3bcdc2cea1c1fe5839719d1a082c5200e1a", "v1-rc.5", True),
    "crates/native-runtime": unit("e87ae9e5098214640ce930055f8fccd0bef1cb9c", "v1-rc.1", True),
    "crates/program-executor": unit("f435f044c42543aacfc8cce5c7ea88701ee5e2ee", "v1-rc.1", True),
    "crates/program-flow": unit("13dc368b237f6973f5359ed127d22f481c56eacc", "v1-rc.1", True),
    "crates/program-manifest": unit("7e4b1e426c7e04255e261620ca7482b384231a7f", "v1-rc.1", True),
    "crates/session-router": unit("2b4f94e7e8f5356f1dd0418551ce33b0a07040ac", "v1-rc.1", True),
    "crates/session": unit("60234de27f5c57df37dbb6d8743f479831da8e39", "v1-rc.1", True),
    "crates/veil-protocol": unit("c958b407341bb0b73374be5add96fc24f36c81aa", "v1-rc.1", True),
    "crates/window-surface": unit("0c33515c4a3a7d282a05805ff02265f304731393", "v1-rc.1", True),
    "vessels/darwin-veil": unit("2bc4334c0e91d71089b052edfab3e325c9b2e4f8", "v1-rc.5", True),
    "vessels/elf-loader": unit("a891fcabe9988ae05ca7ae8a7d5923c3f15b05d6", "v1-rc.1", True),
    "vessels/linux-client": unit("8e75097a45b4eeb433ef765753fa0e228c682412", "v1-rc.1", True),
    "vessels/linux-veil": unit("a1d82609b302eb46dcc8fc2ab564d923222e4738", "v1-rc.8", True),
    "vessels/native-client": unit("3d269dfcba391c6c1f457d717ffc4c48b6d11f31", "v1-rc.1", True),
    "vessels/native-document-client": unit(
        "b3e4ebcc8545f3c0490c1f6f687d93109ef0bd19", "v1-rc.1", True
    ),
    "vessels/native-durable-client": unit(
        "44549a01a96cf31002b748dff0b03fac72ae0a89", "v1-rc.1", True
    ),
    "vessels/native-manifest-loader": unit(
        "943451f9394f31ef99c7234974c1238acf9ff26a", "v1-rc.1", True
    ),
    "vessels/native-program-client": unit(
        "e5d655a4556219d58a011ada773bd21ad3902840", "v1-rc.1", True
    ),
    "vessels/native-relaunch-client": unit(
        "6fe9fc6228205796261a9ee181bf959f57735c8e", "v1-rc.1", True
    ),
    "vessels/native-runtime-client": unit(
        "0f3c378689a6c57c35558df549af2d7d44f646f1", "v1-rc.1", True
    ),
    "vessels/ny-probe": unit("afb3c58decf8d1e297b2774e51fcf168cbaafa6d", "v1-rc.1", True),
    "vessels/ny-vessel": unit("f8aad674c2c5302700dec29c5b915a2421f23286", "v1-rc.2", True),
    "vessels/semantic-surface-consumer": unit(
        "2532af3aab953b96bd264a86a95b3622eef9e762", "v1-rc.1", True
    ),
    "vessels/semantic-surface-renderer": unit(
        "939ab488c833818aa6425373255e691700f88dfb", "v1-rc.1", True
    ),
    "vessels/semantic-surface-source": unit(
        "c5bd0bf73f145237bd541039bb6a1f63d6b5d929", "v1-rc.1", True
    ),
    "vessels/supervised-renderer": unit(
        "6135e962d78fdaaa4399513ec016b2d71e2e82de", "v1-rc.1", True
    ),
    "vessels/workspace-service": unit("c602b256ccd645fd5b2de598301b944c035cc4d2", "v1-rc.8", True),
    "vessels/desktop-preferences-probe": unit(
        "5db433b791b3337e62d3e856d4b6ae08ac178052", "v1-rc.1", True
    ),
    "tools/android-ndk": unit("fe030fba2f177204e61a1ccb717abfaa15c270c0", "v1-rc.8", True),
    # Higher rolling version of each side: main advanced Darwin to v1-rc.4,
    # this branch advanced the Windows tools to v1-rc.10.
    "tools/darwin": unit("6185e6610318c714295665de7a0156e5f7b68fb4", "v1-rc.4", True),
    "tools/windows-x64": unit("0fd9593327e2de4690392a9296e5e77105c33065", "v1-rc.14", True),
    "tools/lambda-gestures": unit("d317ab4ac425f46c51895a621ac4b0097bbf21a7", "v1-rc.2", True),
    "assets/frames": unit("c82f5c85d08633f5013644f3d11c851b36763cfe", "v1-rc.1", True),
    "grimoire/darwin": unit("3e47ff532c6ad67051f893396bb52493d9c2045f", "v1-rc.8", True),
    # Guest projects that predate the gigarepo naming scheme. Both are pinned
    # from the repositories their consumers already reference, so `repo` names
    # each one rather than deriving it from the mount path. See ADR 0284.
    "grimoire/hag": unit("93c464c6c6256b142bb0cef3bae3f3eb03b63326", "v4", False, repo="exec-hag"),
    "vessels/beholdd": unit(
        "acd1a7b4a129d28fe6f8891eb4c7cff2a9e0173e", "v6", False, repo="exec-beholdd"
    ),
}
PINNED_GITLINKS = {name: entry.pin for name, entry in UNITS.items()}
# This repository's own units, which the integrated checks mount.
VERSIONS = {name: entry.release for name, entry in UNITS.items() if entry.own}
UNMOUNTED_UNITS = frozenset(name for name, entry in UNITS.items() if entry.release is None)


def mountable(name: str) -> bool:
    """A unit the build may check out, which is any unit with a release."""
    entry = UNITS.get(name)
    return entry is not None and entry.release is not None


def unit_version(name: str) -> str:
    release = UNITS[name].release
    if release is None:
        raise KeyError(name)
    return release


# A label left over from the candidate form that ADR 0386 dropped. Derived, not
# listed: a hand-written mapping of 54 names is the same shape of table this
# file's header warns about, and it would drift the moment a unit rolled.
_candidate = re.compile(r"v(?P<version>\d+)-rc\.(?P<revisions>\d+)")


def rolls_to(name: str) -> str:
    """The whole number a unit's candidate label becomes.

    The first version plus the revisions counted since it, so `v1-rc.13` is
    fourteen states and becomes `v14`. A unit already on a whole number is
    returned unchanged, which is what makes this safe to ask of every unit.
    """
    release = unit_version(name)
    candidate = _candidate.fullmatch(release)
    if candidate is None:
        return release
    return f"v{int(candidate['version']) + int(candidate['revisions'])}"


# What each unit is tracked as becoming, for Djinn to report against. A unit
# whose release is already a whole number maps to itself, so this is the whole
# inventory and not just the part awaiting a roll.
RENUMBERING = {name: rolls_to(name) for name in UNITS if mountable(name)}


def package(name: str) -> str:
    """Name a unit broad to specific: exec-anomalous-<area>-<project>."""
    area, _, project = name.rpartition("/")
    # Eidolon and Oculus are grimoire units mounted at the repository root.
    return f"anomalous-{area or 'grimoire'}-{project}"


def git(root: Path, *args: str) -> bytes:
    return subprocess.check_output(["git", "-C", str(root), *args])


def unit_url(name: str) -> str:
    """The one repository a unit is pinned from, as .gitmodules records it."""
    repository = UNITS[name].repo or f"exec-{package(name)}"
    return f"https://github.com/exec-software/{repository}.git"


def inventory(root: Path) -> None:
    expected = "".join(
        f'[submodule "{name}"]\n\tpath = {name}\n\turl = {unit_url(name)}\n'
        for name in PINNED_GITLINKS
    )
    modules = root / ".gitmodules"
    if modules.is_symlink() or modules.read_bytes() != expected.encode():
        raise ValueError("unexpected submodule paths or repositories in .gitmodules")
    records = git(root, "ls-files", "--stage", "-z").split(b"\0")
    links = {line for line in records if line.startswith(b"160000 ")}
    if links != {f"160000 {sha} 0\t{name}".encode() for name, sha in PINNED_GITLINKS.items()}:
        raise ValueError("submodule pins differ from the reviewed index")


def remote_tip(url: str) -> str:
    """The revision a unit's own repository currently calls its default branch."""
    out = subprocess.run(
        ["git", "ls-remote", url, "HEAD"], capture_output=True, text=True, timeout=120
    )
    if out.returncode != 0:
        raise ConnectionError(out.stderr.strip().splitlines()[-1] if out.stderr.strip() else url)
    line = out.stdout.split()
    if not line:
        raise ConnectionError(f"{url} advertised no HEAD")
    return line[0]


def tips(root: Path) -> int:
    """Compare published default tips with the recorded pins on request.

    A difference can be a pending review, an older release or a separate
    branch. The remote tip alone cannot establish ancestry. Report differences
    without failing, but fail if any remote could not be checked.
    """
    inventory(root)
    different, unreachable = [], []
    for name, entry in UNITS.items():
        try:
            tip = remote_tip(unit_url(name))
        except (ConnectionError, subprocess.TimeoutExpired) as error:
            unreachable.append((name, str(error) or "timed out"))
            continue
        if tip != entry.pin:
            different.append((name, entry.pin, tip))
    for name, pin, tip in different:
        print(f"{name} pin differs from its default branch")
        print(f"  pinned {pin}")
        print(f"  tip    {tip}")
    for name, reason in unreachable:
        print(f"{name}: could not reach {unit_url(name)}: {reason}", file=sys.stderr)
    if different:
        print(
            f"{len(different)} of {len(UNITS)} pins differ. Review the commits before changing "
            "a record in tools/source_units.py and its gitlink together."
        )
    elif not unreachable:
        print(f"Every pin is current: {len(UNITS)} checked.")
    return 1 if unreachable else 0


def verify_checkout(root: Path, name: str) -> None:
    """Require a real, clean, pinned worktree with matching release metadata."""
    path = root / name
    setup = f"python3 -I -B tools/source_units.py init {name}"
    if path.resolve() != path or not (path / ".git").exists() or (path / ".git").is_symlink():
        raise ValueError(f"missing {name} checkout. Run {setup}")
    try:
        toplevel = git(path, "rev-parse", "--show-toplevel").decode().strip()
    except subprocess.CalledProcessError as error:
        # A populated directory whose `.git` is not a real gitdir reaches here.
        # Report it as the unusable checkout it is, not as a subprocess failure.
        raise ValueError(f"missing {name} checkout. Run {setup}") from error
    if Path(toplevel) != path:
        raise ValueError(f"expected a separate checkout at {name}")
    if git(path, "rev-parse", "HEAD").decode().strip() != PINNED_GITLINKS[name]:
        raise ValueError(
            f"{name} is at a different revision. Save your work and review git submodule status. "
            f"To switch a clean checkout, run git submodule update --checkout -- {name} "
            "or use a fresh clone. See docs/source-units.md"
        )
    if git(path, "status", "--porcelain=v1", "--untracked-files=all", "--ignore-submodules=none"):
        raise ValueError(f"save changes in {name} before checking the integration")
    if (path / ".gitmodules").exists() or any(
        line.startswith(b"160000 ") for line in git(path, "ls-files", "--stage", "-z").split(b"\0")
    ):
        raise ValueError(f"unexpected nested submodule in {name}")
    # This repository's own units carry the full package identity. A guest
    # unit is an independent project, so only its declared name is checked.
    project = package(name) if UNITS[name].own else Path(name).name
    manifest = path / f"djinn.{project}.nildata"
    if manifest.is_symlink() or not manifest.is_file():
        raise ValueError(f"missing project metadata in {name}")
    declared = manifest.read_text().splitlines()
    # Read the version from the file the manifest declares, which is the one
    # Djinn and Covenant read. Assuming a fixed lowercase `version` silently
    # excluded every guest project that ships `VERSION`, so a unit could be
    # correctly packaged and still fail this check for its spelling.
    names = [line.strip() for line in declared if line.strip().startswith('versionFile is "')]
    version = path / (names[0].split('"')[1] if names else "version")
    if version.is_symlink() or not version.is_file():
        raise ValueError(f"missing project metadata in {name}")
    fields = {
        '  schema is "djinn.project.v1"',
        f'  name is "{project}"',
        f'  version is "{unit_version(name)}"',
    }
    if UNITS[name].own:
        fields.add('    driver is "project-unit"')
    if version.read_text().strip() != unit_version(name) or not fields.issubset(declared):
        raise ValueError(f"unexpected package identity or version in {name}")


# Bound both network fan-out and local Git processes on large workspaces.
JOBS = 8


def prepare(root: Path, names: list[str], initialize: bool) -> None:
    inventory(root)
    if not all(map(mountable, names)):
        raise ValueError("only released source units can be mounted")
    missing, present = [], []
    for name in names:
        path = root / name
        if path.is_symlink() or path.resolve() != path or (path.exists() and not path.is_dir()):
            raise ValueError(f"expected an ordinary submodule directory at {name}")
        if initialize and (not path.exists() or not any(path.iterdir())):
            missing.append(name)
        elif initialize and not (path / ".git").exists():
            raise ValueError(
                f"{name} contains local files. Save them outside the mount or use a fresh clone "
                "before running setup again. See docs/source-units.md"
            )
        else:
            present.append(name)

    def verify(name: str) -> None:
        verify_checkout(root, name)

    with ThreadPoolExecutor(max_workers=JOBS) as workers:
        # Finish every local check before asking Git to initialize anything.
        # One Git invocation owns the parent index and parallelizes the clones.
        list(workers.map(verify, present))
        if missing:
            subprocess.run(
                [
                    "git",
                    "-C",
                    root,
                    "submodule",
                    "update",
                    "--init",
                    "--checkout",
                    f"--jobs={JOBS}",
                    "--",
                    *missing,
                ],
                check=True,
            )
            list(workers.map(verify, missing))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("list", "init", "verify", "tips"))
    parser.add_argument(
        "units",
        nargs="*",
        metavar="UNIT",
        help="unit paths (defaults to the development workspace)",
    )
    parser.add_argument(
        "--components", action="store_true", help="include all optional public components"
    )
    args = parser.parse_args()
    if (args.units or args.components) and args.action not in ("init", "verify"):
        parser.error("select units only with init or verify")
    if args.components and args.units:
        parser.error("choose either --components or individual unit paths")
    if not all(map(mountable, args.units)):
        parser.error("name released source units only")
    root = Path(__file__).resolve().parents[1]
    if args.action == "tips":
        # Contacts each unit's repository, so it is only ever run on request.
        return tips(root)
    if args.action == "list":
        inventory(root)
        names = PINNED_GITLINKS
    else:
        if args.components:
            names = [name for name in UNITS if mountable(name)]
        else:
            names = args.units or list(VERSIONS)
        prepare(root, names, args.action == "init")
    for name in names:
        print(name, unit_version(name) if mountable(name) else "external", PINNED_GITLINKS[name])
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(f"source units: {error}")
