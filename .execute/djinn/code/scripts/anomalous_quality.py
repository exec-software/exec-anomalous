# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT
"""Anomalous source checks. No automatic downloads or published audit reports."""

import os
from pathlib import Path
import subprocess
import sys
import tempfile


def _tool(root: Path, name: str) -> str:
    path = root / ".execute/djinn-runtime/tools" / name
    return os.environ.get(name.upper()) or (str(path) if path.is_file() else name)


def branches(root: Path, args: list[str]) -> int:
    """Report local branches holding commits that reach no remote.

    Work kept only on one machine is invisible to every other check: the Darwin
    adapter sat unpushed on a single disk for nine commits and 4,899 insertions
    while CI stayed green, because nothing asks the question. This asks it.

    Advisory by design. Local work in progress is ordinary, not a defect, so a
    report is never a failure and this stays out of ./djinn ci, where a checkout
    has no local branches to report on anyway.
    """
    if args:
        print("Usage: ./djinn branches", file=sys.stderr)
        return 2
    listing = subprocess.run(
        ["git", "for-each-ref", "--format=%(refname:short)", "refs/heads"],
        cwd=root,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.split()
    found = []
    for name in listing:
        # Commits on this branch that no remote-tracking ref can reach. Counting
        # against every remote at once is what makes a second remote, or a
        # branch pushed under another name, count as published.
        count = subprocess.run(
            ["git", "rev-list", "--count", name, "--not", "--remotes"],
            cwd=root,
            capture_output=True,
            text=True,
            check=True,
        ).stdout.strip()
        if count and count != "0":
            found.append((int(count), name))
    if not found:
        print(f"Every local branch is published: {len(listing)} checked.")
        return 0
    print(f"{len(found)} of {len(listing)} local branches hold commits that reach no remote:")
    for count, name in sorted(found, reverse=True):
        print(f"  {name:<44} {count} commit(s)")
    print("Push a branch to preserve it, or delete it if its work landed elsewhere.")
    return 0


def scan(root: Path) -> int:
    """Verify the bundle and Git object store before checking the source and history."""
    for argv in (
        ["sha256sum", "--check", ".execute/djinn.sha256"],
        ["git", "fsck", "--full", "--no-dangling"],
    ):
        status = subprocess.run(argv, cwd=root).returncode
        if status:
            return status
    with tempfile.TemporaryDirectory(prefix="anomalous-audit-") as private:
        report = Path(private) / "report"
        return subprocess.run(
            [
                sys.executable,
                "-I",
                "-B",
                "tools/audit_secrets.py",
                "--scanner",
                _tool(root, "gitleaks"),
                "--report-dir",
                str(report),
            ],
            cwd=root,
        ).returncode


def format_code(root: Path, args: list[str]) -> int:
    if len(args) != len(set(args)) or set(args) - {"--check", "--all-python"}:
        print("Usage: ./djinn format [--check] [--all-python]", file=sys.stderr)
        return 2
    check = ["--check"] if "--check" in args else []
    scripts = root / ".execute/djinn/code/scripts"
    paths = sorted(scripts.glob("anomalous*.py")) + sorted((root / "tools").glob("test_djinn*.py"))
    if (root / "tools/source_units.py").is_file():
        paths.append(root / "tools/source_units.py")
    if "--all-python" in args:
        names = subprocess.check_output(["git", "ls-files", "-z", "*.py"], cwd=root)
        paths = [root / os.fsdecode(n) for n in names.split(b"\0") if n]
    if not paths or any(not path.is_file() or path.resolve() != path for path in paths):
        raise ValueError("expected regular Python source files within the checkout")
    ruff = _tool(root, "ruff")
    version = subprocess.check_output([ruff, "--version"], text=True, cwd=root).strip()
    if version != "ruff 0.14.10":
        raise ValueError("expected Ruff 0.14.10. Run ./setup.sh --formatter")
    for argv in (
        ["cargo", "fmt", "--all", "--", *check],
        [
            ruff,
            "format",
            "--isolated",
            "--no-cache",
            "--line-length",
            "100",
            "--target-version",
            "py311",
            *check,
            "--",
            *paths,
        ],
    ):
        status = subprocess.run(argv, cwd=root).returncode
        if status:
            return status
    return 0


if __name__ == "__main__":
    # Reached as a Djinn target, which spawns host tools rather than importing
    # them. ./djinn run -- branches is the supported spelling.
    if sys.argv[1:2] != ["branches"]:
        print("Usage: anomalous_quality.py branches", file=sys.stderr)
        sys.exit(2)
    sys.exit(branches(Path.cwd(), sys.argv[2:]))
