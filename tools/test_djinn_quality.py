# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT
"""Keep the local guards and the recurring audit aligned."""

import io
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

repository = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(repository / ".execute/djinn/code/scripts"))
import anomalous_quality as quality
import anomalous


class quality_tests(unittest.TestCase):
    def test_ci_runs_the_guards_and_stops_on_first_failed_target(self):
        with (
            patch.dict(os.environ),
            patch.object(quality, "scan", return_value=0) as scan,
            patch.object(quality, "format_code", return_value=0) as formatter,
            patch.object(
                anomalous.subprocess, "run", return_value=subprocess.CompletedProcess([], 0)
            ) as jobs,
            patch.object(anomalous.system, "run", side_effect=[0, 29]) as targets,
        ):
            self.assertEqual(anomalous.dispatch(repository, "ci", []), 29)
            scan.assert_called_once_with(repository)
            formatter.assert_called_once_with(repository, ["--check"])
            jobs_run = [call.args[0] for call in jobs.call_args_list]
            self.assertEqual(
                jobs_run[0][-4:], ["tools/source_units.py", "verify", "oculus", "eidolon"]
            )
            self.assertEqual(
                [a[-1] for a in jobs_run[1:]],
                ["inspect", "tools/test_audit_secrets.py", "build", "check", "test_djinn*.py"],
            )
            self.assertEqual([call.args[1] for call in targets.call_args_list], ["test", "check"])

    def test_branches_reports_only_what_reaches_no_remote(self):
        # Nine commits of Darwin work sat on one disk while every check stayed
        # green, because nothing asked which branches were unpublished.
        def repository(path):
            run = lambda *a: subprocess.run(  # noqa: E731
                ["git", *a], cwd=path, check=True, capture_output=True
            )
            run("init", "-q", "-b", "main")
            run("config", "user.email", "test@example.com")
            run("config", "user.name", "Test")
            (path / "file").write_text("one\n")
            run("add", "-A")
            run("commit", "-qm", "first")
            return run

        with tempfile.TemporaryDirectory() as directory:
            tree = Path(directory) / "work"
            upstream = Path(directory) / "upstream.git"
            tree.mkdir()
            subprocess.run(
                ["git", "init", "-q", "--bare", str(upstream)], check=True, capture_output=True
            )
            run = repository(tree)
            run("remote", "add", "origin", str(upstream))
            run("push", "-q", "origin", "main")
            run("fetch", "-q", "origin")
            with patch("sys.stdout", io.StringIO()) as out:
                self.assertEqual(quality.branches(tree, []), 0)
            self.assertIn("Every local branch is published", out.getvalue())

            run("checkout", "-q", "-b", "local-only")
            (tree / "file").write_text("two\n")
            run("commit", "-qam", "unpublished")
            with patch("sys.stdout", io.StringIO()) as out:
                self.assertEqual(quality.branches(tree, []), 0)
            report = out.getvalue()
            self.assertIn("local-only", report)
            self.assertIn("1 commit(s)", report)
            self.assertNotIn("main ", report)

            # Advisory, and an argument is a usage error rather than a filter.
            self.assertEqual(quality.branches(tree, ["extra"]), 2)

    def test_scheduled_sweeps_match_the_project(self):
        canon = (repository / "djinn.anomalous.nildata").read_text()
        minutes = int(re.search(r"^    sweepMinutes is (\d+)$", canon, re.M)[1])
        workflow = (repository / ".github/workflows/source-audit.yml").read_text()
        trigger = workflow.split("\non:\n", 1)[1].split("\npermissions:", 1)[0]
        offsets = re.findall(r"^    - cron: '([0-9,]+) \* \* \* \*'$", trigger, re.M)
        self.assertEqual(len(offsets), 1)
        slots = sorted(map(int, offsets[0].split(",")))
        self.assertTrue(0 <= slots[0] <= slots[-1] < 60)
        self.assertEqual(minutes, 30)
        for start, end in zip(slots, slots[1:] + [slots[0] + 60]):
            self.assertEqual(end - start, minutes)
        for event in ("push", "pull_request", "schedule", "workflow_dispatch"):
            self.assertIn(f"  {event}:\n", trigger)
        for required in (
            "contents: read",
            "persist-credentials: false",
            "fetch-depth: 0",
            "git fsck --full",
            "sha256sum --check .execute/djinn.sha256",
            "python3 tools/audit_secrets.py",
        ):
            self.assertIn(required, workflow)
        self.assertNotIn("continue-on-error", workflow)
        self.assertNotIn("upload-artifact", workflow)

    def test_scan_stops_on_any_failure_and_removes_private_output(self):
        for step in range(3):
            with self.subTest(step=step), patch.object(quality.subprocess, "run") as call:
                call.side_effect = [
                    subprocess.CompletedProcess([], status) for status in [0] * step + [9]
                ]
                self.assertEqual(quality.scan(repository), 9)
                self.assertEqual(call.call_count, step + 1)
                if step == 2:
                    args = call.call_args.args[0]
                    self.assertIn("tools/audit_secrets.py", args)
                    self.assertFalse(Path(args[-1]).parent.exists())

    def test_format_check_is_non_writing_and_covers_both_tools(self):
        with (
            patch.object(quality.subprocess, "check_output", return_value="ruff 0.14.10"),
            patch.object(
                quality.subprocess, "run", return_value=subprocess.CompletedProcess([], 0)
            ) as run,
        ):
            self.assertEqual(quality.format_code(repository, ["--check"]), 0)
            cargo, ruff = (call.args[0] for call in run.call_args_list)
            self.assertEqual(cargo, ["cargo", "fmt", "--all", "--", "--check"])
            self.assertIn("--check", ruff)
            self.assertIn(Path(__file__).resolve(), ruff)
            self.assertIn(repository / ".execute/djinn/code/scripts/anomalous.py", ruff)

    def test_formatter_refuses_linked_files_before_writing(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            (root / "tools").mkdir()
            (root / "tools/test_djinn_sample.py").symlink_to(__file__)
            with self.assertRaises(ValueError):
                quality.format_code(root, [])

    def test_invalid_options_never_start_a_formatter(self):
        with patch.object(quality.subprocess, "run") as call:
            self.assertEqual(quality.format_code(repository, ["--write"]), 2)
            self.assertEqual(quality.format_code(repository, ["--check", "--check"]), 2)
            call.assert_not_called()


if __name__ == "__main__":
    unittest.main()
