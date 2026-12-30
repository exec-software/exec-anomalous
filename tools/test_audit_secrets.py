#!/usr/bin/env python3
# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT

"""Small, offline tests for the audit helper; Gitleaks itself is not required."""

import contextlib
import hashlib
import importlib.util
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


SPEC = importlib.util.spec_from_file_location(
    "audit_secrets", Path(__file__).with_name("audit_secrets.py")
)
audit = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(audit)


class AuditTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name).resolve()
        self.repository = self.root / "repository"
        self.repository.mkdir()
        self.git("init", "--quiet", "--initial-branch=main", "--template=")
        self.script = self.repository / "tools/audit_secrets.py"
        self.script.parent.mkdir()
        self.script.write_text("# fixture\n")
        self.config = self.repository / ".gitleaks.toml"
        self.config.write_text("[extend]\nuseDefault = true\n")
        self.git("add", ".")
        self.git("commit", "--quiet", "-m", "fixture")
        self.reports = self.root / "reports"
        self.exported = self.root / "exported"
        self.exported.mkdir()

    def git(self, *arguments):
        return subprocess.run(
            [
                "git", "-C", str(self.repository),
                "-c", "user.name=Audit tests",
                "-c", "user.email=audit@example.invalid",
                "-c", "commit.gpgsign=false", *arguments,
            ],
            check=True, capture_output=True,
        ).stdout

    def main(self, scanner=None, *, version=None, report_dir=None):
        output = io.StringIO()
        original_check_output = subprocess.check_output

        def check_output(command, *args, **kwargs):
            if command == ["fixture-scanner", "version"]:
                return version if version is not None else audit.SCANNER_VERSION + "\n"
            return original_check_output(command, *args, **kwargs)

        previous_umask = os.umask(0o077)
        try:
            with (
                patch.object(audit, "__file__", str(self.script)),
                patch.object(sys, "argv", [
                    str(self.script), "--scanner", "fixture-scanner",
                    "--report-dir", str(report_dir or self.reports),
                ]),
                patch.object(audit.subprocess, "check_output", side_effect=check_output),
                patch.object(audit, "run_scan", side_effect=scanner) as scans,
                contextlib.redirect_stdout(output),
                contextlib.redirect_stderr(output),
            ):
                try:
                    status = audit.main()
                except SystemExit as error:
                    status = error.code
        finally:
            os.umask(previous_umask)
        return status, output.getvalue(), scans

    @unittest.skipUnless(os.getenv("ANOMALOUS_TEST_GITLEAKS"), "optional pinned scanner check")
    def test_beholdd_public_header_digest_matches_only_its_two_records(self):
        scanner = os.environ["ANOMALOUS_TEST_GITLEAKS"]
        version = subprocess.check_output([scanner, "version"], text=True)
        self.assertEqual(version.strip().removeprefix("v"), audit.SCANNER_VERSION)
        config = Path(audit.__file__).resolve().parents[1] / ".gitleaks.toml"
        folder = self.exported / "vessels/beholdd/tools/hip"
        folder.mkdir(parents=True)
        # The reviewed public checksum in both September qualification reports.
        digest = "0c2270e8f18150798e969daec4838ef84d0bc761394ecc933268e8eda149b37e"
        line = "hip_runtime_api_header_sha256=" + digest
        expected = set()
        for kind in ("results", "static"):
            path = folder / f"graph-replay-{kind}-2026-09-08.md"
            path.write_text(f"{line}\n{line}\n{line[:-1]}0\nother_{line}\n")
            expected.update((path, number) for number in (3, 4))
        for path in (folder / "other.md", self.exported / "graph-replay-static-2026-09-08.md"):
            path.write_text(line + "\n")
            expected.add((path, 1))

        self.reports.mkdir(mode=0o700)
        self.assertEqual(
            audit.run_scan(scanner, "dir", self.exported, config, self.reports),
            (1, len(expected)),
        )
        findings = json.loads((self.reports / "dir.json").read_text())
        self.assertEqual(
            {(Path(row["File"]), row["StartLine"]) for row in findings}, expected
        )

    def test_snapshot_includes_tracked_and_untracked_but_not_untracked_ignored(self):
        (self.repository / ".gitignore").write_text("*.local\n")
        (self.repository / "tracked.local").write_text("tracked\n")
        self.git("add", "--force", "tracked.local")
        (self.repository / "ignored.local").write_text("ignored\n")
        (self.repository / "untracked.txt").write_text("new\n")
        records = audit.snapshot(self.repository, self.exported)
        names = {record["file"] for record in records}
        self.assertIn("tracked.local", names)
        self.assertIn("untracked.txt", names)
        self.assertNotIn("ignored.local", names)
        self.assertEqual((self.exported / "untracked.txt").read_text(), "new\n")
        for record in records:
            self.assertEqual(record["bytes"], (self.exported / record["file"]).stat().st_size)
            self.assertEqual(len(record["sha256"]), 64)

    def test_tracked_deletion_is_explicitly_recorded(self):
        self.script.unlink()
        records = audit.snapshot(self.repository, self.exported)
        self.assertIn({"file": "tools/audit_secrets.py", "state": "deleted-in-worktree"}, records)

    def test_file_and_parent_symlinks_fail_closed(self):
        outside = self.root / "outside.txt"
        outside.write_text("private fixture\n")
        link = self.repository / "link.txt"
        link.symlink_to(outside)
        with self.assertRaises(ValueError):
            audit.snapshot(self.repository, self.exported)
        link.unlink()
        self.script.unlink()
        self.script.parent.rmdir()
        self.script.parent.symlink_to(self.root, target_is_directory=True)
        with self.assertRaises(ValueError):
            audit.snapshot(self.repository, self.exported)
        self.assertFalse((self.exported / "link.txt").exists())

    def test_submodule_is_not_silently_omitted(self):
        revision = self.git("rev-parse", "HEAD").decode().strip()
        self.git("update-index", "--add", "--cacheinfo", f"160000,{revision},nested")
        (self.repository / "nested").mkdir()
        with self.assertRaises(ValueError):
            audit.snapshot(self.repository, self.exported)

    def add_reviewed_gitlinks(self):
        # Mirror the reviewed inventory rather than restating it, so a repinned
        # unit does not quietly leave this fixture behind.
        pins = dict(audit.PINNED_GITLINKS)
        for name, revision in pins.items():
            (self.repository / name).mkdir(parents=True)
            self.git("update-index", "--add", "--cacheinfo", f"160000,{revision},{name}")
        modules = self.repository / ".gitmodules"
        modules.write_text("".join(f'[submodule "{name}"]\n\tpath = {name}\n' for name in pins))
        self.git("add", ".gitmodules")
        return pins

    def test_empty_reviewed_gitlinks_are_scanned_as_index_records(self):
        pins = self.add_reviewed_gitlinks()
        ordinary = self.repository / "grimoire/readme.md"
        ordinary.write_text("ordinary source\n")

        def scan(scanner, mode, target, config, reports):
            if mode == "dir":
                records = {item["file"]: item for item in json.loads((reports / "files.json").read_text())}
                for name, revision in pins.items():
                    expected = f"160000 {revision} 0\t{name}\n".encode()
                    self.assertEqual((target / name).read_bytes(), expected)
                    self.assertEqual(records[name], {
                        "file": name, "state": "uninitialized-gitlink", "commit": revision,
                        "bytes": len(expected), "sha256": hashlib.sha256(expected).hexdigest(),
                    })
                for path in (ordinary, self.repository / ".gitmodules", self.script):
                    self.assertEqual((target / path.relative_to(self.repository)).read_bytes(), path.read_bytes())
            return 0, 0

        status, output, scans = self.main(scan)
        self.assertEqual(status, 0)
        self.assertEqual(json.loads(output)["gitlink_pins"], len(pins))
        self.assertEqual([call.args[1] for call in scans.call_args_list], ["dir", "git", "staged"])

    def test_mounted_source_is_exported_and_dirty_or_replaced_units_are_rejected(self):
        self.add_reviewed_gitlinks()
        path = self.repository / "eidolon"
        self.git("-C", "eidolon", "init", "--quiet", "--template=")
        (path / "version").write_text("v1-rc.1\n")
        (path / "djinn.anomalous-grimoire-eidolon.nildata").write_text(
            '  schema is "djinn.project.v1"\n  name is "anomalous-grimoire-eidolon"\n'
            '  version is "v1-rc.1"\n    driver is "project-unit"\n'
        )
        (path / "codec.py").write_text("# source\n")
        self.git("-C", "eidolon", "add", ".")
        self.git("-C", "eidolon", "commit", "--quiet", "-m", "unit")
        with self.assertRaisesRegex(ValueError, "different revision"):
            audit.snapshot(self.repository, self.exported)
        revision = self.git("-C", "eidolon", "rev-parse", "HEAD").decode().strip()
        self.git("update-index", "--cacheinfo", f"160000,{revision},eidolon")
        with patch.dict(audit.PINNED_GITLINKS, {"eidolon": revision}):
            records = {item["file"]: item for item in audit.snapshot(self.repository, self.exported)}
            self.assertEqual(records["eidolon/.gitlink"]["state"], "initialized-gitlink")
            self.assertIn("eidolon/codec.py", records)
            self.assertEqual((self.exported / "eidolon/codec.py").read_text(), "# source\n")
            (path / "codec.py").write_text("# changed\n")
            with self.assertRaisesRegex(ValueError, "save changes"):
                audit.snapshot(self.repository, self.exported)

    def test_mounted_guest_unit_is_exported_and_verified_like_its_own_project(self):
        self.add_reviewed_gitlinks()
        # The driver and the other projects can advance independently.
        from source_units import unit_version

        name = "vesper/radeon"
        release = unit_version(name)
        path = self.repository / name
        self.git("-C", name, "init", "--quiet", "--template=")
        (path / "version").write_text(release + "\n")
        # A guest unit declares its own bare project name, not this
        # repository's anomalous-grimoire identity.
        (path / "djinn.radeon.nildata").write_text(
            f'  schema is "djinn.project.v1"\n  name is "radeon"\n  version is "{release}"\n'
        )
        (path / "driver.ny").write_text("# fixture\n")
        self.git("-C", name, "add", ".")
        self.git("-C", name, "commit", "--quiet", "-m", "unit")
        with self.assertRaisesRegex(ValueError, "different revision"):
            audit.snapshot(self.repository, self.exported)
        revision = self.git("-C", name, "rev-parse", "HEAD").decode().strip()
        self.git("update-index", "--cacheinfo", f"160000,{revision},{name}")
        with patch.dict(audit.PINNED_GITLINKS, {name: revision}):
            records = {item["file"]: item for item in audit.snapshot(self.repository, self.exported)}
            self.assertEqual(records[name + "/.gitlink"]["state"], "initialized-gitlink")
            self.assertIn(name + "/driver.ny", records)
            with patch("source_units.unit_version", return_value=release + "-stale"):
                with self.assertRaisesRegex(ValueError, "unexpected package identity or version"):
                    audit.snapshot(self.repository, self.exported)
            (path / "driver.ny").write_text("# changed\n")
            with self.assertRaisesRegex(ValueError, "save changes"):
                audit.snapshot(self.repository, self.exported)

    def test_covenant_rite_and_vessel_keep_independent_package_identities(self):
        from source_units import unit_version

        self.add_reviewed_gitlinks()
        revisions = {}
        rite = "rite/covenant-plan"
        vessel = "vessels/covenant"

        def commit(name, project):
            path = self.repository / name
            release = unit_version(name)
            (path / "version").write_text(release + "\n")
            (path / f"djinn.{path.name}.nildata").write_text(
                f'  schema is "djinn.project.v1"\n  name is "{project}"\n  version is "{release}"\n'
            )
            self.git("-C", name, "add", ".")
            self.git("-C", name, "commit", "--quiet", "-m", "unit")
            revisions[name] = self.git("-C", name, "rev-parse", "HEAD").decode().strip()
            self.git("update-index", "--cacheinfo", f"160000,{revisions[name]},{name}")

        for name in (rite, vessel):
            self.git("-C", name, "init", "--quiet", "--template=")
            commit(name, Path(name).name)
        with patch.dict(audit.PINNED_GITLINKS, revisions):
            files = {item["file"] for item in audit.snapshot(self.repository, self.exported)}
            self.assertIn(f"{rite}/djinn.covenant-plan.nildata", files)
            self.assertIn(f"{vessel}/djinn.covenant.nildata", files)

        # A reviewed revision still has to identify the expected component.
        commit(rite, "covenant")
        with patch.dict(audit.PINNED_GITLINKS, revisions):
            with self.assertRaisesRegex(ValueError, "identity or version"):
                audit.snapshot(self.repository, self.exported)

    def test_untracked_name_resembling_an_index_record_is_scanned_verbatim(self):
        name = "160000 " + "a" * 40 + " 0\tfile\nname"
        (self.repository / name).write_text("ordinary source\n")
        audit.snapshot(self.repository, self.exported)
        self.assertEqual((self.exported / name).read_text(), "ordinary source\n")

    def test_gitlinks_reject_missing_replaced_and_populated_directories(self):
        self.add_reviewed_gitlinks()
        path = self.repository / "grimoire/matrix"
        path.rmdir()
        with self.assertRaises(ValueError):
            audit.snapshot(self.repository, self.exported)
        path.write_text("unexpected contents")
        with self.assertRaises(ValueError):
            audit.snapshot(self.repository, self.exported)
        path.unlink()
        path.mkdir()
        for child in ("file", ".git", ".ignored"):
            with self.subTest(child=child):
                (path / child).touch()
                with self.assertRaises(ValueError):
                    audit.snapshot(self.repository, self.exported)
                (path / child).unlink()

    def test_gitlinks_reject_symlinked_directory_and_parent(self):
        self.add_reviewed_gitlinks()
        path = self.repository / "grimoire/effigy"
        outside = self.root / "outside"
        path.rename(outside)
        path.symlink_to(outside, target_is_directory=True)
        with self.assertRaises(ValueError):
            audit.snapshot(self.repository, self.exported)
        path.unlink()
        outside.rename(path)
        path.parent.rename(outside)
        path.parent.symlink_to(outside, target_is_directory=True)
        with self.assertRaises(ValueError):
            audit.snapshot(self.repository, self.exported)

    def test_gitlinks_require_the_tracked_submodule_declaration_in_the_snapshot(self):
        self.add_reviewed_gitlinks()
        modules = self.repository / ".gitmodules"
        modules.unlink()
        with self.assertRaisesRegex(ValueError, "missing tracked"):
            audit.snapshot(self.repository, self.exported)
        self.git("restore", ".gitmodules")
        self.git("update-index", "--force-remove", ".gitmodules")
        with self.assertRaisesRegex(ValueError, "missing tracked"):
            audit.snapshot(self.repository, self.exported)

    def test_gitlinks_reject_wrong_revision_path_and_missing_pin(self):
        pins = self.add_reviewed_gitlinks()
        path = "grimoire/matrix"
        self.git("update-index", "--add", "--cacheinfo", f"160000,{pins['grimoire/effigy']},{path}")
        with self.assertRaisesRegex(ValueError, "unreviewed"):
            audit.snapshot(self.repository, self.exported)
        self.git("update-index", "--force-remove", path)
        with self.assertRaisesRegex(ValueError, "missing reviewed"):
            audit.snapshot(self.repository, self.exported)
        self.git("update-index", "--add", "--cacheinfo", f"160000,{pins[path]},grimoire/other")
        (self.repository / "grimoire/other").mkdir()
        with self.assertRaisesRegex(ValueError, "unreviewed"):
            audit.snapshot(self.repository, self.exported)

    def test_gitlinks_reject_nonzero_index_stage_even_at_reviewed_pin(self):
        pins = self.add_reviewed_gitlinks()
        name = "grimoire/effigy"
        self.git("update-index", "--force-remove", name)
        subprocess.run(
            ["git", "-C", str(self.repository), "update-index", "--index-info"],
            input=f"160000 {pins[name]} 2\t{name}\n".encode(), check=True,
        )
        with self.assertRaisesRegex(ValueError, "unreviewed"):
            audit.snapshot(self.repository, self.exported)

    def test_unexpected_missing_entry_and_unsafe_paths_fail_closed(self):
        for name in (b"missing.txt", b"../outside.txt", b"/absolute.txt"):
            with self.subTest(name=name), patch.object(audit, "git", side_effect=[name + b"\0", b""]):
                with self.assertRaises(ValueError):
                    audit.snapshot(self.repository, self.exported)

    def test_scanner_commands_cover_full_refs_index_and_disable_inline_exceptions(self):
        self.reports.mkdir()
        for mode in ("dir", "git", "staged"):
            commands = []

            def run(command, **kwargs):
                commands.append(command)
                (self.reports / f"{mode}.json").write_text("[]")
                return subprocess.CompletedProcess(command, 0)

            with patch.object(audit.subprocess, "run", side_effect=run):
                self.assertEqual(audit.run_scan("scanner", mode, self.repository, self.config, self.reports), (0, 0))
            command = commands[0]
            self.assertEqual(command[1], "git" if mode == "staged" else mode)
            for flag in ("--redact=100", "--ignore-gitleaks-allow", "--gitleaks-ignore-path=/dev/null"):
                self.assertIn(flag, command)
            self.assertEqual("--log-opts=--all --full-history" in command, mode == "git")
            self.assertEqual("--staged" in command, mode == "staged")
            self.assertEqual(command[command.index("--config") + 1], str(self.config))

    def test_failed_missing_malformed_and_inconsistent_scanner_reports_fail_closed(self):
        cases = [(2, "[]"), (0, None), (0, "bad json"), (0, "{}"), (0, '[{"RuleID":"fixture"}]')]
        for index, (status, contents) in enumerate(cases):
            reports = self.root / f"failed-{index}"
            reports.mkdir()

            def run(command, **kwargs):
                if contents is not None:
                    (reports / "dir.json").write_text(contents)
                return subprocess.CompletedProcess(command, status)

            with self.subTest(status=status, contents=contents), patch.object(audit.subprocess, "run", side_effect=run):
                with self.assertRaises((RuntimeError, ValueError)):
                    audit.run_scan("scanner", "dir", self.repository, self.config, reports)

    def test_staged_bytes_are_scanned_even_after_worktree_is_cleaned(self):
        marker = "synthetic-audit-marker"
        staged = self.repository / "staged.txt"
        staged.write_text(marker)
        self.git("add", "staged.txt")
        staged.write_text("clean working tree bytes")

        def scan(scanner, mode, target, config, reports):
            if mode == "dir":
                self.assertEqual((target / "staged.txt").read_text(), "clean working tree bytes")
            if mode == "staged":
                self.assertIn(marker.encode(), self.git("diff", "--cached"))
                return 1, 1
            return 0, 0

        status, output, scans = self.main(scan)
        self.assertEqual(status, 1)
        self.assertEqual([call.args[1] for call in scans.call_args_list], ["dir", "git", "staged"])
        summary = json.loads(output)
        self.assertEqual(summary["staged_findings"], 1)
        self.assertEqual(summary["tree_findings"], 0)
        self.assertNotIn(marker, output)
        self.assertEqual(self.reports.stat().st_mode & 0o777, 0o700)
        for path in self.reports.iterdir():
            self.assertTrue(path.is_file(), "temporary source snapshots must be removed")
            self.assertEqual(path.stat().st_mode & 0o777, 0o600)

    def test_version_and_config_are_required_before_scanning(self):
        status, _, scans = self.main(version="0.0.0\n")
        self.assertEqual(status, 2)
        scans.assert_not_called()
        self.assertFalse(self.reports.exists())
        self.config.unlink()
        status, _, scans = self.main()
        self.assertEqual(status, 2)
        scans.assert_not_called()
        self.assertFalse(self.reports.exists())

    def test_existing_or_checkout_report_directory_is_rejected(self):
        for reports in (self.root, self.repository / "reports"):
            status, _, scans = self.main(report_dir=reports)
            self.assertEqual(status, 2)
            scans.assert_not_called()
        self.assertFalse((self.repository / "reports").exists())

    def test_failure_does_not_echo_diagnostic_source_values(self):
        def fail(*args):
            raise RuntimeError("synthetic-private-diagnostic")

        status, output, _ = self.main(fail)
        self.assertEqual(status, 2)
        self.assertNotIn("synthetic-private-diagnostic", output)
        self.assertFalse((self.reports / "summary.json").exists())


if __name__ == "__main__":
    unittest.main()
