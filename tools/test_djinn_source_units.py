# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT
"""Offline integration checks for the component checkout and pin inventory."""

import io
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import source_units as units


root = Path(__file__).resolve().parents[1]


class SourceUnitTests(unittest.TestCase):
    def test_reviewed_source_revisions_are_mounted(self):
        units.prepare(root, list(units.VERSIONS), False)

    def test_setup_selection_excludes_private_units(self):
        private = {"grimoire/effigy", "grimoire/matrix"}
        # Guest units, which --components adds and plain setup leaves out.
        # Listed rather than derived from `own` on purpose: a new unit should
        # not become part of the default checkout without someone saying so
        # here, which is the check vessels/cleanup went missing from.
        optional = {
            "vessels/cleanup",
            "vessels/atoma",
            "vesper/radeon",
            "vesper/edid",
            "rite/covenant-plan",
            "vessels/covenant",
            "grimoire/hag",
            "vessels/beholdd",
        }
        public = set(units.UNITS) - private
        for action in ("init", "verify"):
            for flags, expected in (([], public - optional), (["--components"], public)):
                with (
                    self.subTest(action=action, flags=flags),
                    patch("sys.argv", ["source_units.py", action, *flags]),
                    patch("sys.stdout", io.StringIO()),
                    patch.object(units, "prepare") as prepare,
                ):
                    self.assertEqual(units.main(), 0)
                    prepare.assert_called_once()
                    self.assertCountEqual(prepare.call_args.args[1], expected)
                    self.assertEqual(prepare.call_args.args[2], action == "init")
        for name in private:
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, "released"):
                units.prepare(root, [name], True)

    def test_bootstrap_checks_existing_work_before_initializing_missing_units(self):
        # Use two real local repositories as offline remotes. No user checkout
        # or branch is changed, even when the fixture simulates a new parent pin.
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.dict(os.environ, GIT_ALLOW_PROTOCOL="file"),
        ):
            tree = Path(tmp).resolve()
            units.git(tree, "init", "--quiet", "--template=")
            (tree / ".gitmodules").write_bytes((root / ".gitmodules").read_bytes())
            records = "".join(
                f"160000 {sha}\t{name}\n" for name, sha in units.PINNED_GITLINKS.items()
            )
            subprocess.run(
                ["git", "-C", tree, "update-index", "--index-info"],
                input=records.encode(),
                check=True,
            )
            for name in ("eidolon", "oculus"):
                units.git(tree, "config", f"submodule.{name}.url", str(root / name))

            units.prepare(tree, ["oculus"], True)
            version = tree / "oculus/VERSION"
            saved = version.read_bytes()
            version.write_text("local edit")
            with self.assertRaisesRegex(ValueError, "save changes"):
                units.prepare(tree, ["eidolon", "oculus"], True)
            self.assertEqual(version.read_text(), "local edit")
            self.assertFalse((tree / "eidolon").exists())

            version.write_bytes(saved)
            units.prepare(tree, ["eidolon", "oculus"], True)
            previous = units.git(tree / "oculus", "rev-parse", "HEAD")
            changed = "1" * 40
            units.git(tree, "update-index", "--cacheinfo", f"160000,{changed},oculus")
            with patch.dict(units.PINNED_GITLINKS, oculus=changed):
                with self.assertRaisesRegex(ValueError, "different revision.*fresh clone"):
                    units.prepare(tree, ["oculus"], True)
            self.assertEqual(units.git(tree / "oculus", "rev-parse", "HEAD"), previous)

    def test_every_pinned_unit_declares_how_it_is_released(self):
        # vessels/cleanup was pinned and documented as initialized while being
        # absent from the release tables, so mounting it failed the audit. One
        # record per unit is what makes that omission unrepresentable, so the
        # derived tables must agree with it rather than be maintained beside it.
        self.assertEqual(set(units.PINNED_GITLINKS), set(units.UNITS))
        self.assertEqual(units.UNITS["vessels/cleanup"].release, "v1-rc.1")
        for name, entry in units.UNITS.items():
            with self.subTest(unit=name):
                self.assertEqual(units.PINNED_GITLINKS[name], entry.pin)
                self.assertEqual(units.mountable(name), entry.release is not None)
                self.assertEqual(name in units.UNMOUNTED_UNITS, entry.release is None)
                self.assertEqual(name in units.VERSIONS, entry.own)

    def test_project_releases_follow_the_rolling_scheme(self):
        # ADR 0174. Cargo package versions are independent of Djinn releases.
        for name, release in units.VERSIONS.items():
            with self.subTest(unit=name):
                self.assertRegex(release, r"^v[1-9][0-9]*(?:-rc\.[1-9][0-9]*)?$")

    def test_a_candidate_label_rolls_to_the_first_version_plus_its_revisions(self):
        # ADR 0387 examples must remain true as real pins continue to roll.
        for label, expected in (
            ("v1-rc.13", "v14"),
            ("v1-rc.14", "v15"),
            ("v1-rc.2", "v3"),
            ("v1-rc.1", "v2"),
            ("v3-rc.4", "v7"),
        ):
            with self.subTest(label=label), patch.object(units, "unit_version", return_value=label):
                self.assertEqual(units.rolls_to("fixture"), expected)

    def test_a_whole_number_rolls_to_itself(self):
        # What makes this safe to ask of every unit rather than a subset, and
        # what stops a second pass renumbering a unit that already moved.
        for name in (
            "grimoire/darwin",
            "grimoire/hag",
            "vessels/beholdd",
            "oculus",
            "vessels/workspace-service",
            "vesper/radeon",
        ):
            with self.subTest(unit=name):
                self.assertEqual(units.rolls_to(name), units.unit_version(name))

    def test_every_mountable_unit_is_tracked_as_becoming_something(self):
        # Djinn reports against this, so a unit missing from it is a unit the
        # dashboard cannot account for.
        self.assertEqual(set(units.RENUMBERING), {n for n in units.UNITS if units.mountable(n)})
        for name, becomes in units.RENUMBERING.items():
            with self.subTest(unit=name):
                self.assertRegex(becomes, r"^v[1-9][0-9]*$")

    def test_rolling_never_lowers_a_unit_and_never_leaves_it_where_it_was(self):
        # The two ways a mapping of this shape goes wrong: counting the
        # revisions instead of adding them, or forgetting the first version.
        for name, becomes in units.RENUMBERING.items():
            release = units.unit_version(name)
            if "-rc." not in release:
                continue
            first, _, revisions = release.partition("-rc.")
            with self.subTest(unit=name):
                self.assertGreater(int(becomes[1:]), int(first[1:]))
                self.assertGreater(int(becomes[1:]), int(revisions))

    def test_a_tip_difference_is_reported_without_assuming_ancestry(self):
        # A pending child review can put the parent pin ahead of main.
        tips = dict.fromkeys(units.UNITS, None)
        for name, entry in units.UNITS.items():
            tips[name] = entry.pin
        tips["oculus"] = "f" * 40
        with patch.object(units, "inventory", lambda _root: None):
            with patch.object(units, "remote_tip", lambda url: tips[self.unit_of(url)]):
                with patch("sys.stdout", io.StringIO()) as out:
                    self.assertEqual(units.tips(root), 0)
        report = out.getvalue()
        self.assertIn("oculus pin differs from its default branch", report)
        self.assertIn(units.UNITS["oculus"].pin, report)
        self.assertIn("f" * 40, report)
        self.assertIn(f"1 of {len(units.UNITS)} pins differ", report)
        self.assertNotIn("eidolon pin differs", report)
        self.assertNotIn("behind", report)

    def test_current_pins_report_nothing_and_an_unreachable_remote_fails(self):
        current = {name: entry.pin for name, entry in units.UNITS.items()}
        with patch.object(units, "inventory", lambda _root: None):
            with patch.object(units, "remote_tip", lambda url: current[self.unit_of(url)]):
                with patch("sys.stdout", io.StringIO()) as out:
                    self.assertEqual(units.tips(root), 0)
            self.assertIn(f"Every pin is current: {len(units.UNITS)} checked.", out.getvalue())

            def refuse(url):
                raise ConnectionError("repository not found")

            with patch.object(units, "remote_tip", refuse):
                with patch("sys.stdout", io.StringIO()), patch("sys.stderr", io.StringIO()) as err:
                    # Incomplete is a failure: silence would read as agreement.
                    self.assertEqual(units.tips(root), 1)
            self.assertIn("could not reach", err.getvalue())

            def expire(url):
                raise subprocess.TimeoutExpired(["git", "ls-remote"], 120)

            with patch.object(units, "remote_tip", expire):
                with patch("sys.stdout", io.StringIO()), patch("sys.stderr", io.StringIO()):
                    self.assertEqual(units.tips(root), 1)

    @staticmethod
    def unit_of(url: str) -> str:
        for name in units.UNITS:
            if units.unit_url(name) == url:
                return name
        raise AssertionError(f"no unit owns {url}")

    def test_unit_url_is_the_one_gitmodules_records(self):
        # inventory() builds .gitmodules from the same helper, so a rename here
        # cannot silently point the staleness report at a different repository.
        self.assertEqual(
            units.unit_url("oculus"),
            "https://github.com/exec-software/exec-anomalous-grimoire-oculus.git",
        )
        self.assertEqual(
            units.unit_url("vesper/radeon"),
            "https://github.com/exec-software/exec-anomalous-vesper-radeon.git",
        )
        recorded = (root / ".gitmodules").read_text()
        for name in units.UNITS:
            with self.subTest(unit=name):
                self.assertIn(f"\turl = {units.unit_url(name)}\n", recorded)

    def test_unusable_checkout_is_reported_not_raised_as_a_subprocess_error(self):
        with tempfile.TemporaryDirectory() as directory:
            tree = Path(directory)
            (tree / "oculus").mkdir(parents=True)
            (tree / "oculus/.git").write_text("not a gitdir\n")
            with self.assertRaisesRegex(ValueError, "missing oculus checkout"):
                units.verify_checkout(tree, "oculus")

    def test_missing_guest_unit_reports_its_own_setup_command(self):
        with tempfile.TemporaryDirectory() as directory:
            for unit in ("vesper/radeon", "vesper/edid", "vessels/atoma"):
                with (
                    self.subTest(unit=unit),
                    self.assertRaisesRegex(ValueError, f"tools/source_units.py init {unit}$"),
                ):
                    units.verify_checkout(Path(directory), unit)

    def test_new_pin_requires_review(self):
        with patch.dict(units.PINNED_GITLINKS, {"eidolon": "0" * 40}):
            with self.assertRaisesRegex(ValueError, "pins differ"):
                units.inventory(root)

    def test_version_mismatch_requires_review(self):
        expected = units.UNITS["oculus"]._replace(release="v99")
        with patch.dict(units.UNITS, {"oculus": expected}):
            with self.assertRaisesRegex(ValueError, "identity or version"):
                units.verify_checkout(root, "oculus")

    def test_wrong_repository_is_rejected_before_init(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(units.subprocess, "run") as run:
            path = Path(tmp)
            (path / ".gitmodules").write_text(
                (root / ".gitmodules").read_text().replace("grimoire-eidolon", "another-project")
            )
            with self.assertRaisesRegex(ValueError, "repositories"):
                units.prepare(path, ["eidolon"], True)
            run.assert_not_called()

    def test_never_move_a_populated_directory_or_follow_a_link(self):
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(units, "inventory"),
            patch.object(units.subprocess, "run") as run,
        ):
            path = Path(tmp).resolve()
            (path / "oculus").symlink_to(root / "oculus", target_is_directory=True)
            (path / "eidolon").mkdir()
            (path / "eidolon/notes.txt").write_text("local work")
            (path / "vesper").symlink_to(path / "eidolon", target_is_directory=True)
            for name in ("eidolon", "oculus", "vesper/edid"):
                with self.assertRaises(ValueError):
                    units.prepare(path, [name], True)
            run.assert_not_called()
