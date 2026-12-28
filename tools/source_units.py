#!/usr/bin/env python3
# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT
"""List reviewed submodule pins or initialize and verify the optional source units."""

import argparse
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


UNITS = {
    "grimoire/effigy": unit("e0ed5963ffa77cb14ae43688b2ebc9ab6562ff43", None, False),
    "grimoire/matrix": unit("6fccf42111aaf8a383719dbd8067e9e752416311", None, False),
    "eidolon": unit("7d87b41978b850c72488db1fdcb424e3762e4f7b", "v1-rc.1", True),
    "oculus": unit("136cb50877216910a5dd9e24ee05733b27f60eb0", "v1-rc.1", True),
    "vessels/cleanup": unit("8b76691b674fe85e5e00ecb1323532e3209e41b4", "v1-rc.1", False),
    "vesper/radeon": unit("673c7aae519266b59ef2eb2afbcfb608085773a1", "v1-rc.1", False),
    "vesper/edid": unit("0b0fcbd1b4465c3fd26ae667af8aa30c1f9d7d1e", "v1-rc.1", False),
    "vessels/atoma": unit("a4855a3a341368fe4b8c667eeb46d1573841e2d4", "v1-rc.1", False),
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


def package(name: str) -> str:
    """Name a unit broad to specific: exec-anomalous-<area>-<project>."""
    area, _, project = name.rpartition("/")
    # Eidolon and Oculus are grimoire units mounted at the repository root.
    return f"anomalous-{area or 'grimoire'}-{project}"


def package(name: str) -> str:
    """Name a unit broad to specific: exec-anomalous-<area>-<project>."""
    area, _, project = name.rpartition("/")
    # Eidolon and Oculus are grimoire units mounted at the repository root.
    return f"anomalous-{area or 'grimoire'}-{project}"


def git(root: Path, *args: str) -> bytes:
    return subprocess.check_output(["git", "-C", str(root), *args])


def unit_url(name: str) -> str:
    """The one repository a unit is pinned from, as .gitmodules records it."""
    return f"https://github.com/exec-software/exec-{package(name)}.git"


def inventory(root: Path) -> None:
    expected = "".join(
        f'[submodule "{name}"]\n\tpath = {name}\n\turl = {unit_url(name)}\n'
        for name in PINNED_GITLINKS
    )
    modules = root / ".gitmodules"
    if modules.is_symlink() or modules.read_text() != expected:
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
    """Report pinned units whose own repository has moved past the pin.

    Work merged in a unit is not reachable from this repository until the pin
    advances, so it can be landed and absent at the same time. The Oculus
    lattice snap sat merged and out of the image for exactly this reason, and
    nothing asked the question.

    Contacts each unit's repository, so it is never part of ./djinn ci and runs
    only when asked. Being behind is often deliberate, a pin being a reviewed
    revision rather than a moving target, so a stale pin is reported and not a
    failure. A remote that cannot be reached is a failure, because then the
    report is incomplete and silence about a unit would read as agreement.
    """
    inventory(root)
    behind, unreachable = [], []
    for name, entry in UNITS.items():
        try:
            tip = remote_tip(unit_url(name))
        except (ConnectionError, subprocess.TimeoutExpired) as error:
            unreachable.append((name, str(error) or "timed out"))
            continue
        if tip != entry.pin:
            behind.append((name, entry.pin, tip))
    for name, pin, tip in behind:
        print(f"{name} is pinned behind its repository:")
        print(f"  pinned {pin}")
        print(f"  tip    {tip}")
    for name, reason in unreachable:
        print(f"{name}: could not reach {unit_url(name)}: {reason}", file=sys.stderr)
    if behind:
        print(
            f"{len(behind)} of {len(UNITS)} pins are behind. Review the unit's commits, then "
            "advance its record in tools/source_units.py and its gitlink together."
        )
    elif not unreachable:
        print(f"Every pin is current: {len(UNITS)} checked.")
    return 1 if unreachable else 0


def verify_checkout(root: Path, name: str) -> None:
    """Require a real, clean, pinned worktree with matching release metadata."""
    path = root / name
    if path.resolve() != path or not (path / ".git").exists() or (path / ".git").is_symlink():
        raise ValueError(f"missing {name} checkout. Run ./setup.sh --components")
    try:
        toplevel = git(path, "rev-parse", "--show-toplevel").decode().strip()
    except subprocess.CalledProcessError as error:
        # A populated directory whose `.git` is not a real gitdir reaches here.
        # Report it as the unusable checkout it is, not as a subprocess failure.
        raise ValueError(f"missing {name} checkout. Run ./setup.sh --components") from error
    if Path(toplevel) != path:
        raise ValueError(f"expected a separate checkout at {name}")
    if git(path, "rev-parse", "HEAD").decode().strip() != PINNED_GITLINKS[name]:
        raise ValueError(f"{name} is at a different revision. See docs/source-units.md")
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
    version = path / "version"
    if any(p.is_symlink() or not p.is_file() for p in (version, manifest)):
        raise ValueError(f"missing project metadata in {name}")
    fields = {
        '  schema is "djinn.project.v1"',
        f'  name is "{project}"',
        f'  version is "{unit_version(name)}"',
    }
    if UNITS[name].own:
        fields.add('    driver is "project-unit"')
    if version.read_text().strip() != unit_version(name) or not fields.issubset(
        manifest.read_text().splitlines()
    ):
        raise ValueError(f"unexpected package identity or version in {name}")


def prepare(root: Path, names: list[str], initialize: bool) -> None:
    inventory(root)
    missing = []
    for name in names:
        path = root / name
        if path.is_symlink() or (path.exists() and not path.is_dir()):
            raise ValueError(f"expected an ordinary submodule directory at {name}")
        if initialize and (not path.exists() or not any(path.iterdir())):
            missing.append(name)
        else:
            verify_checkout(root, name)
    if missing:
        # Never move a populated checkout, select a branch tip or recurse.
        subprocess.run(
            ["git", "-C", root, "submodule", "update", "--init", "--checkout", "--", *missing],
            check=True,
        )
        for name in missing:
            verify_checkout(root, name)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("list", "init", "verify", "tips"))
    parser.add_argument(
        "units", nargs="*", metavar="UNIT", help="a mountable unit path (default all of them)"
    )
    args = parser.parse_args()
    if not all(map(mountable, args.units)) or (args.action in ("list", "tips") and args.units):
        parser.error("name mountable units only with init or verify")
    root = Path(__file__).resolve().parents[1]
    if args.action == "tips":
        # Contacts each unit's repository, so it is only ever run on request.
        return tips(root)
    if args.action == "list":
        inventory(root)
        names = PINNED_GITLINKS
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
