# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT
"""Offline integration checks for the component checkout and pin inventory."""

from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import source_units as units


root = Path(__file__).resolve().parents[1]


class SourceUnitTests(unittest.TestCase):
    def test_reviewed_source_revisions_are_mounted(self):
        units.prepare(root, list(units.VERSIONS), False)

    def test_new_pin_requires_review(self):
        with patch.dict(units.PINNED_GITLINKS, {"eidolon": "0" * 40}):
            with self.assertRaisesRegex(ValueError, "pins differ"):
                units.inventory(root)

    def test_version_mismatch_requires_review(self):
        with patch.dict(units.VERSIONS, {"oculus": "v99"}):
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
            for name in units.VERSIONS:
                with self.assertRaises(ValueError):
                    units.prepare(path, [name], True)
            run.assert_not_called()
