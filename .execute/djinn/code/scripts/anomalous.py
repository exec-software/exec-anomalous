# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT
"""Host execution for Djinn's Anomalous freestanding Rust profile."""

from pathlib import Path
import os
import subprocess
import sys
import tomllib

import anomalous_components as components
import anomalous_targets as system
import anomalous_quality as quality


def _required_units(root: Path, name: str) -> tuple[str, ...]:
    if name == "ci":
        return ("oculus", "eidolon")
    if name in (
        "radeon-owner-smoke",
        "uniscreen-image",
        "uniscreen-run",
        "uniscreen-smoke",
        *system._uniscreen_radeon,
        "uniscreen-queue-image",
        "uniscreen-sdma-guest-smoke",
        *system._uniscreen_queue,
    ):
        # Cargo loads the whole workspace before running xtask. Follow its
        # member list so new library and vessel mounts are checked as well.
        manifest = tomllib.loads((root / "Cargo.toml").read_text("utf-8"))
        members = manifest.get("workspace", {}).get("members")
        if not isinstance(members, list) or not all(isinstance(m, str) for m in members):
            raise ValueError("expected a workspace.members list in Cargo.toml")
        mounts = (m for m in members if m.startswith(("crates/", "vessels/")))
        if name == "radeon-owner-smoke":
            return ("vesper/radeon", *mounts)
        return ("oculus", "vesper/radeon", "vesper/edid", "vessels/atoma", *mounts)
    if name in system._radeon_fixtures:
        return ("vesper/radeon",)
    if name == "uniscreen-render-smoke":
        # rustc compiles the standalone rasterizer without Cargo.
        return ("vessels/workspace-service",)
    # The strict VM checks compile the guest model with Atoma.
    if name in system._uniscreen_proofs:
        return ("oculus", "vessels/atoma")
    if name.startswith("ny-vessel-") or name in (
        "check",
        "windows-x64-guest-smoke",
        "windows-x64-getkey",
        "windows-x64-getkey-image",
        "windows-x64-getkey-smoke",
        "windows-x64-selectable-image",
        "windows-x64-selectable-smoke",
        "windows-x64-pair-smoke",
        "windows-x64-recover-smoke",
        "windows-x64-failover-smoke",
        "windows-x64-write-failure-smoke",
        "windows-x64-short-write-smoke",
        "windows-x64-short-continue-smoke",
        "windows-x64-stream-smoke",
        "windows-x64-rot13",
        "windows-x64-rot13-image",
        "windows-x64-rot13-live",
        "windows-x64-rot13-live-smoke",
        "windows-x64-rot13-smoke",
    ):
        return ("oculus",)
    return ()


def dispatch(root: Path, command: str, args: list[str]) -> int:
    if command == "format":
        return quality.format_code(root, args)
    if command in ("scan", "audit"):
        if args:
            print("Usage: ./djinn scan", file=sys.stderr)
            return 2
        return quality.scan(root)
    if command == "doc":
        script = Path(__file__).with_name("anomalous_docs.py")
        return subprocess.run(["/usr/bin/python3", "-I", "-B", script, *args], cwd=root).returncode
    if command == "run" and args[:1] == ["--"]:
        args = args[1:]
    if command == "run" and args:
        name, *args = args
    elif args:
        print(
            f"djinn {command} takes no arguments. Use djinn run -- TARGET [ARG ...].",
            file=sys.stderr,
        )
        return 2
    else:
        name = "image" if command == "build" else command

    base = system.targets()
    extra = components.targets()
    if base.keys() & extra.keys():
        raise RuntimeError("conflicting Djinn target names")
    if name == "list" and not args:
        for target, description in sorted((base | extra).items()):
            print(f"{target:<42} {description}")
        return 0
    if name not in base and name not in extra and name != "ci":
        print(f"Unknown Anomalous target {name!r}. Run ./djinn run -- list.", file=sys.stderr)
        return 2
    for file in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "djinn.anomalous.nildata"):
        path = root / file
        if not path.is_file() or path.is_symlink():
            print(f"djinn: expected a regular {file} in the project root", file=sys.stderr)
            return 2
    for output in ("target", "build"):
        if (root / output).is_symlink():
            print(f"djinn: refusing to use linked output directory {output}", file=sys.stderr)
            return 2
    # xtask resolves these paths relative to the repository, including nested
    # Cargo builds. A host-wide override must not move them outside the tree.
    os.environ["CARGO_TARGET_DIR"] = str(root / "target")
    os.environ.pop("CARGO_BUILD_BUILD_DIR", None)
    os.environ["PYTHONDONTWRITEBYTECODE"] = "1"
    if name == "ci" and args:
        return 2
    required = _required_units(root, name) if (root / ".gitmodules").is_file() else ()
    if required:
        status = subprocess.run(
            [sys.executable, "-I", "-B", "tools/source_units.py", "verify", *required],
            cwd=root,
        ).returncode
        if status:
            return status
    if name in ("image", "ci"):
        status = quality.scan(root)
        if status:
            return status
    if name == "ci":
        status = quality.format_code(root, ["--check"])
        if status:
            return status
        for argv in (
            [str(root / ".execute/djinn.an"), "inspect"],
            ["/usr/bin/python3", "-B", "tools/test_audit_secrets.py"],
            [
                "/usr/bin/python3",
                "-I",
                "-B",
                Path(__file__).with_name("anomalous_docs.py"),
                "build",
            ],
            [
                "/usr/bin/python3",
                "-I",
                "-B",
                Path(__file__).with_name("anomalous_docs.py"),
                "check",
            ],
            [
                "/usr/bin/python3",
                "-B",
                "-m",
                "unittest",
                "discover",
                "-s",
                "tools",
                "-p",
                "test_djinn*.py",
            ],
        ):
            status = subprocess.run(argv, cwd=root).returncode
            if status:
                return status
        for step in ("test", "check", "image", "smoke"):
            status = system.run(root, step, [])
            if status:
                return status
        return 0
    owner = components if name in extra else system
    return owner.run(root, name, args)


def main() -> int:
    root, command, *args = sys.argv[1:]
    if os.environ.pop("DJINN_ANOMALOUS_STDIO", "") == "1":
        # The root launcher explicitly passes the terminal or pipe endpoints.
        # Direct .an calls use NIL's normal bounded, captured process output.
        # Retire the capture pipes in reverse order. This NIL runtime
        # identifies stdout by its poll slot and must see stderr EOF first.
        for stream in (2, 1, 0):
            os.dup2(3 + stream, stream)
            os.close(3 + stream)
    else:
        # With no terminal handoff, NIL captures both streams together.
        os.dup2(1, 2)
    return dispatch(Path(root).resolve(), command, args)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as err:
        sys.exit(err.returncode)
    except FileNotFoundError as err:
        if err.filename == "ruff":
            sys.exit("djinn: Ruff is missing. Run ./setup.sh --formatter.")
        sys.exit(f"djinn: {err}")
    except (OSError, ValueError) as err:
        sys.exit(f"djinn: {err}")
    except KeyboardInterrupt:
        sys.exit(130)
