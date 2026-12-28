#!/usr/bin/env python3
# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT
"""List reviewed submodule pins or initialize and verify the public source units."""

import argparse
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


UNITS = {
    "grimoire/effigy": unit("e0ed5963ffa77cb14ae43688b2ebc9ab6562ff43", None, False),
    "grimoire/matrix": unit("6fccf42111aaf8a383719dbd8067e9e752416311", None, False),
    "eidolon": unit("7d87b41978b850c72488db1fdcb424e3762e4f7b", "v1-rc.1", True),
    "oculus": unit("136cb50877216910a5dd9e24ee05733b27f60eb0", "v1-rc.1", True),
    "vessels/cleanup": unit("8b76691b674fe85e5e00ecb1323532e3209e41b4", "v1-rc.1", False),
    "vesper/radeon": unit("673c7aae519266b59ef2eb2afbcfb608085773a1", "v1-rc.1", False),
    "vesper/edid": unit("0b0fcbd1b4465c3fd26ae667af8aa30c1f9d7d1e", "v1-rc.1", False),
    "vessels/atoma": unit("a4855a3a341368fe4b8c667eeb46d1573841e2d4", "v1-rc.1", False),
    "crates/abi": unit("74d44fdd11cc45cb23e21e7b216a86b649f4665e", "v0.1.0", True),
    "crates/desktop-compositor": unit("942734bfffd77d5345d452a58121fd3ac948402a", "v0.1.0", True),
    "crates/desktop-recovery": unit("90119604d5f19e07c22e98e8cbf99806ac25a695", "v0.1.0", True),
    "crates/desktop-renderer": unit("2509f475542ac26955f5c4417b855717e061a75d", "v0.1.0", True),
    "crates/desktop-scene": unit("79edb5f6107fdc2d7f913c67a87062b90f78372a", "v0.1.0", True),
    "crates/desktop-service": unit("5f4d1a3ccfd54305ab34e8612cbb253e6318cab9", "v0.1.0", True),
    "crates/desktop-theme": unit("3f14a4afbf0436d37f11391d3ce2892899c46914", "v0.1.0", True),
    "crates/desktop-transport": unit("e10d9d6fe699c6651ed44f32a7d1bf6687d84c0c", "v0.1.0", True),
    "crates/desktop-workspace": unit("7277bf781734a422232da1b327711b9acc2ba4fe", "v0.1.0", True),
    "crates/document-protocol": unit("2697aadb26490c4ee2ce0be9ee5b6c67553b872c", "v0.1.0", True),
    "crates/editor-contract": unit("bcd483c2df248e478518c6ca62e78f44ea1065b1", "v0.1.0", True),
    "crates/elf-adapter": unit("4d1d03fab1abb9a5522e8a698e33d922f1838d28", "v0.1.0", True),
    "crates/macho-adapter": unit("07a616f6f8cf562e8635ade7db5fd6e5b228288c", "v0.1.0", True),
    "crates/native-runtime": unit("bbf1301055434d7ebb2c17973a6119aee7dacc36", "v0.1.0", True),
    "crates/program-executor": unit("035d6e5797e3d0a94fb9af3d6c69bfd46a816e23", "v0.1.0", True),
    "crates/program-flow": unit("9e51df83dc55f17430f1ddd9a0f5f276af5b1164", "v0.1.0", True),
    "crates/program-manifest": unit("ef960ecb0c074f706830101a21e36453e0957bc5", "v0.1.0", True),
    "crates/session-router": unit("569dc16cb65040e3e67eeabf88ba8955a64fe771", "v0.1.0", True),
    "crates/session": unit("b8bcf297de816bc7ce29f5de413af9a8229cef63", "v0.1.0", True),
    "crates/veil-protocol": unit("c3044d6aafbabad5d31d89952caf6af8f36291e3", "v0.1.0", True),
    "crates/window-surface": unit("f8e48903a27e5b3a0672236c5e6067532881ea8c", "v0.1.0", True),
    "vessels/darwin-veil": unit("c82007d12dd63bef946b9d3a41288b923a386218", "v1-rc.1", True),
    "vessels/elf-loader": unit("11888cb511764732ff46f0273c716fc586a0d368", "v0.1.0", True),
    "vessels/linux-client": unit("f16323b7d0f08dc40772cae21d01883181638567", "v0.1.0", True),
    "vessels/linux-veil": unit("7db4a7b35f200da284150d1e701c76e73ff7be09", "v0.1.0", True),
    "vessels/native-client": unit("bc57a564b77f56d9420d41a941b823e16444d6cb", "v0.1.0", True),
    "vessels/native-document-client": unit(
        "efd3f6db79617dc36315fa3f9acee06153c5030a", "v0.1.0", True
    ),
    "vessels/native-durable-client": unit(
        "af020890d5ceca9007696d5be89bc00e7982fd24", "v0.1.0", True
    ),
    "vessels/native-manifest-loader": unit(
        "85ee32f50bfc42ace77f8c2abfbaeba03bf44d67", "v0.1.0", True
    ),
    "vessels/native-program-client": unit(
        "e9736ffec2b28d825149368616f76f591e25ccdb", "v0.1.0", True
    ),
    "vessels/native-relaunch-client": unit(
        "6b9586930d149f0ac6a0a6cb49c6366c435e4c6d", "v0.1.0", True
    ),
    "vessels/native-runtime-client": unit(
        "103c01fb46d82b3d92e274d19a92a059bb9c67ce", "v0.1.0", True
    ),
    "vessels/ny-probe": unit("afb3c58decf8d1e297b2774e51fcf168cbaafa6d", "v1-rc.1", True),
    "vessels/ny-vessel": unit("4da68551cbde87b44cc6324ad62cbeb1157cbd07", "v1-rc.1", True),
    "vessels/semantic-surface-consumer": unit(
        "eb96f7fe63633bad5acf226d3f4f67fc526ac32e", "v0.1.0", True
    ),
    "vessels/semantic-surface-renderer": unit(
        "353a2f9b40004e9c0a4398450bce9259f2267f2b", "v0.1.0", True
    ),
    "vessels/semantic-surface-source": unit(
        "3a52c216f8ca57838678143d1ccbbedea9e69000", "v0.1.0", True
    ),
    "vessels/supervised-renderer": unit("a1c98f7c60c763c33205a84f877bc534dd7f1a93", "v0.1.0", True),
    "vessels/workspace-service": unit("5e3a13e329991c17a8f81ce35a3320f774544bcc", "v0.1.0", True),
    "vessels/desktop-preferences-probe": unit(
        "3e7e68eaf15f7a8501ade7d0640c79196580ef27", "v0.1.0", True
    ),
    "tools/android-ndk": unit("f57f75f6791d4720cee2d525d8a2fd286aa40307", "v1-rc.1", True),
    "tools/darwin": unit("2c25b09e0a0ed464a4c6a59c7643016d391450f0", "v1-rc.1", True),
    "tools/windows-x64": unit("a811d4984623d6525d254be8de529d333e757a55", "v1-rc.1", True),
    "tools/lambda-gestures": unit("e37868431c34d6cd628f6a58fa4e1222b8822c0f", "v1-rc.1", True),
    "assets/frames": unit("c82f5c85d08633f5013644f3d11c851b36763cfe", "v1-rc.1", True),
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
