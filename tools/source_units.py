#!/usr/bin/env python3
# Copyright (C) 2008 - 2026 Execute Software. All rights reserved.
# SPDX-License-Identifier: MIT
"""List reviewed submodule pins or initialize and verify the two optional source units."""

import argparse
from pathlib import Path
import subprocess
import sys


# Review this inventory with the gitlinks. Effigy and Matrix remain separate
# external checkouts and are never downloaded by this helper.
PINNED_GITLINKS = {
    "grimoire/effigy": "e0ed5963ffa77cb14ae43688b2ebc9ab6562ff43",
    "grimoire/matrix": "6fccf42111aaf8a383719dbd8067e9e752416311",
    "eidolon": "7d87b41978b850c72488db1fdcb424e3762e4f7b",
    "oculus": "18cadca28938791838123244649369e5e305dd7a",
    "vessels/cleanup": "8b76691b674fe85e5e00ecb1323532e3209e41b4",
}
VERSIONS = {"eidolon": "v1-rc.1", "oculus": "v1-rc.1"}


def package(name: str) -> str:
    """Name a unit broad to specific: exec-anomalous-<area>-<project>."""
    area, _, project = name.rpartition("/")
    # Eidolon and Oculus are grimoire units mounted at the repository root.
    return f"anomalous-{area or 'grimoire'}-{project}"


def git(root: Path, *args: str) -> bytes:
    return subprocess.check_output(["git", "-C", str(root), *args])


def inventory(root: Path) -> None:
    expected = "".join(
        f'[submodule "{name}"]\n\tpath = {name}\n'
        f"\turl = https://github.com/exec-software/exec-{package(name)}.git\n"
        for name in PINNED_GITLINKS
    )
    modules = root / ".gitmodules"
    if modules.is_symlink() or modules.read_text() != expected:
        raise ValueError("unexpected submodule paths or repositories in .gitmodules")
    records = git(root, "ls-files", "--stage", "-z").split(b"\0")
    links = {line for line in records if line.startswith(b"160000 ")}
    if links != {f"160000 {sha} 0\t{name}".encode() for name, sha in PINNED_GITLINKS.items()}:
        raise ValueError("submodule pins differ from the reviewed index")


def verify_checkout(root: Path, name: str) -> None:
    """Require a real, clean, pinned worktree with matching release metadata."""
    path = root / name
    if path.resolve() != path or not (path / ".git").exists() or (path / ".git").is_symlink():
        raise ValueError(f"missing {name} checkout. Run ./setup.sh --components")
    if Path(git(path, "rev-parse", "--show-toplevel").decode().strip()) != path:
        raise ValueError(f"expected a separate checkout at {name}")
    if git(path, "rev-parse", "HEAD").decode().strip() != PINNED_GITLINKS[name]:
        raise ValueError(f"{name} is at a different revision. See docs/source-units.md")
    if git(path, "status", "--porcelain=v1", "--untracked-files=all", "--ignore-submodules=none"):
        raise ValueError(f"save changes in {name} before checking the integration")
    if (path / ".gitmodules").exists() or any(
        line.startswith(b"160000 ") for line in git(path, "ls-files", "--stage", "-z").split(b"\0")
    ):
        raise ValueError(f"unexpected nested submodule in {name}")
    project = package(name)
    version = path / "version"
    manifest = path / f"djinn.{project}.nildata"
    if any(p.is_symlink() or not p.is_file() for p in (version, manifest)):
        raise ValueError(f"missing project metadata in {name}")
    fields = {
        '  schema is "djinn.project.v1"',
        f'  name is "{project}"',
        f'  version is "{VERSIONS[name]}"',
        '    driver is "project-unit"',
    }
    if version.read_text().strip() != VERSIONS[name] or not fields.issubset(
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
    parser.add_argument("action", choices=("list", "init", "verify"))
    parser.add_argument("units", nargs="*", metavar="UNIT", help="eidolon or oculus (default both)")
    args = parser.parse_args()
    if set(args.units) - VERSIONS.keys() or (args.action == "list" and args.units):
        parser.error("specify eidolon or oculus only with init or verify")
    root = Path(__file__).resolve().parents[1]
    if args.action == "list":
        inventory(root)
        names = PINNED_GITLINKS
    else:
        names = args.units or list(VERSIONS)
        prepare(root, names, args.action == "init")
    for name in names:
        print(name, VERSIONS.get(name, "external"), PINNED_GITLINKS[name])
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(f"source units: {error}")
