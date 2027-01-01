#!/usr/bin/env python3
# Copyright (C) 2008 - 2026 Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT

"""Scan local Git history and a non-ignored source snapshot; never publish reports."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

SCANNER_VERSION = "8.30.1"

# Review these alongside any change to the external repositories' gitlinks.
# Capture the index record even for a checkout with no mounted children.
PINNED_GITLINKS = {
    "grimoire/effigy": "e0ed5963ffa77cb14ae43688b2ebc9ab6562ff43",
    "grimoire/matrix": "6fccf42111aaf8a383719dbd8067e9e752416311",
    "vesper/edid": "0b0fcbd1b4465c3fd26ae667af8aa30c1f9d7d1e",
    "vesper/radeon": "d10af34d8865a5e30ea8314f0bae1ccc73a51c29",
    "vessels/atoma": "a4855a3a341368fe4b8c667eeb46d1573841e2d4",
}
PUBLIC_SOURCES = frozenset({"vesper/edid", "vesper/radeon", "vessels/atoma"})


def git(root: Path, *arguments: str) -> bytes:
    return subprocess.check_output(["git", "-C", str(root), *arguments], stderr=subprocess.PIPE)


def verify_declarations(root: Path) -> None:
    """Match the complete inventory, including URLs, before inspecting children."""
    modules = root / ".gitmodules"
    if modules.is_symlink() or not modules.is_file():
        raise ValueError("missing tracked submodule declaration")
    expected = []
    for name in PINNED_GITLINKS:
        project = name.replace("/", "-")
        url = f"https://github.com/exec-software/exec-anomalous-{project}.git"
        expected.extend([f"submodule.{name}.path\n{name}", f"submodule.{name}.url\n{url}"])
    actual = git(root, "config", "--no-includes", "--file", ".gitmodules", "-z", "--list")
    if sorted(actual.decode().split("\0")) != sorted([*expected, ""]):
        raise ValueError("unexpected submodule declaration")


def verify_checkout(root: Path, name: str) -> None:
    """Require a clean, separate checkout of the exact reviewed commit."""
    path = root / name
    marker = path / ".git"
    if marker.is_symlink() or not marker.exists():
        raise ValueError(f"missing checkout: {name!r}")
    try:
        top = Path(os.fsdecode(git(path, "rev-parse", "--show-toplevel").rstrip(b"\n")))
        revision = git(path, "rev-parse", "HEAD").decode().strip()
    except subprocess.CalledProcessError as exc:
        raise ValueError(f"invalid checkout: {name!r}") from exc
    if top != path or revision != PINNED_GITLINKS[name]:
        raise ValueError(f"unexpected checkout: {name!r}")
    if git(path, "status", "--porcelain=v1", "--untracked-files=all", "--ignore-submodules=none"):
        raise ValueError(f"dirty checkout: {name!r}")


def snapshot(root: Path, destination: Path, *, public_ci=False, child=False) -> list[dict]:
    """Export local files, gitlink records and the sources of checked out units."""
    # Keep raw untracked names separate from index metadata. A filename may
    # itself contain tabs, newlines or text resembling a stage record.
    names = set(git(root, "ls-files", "--others", "--exclude-standard", "-z").split(b"\0"))
    tracked = set()
    gitlinks = {}
    for entry in git(root, "ls-files", "--stage", "-z").split(b"\0"):
        if not entry:
            continue
        header, raw_name = entry.split(b"\t", 1)
        mode, revision, stage = header.split(b" ")
        tracked.add(raw_name)
        if mode == b"160000":
            name = os.fsdecode(raw_name)
            if stage != b"0" or PINNED_GITLINKS.get(name) != revision.decode("ascii"):
                raise ValueError(f"unreviewed Git submodule pin: {name!r}")
            gitlinks[name] = entry
    if child and (gitlinks or b".gitmodules" in tracked):
        raise ValueError("unexpected nested submodule")
    if (public_ci or gitlinks or b".gitmodules" in tracked) and gitlinks.keys() != PINNED_GITLINKS.keys():
        raise ValueError("missing reviewed Git submodule pin")
    if gitlinks:
        if b".gitmodules" not in tracked:
            raise ValueError("missing tracked submodule declaration")
        verify_declarations(root)

    records = []
    for raw_name in sorted((names | tracked) - {b""}):
        name = os.fsdecode(raw_name)
        relative = Path(name)
        if relative.is_absolute() or ".." in relative.parts or relative.as_posix() != name:
            raise ValueError("unsafe Git file path")
        source = root / relative
        if source.is_symlink() or source.resolve() != source:
            raise ValueError(f"review symlinked source entry: {name!r}")
        # Only ordinary tracked files can be recorded as worktree deletions.
        if raw_name in tracked and name not in gitlinks and not source.exists():
            deleted = git(root, "ls-files", "--deleted", "-z", "--", name).split(b"\0")
            if raw_name in deleted:
                records.append({"file": name, "state": "deleted-in-worktree"})
                continue

        target = destination / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        record = {"file": name}
        if name in gitlinks:
            state = "uninitialized-gitlink"
            if not source.is_dir():
                raise ValueError(f"missing submodule directory: {name!r}")
            populated = any(source.iterdir())
            if public_ci and populated != (name in PUBLIC_SOURCES):
                raise ValueError(f"unexpected public CI checkout state: {name!r}")
            if populated:
                # The parent index covers only the commit. Scan the mounted
                # source as well, rejecting local drift or nested submodules.
                verify_checkout(root, name)
                target.mkdir()
                for item in snapshot(source, target, child=True):
                    item["file"] = name + "/" + item["file"]
                    records.append(item)
                target = target / ".gitlink"
                record["file"] = name + "/.gitlink"
                state = "initialized-gitlink"
                if target.exists():
                    raise ValueError(f"reserved audit path in {name!r}")
            target.write_bytes(gitlinks[name] + b"\n")
            record.update(state=state, commit=PINNED_GITLINKS[name])
        else:
            if not source.is_file():
                raise ValueError(f"review non-regular or missing source entry: {name!r}")
            shutil.copyfile(source, target)
        data = target.read_bytes()
        record.update(bytes=len(data), sha256=hashlib.sha256(data).hexdigest())
        records.append(record)
    return records


def run_scan(scanner: str, mode: str, target: Path, config: Path, reports: Path) -> tuple[int, int]:
    report = reports / f"{mode}.json"
    command = [scanner, "git" if mode == "staged" else mode, str(target), "--config", str(config),
               "--redact=100", "--ignore-gitleaks-allow", "--gitleaks-ignore-path=/dev/null",
               "--no-banner", "--no-color", "--max-archive-depth=3", "--timeout=600",
               "--report-format=json", "--report-path", str(report)]
    if mode == "git":
        command += ["--log-opts=--all --full-history"]
    elif mode == "staged":
        command += ["--staged"]
    with (reports / f"{mode}.log").open("x") as output:
        result = subprocess.run(command, stdout=output, stderr=subprocess.STDOUT, check=False)
    if result.returncode not in (0, 1) or not report.exists():
        raise RuntimeError(f"{mode} scanner failed; inspect private logs")
    findings = json.loads(report.read_text())
    if not isinstance(findings, list) or (result.returncode == 0 and findings):
        raise RuntimeError(f"{mode} scanner result is inconsistent")
    return result.returncode, len(findings)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scanner", default="gitleaks", help=f"path to Gitleaks {SCANNER_VERSION}")
    parser.add_argument("--report-dir", required=True, type=Path, help="new private directory outside the checkout")
    parser.add_argument("--public-ci", action="store_true",
                        help="require exactly the three public source checkouts and two private pins")
    args = parser.parse_args()
    os.umask(0o077)
    root = Path(git(Path(__file__).resolve().parent, "rev-parse", "--show-toplevel").decode().strip()).resolve()
    reports = args.report_dir.resolve()
    if reports.exists() or reports == root or root in reports.parents:
        parser.error("report directory must be new and outside the checkout")
    version = subprocess.check_output([args.scanner, "version"], text=True).strip().removeprefix("v")
    if version != SCANNER_VERSION:
        parser.error(f"expected Gitleaks {SCANNER_VERSION}, got a different version")
    config = root / ".gitleaks.toml"
    if not config.is_file():
        parser.error("repository scanner configuration is missing")
    reports.mkdir(parents=True, mode=0o700)
    try:
        with tempfile.TemporaryDirectory(prefix="source-", dir=reports) as temporary:
            exported = Path(temporary)
            files = snapshot(root, exported, public_ci=args.public_ci)
            (reports / "files.json").write_text(json.dumps(files, indent=2) + "\n")
            (reports / "refs.txt").write_bytes(git(root, "show-ref", "--head"))
            tree_status, tree_count = run_scan(args.scanner, "dir", exported, config, reports)
            history_status, history_count = run_scan(args.scanner, "git", root, config, reports)
            staged_status, staged_count = run_scan(args.scanner, "staged", root, config, reports)
        summary = {"scanner_version": version, "head": git(root, "rev-parse", "HEAD").decode().strip(),
                   "source_files": len(files), "tree_findings": tree_count, "history_findings": history_count,
                   "staged_findings": staged_count,
                   "gitlink_pins": sum("commit" in item for item in files),
                   "scope": "local refs, staged changes, tracked/non-ignored working files, "
                            "reviewed pins and checked out unit files, no child history; archive depth 3",
                   "limits": "not a license, IP, vulnerability, artifact, or remote-only-ref clearance"}
        (reports / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
        print(json.dumps(summary))
        return max(tree_status, history_status, staged_status)
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError):
        # Detailed scanner logs stay private. Do not echo source values.
        print("Audit did not complete; inspect the private report directory and configuration.")
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
