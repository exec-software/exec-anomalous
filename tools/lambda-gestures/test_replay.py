"""Checks for the comparison harness. No SDK or display required."""
import json
from pathlib import Path
import tempfile
import unittest

import compare
from experiment import adjusted


class replay_tests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.work = Path(scratch.name)
        self.saved = self.work / "saved"
        self.restored = self.work / "restored"
        self.restored.mkdir()
        for name in compare.required + ("observations.tsv",):
            (self.work / name).write_bytes(b"fixture")
        (self.work / "events.txt").write_bytes(compare.commands)
        for version in ("stock", "candidate"):
            (self.work / f"{version}.txt").write_text("0 0\n" * len(compare.events))
            (self.work / f"{version}-paint.txt").write_text(
                "".join(f"{w} {h} 0\n" for w, h in compare.sizes)
            )

    def test_snapshot_round_trip(self):
        compare.save(self.work, self.saved)
        compare.restore(self.saved, self.restored)
        self.assertEqual((self.restored / "events.txt").read_bytes(), compare.commands)
        with self.assertRaises(FileExistsError):
            compare.save(self.work, self.saved)

    def test_changed_executable(self):
        compare.save(self.work, self.saved)
        (self.saved / "exercise.native").write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "digest"):
            compare.restore(self.saved, self.restored)

    def test_missing_digest(self):
        compare.save(self.work, self.saved)
        manifest = self.saved / "digests.json"
        hashes = json.loads(manifest.read_text())
        del hashes["exercise.nil"]
        manifest.write_text(json.dumps(hashes))
        with self.assertRaisesRegex(ValueError, "digest"):
            compare.restore(self.saved, self.restored)

    def test_incomplete_input_and_changed_fill(self):
        (self.work / "stock.txt").write_text("1 1\n")
        with self.assertRaisesRegex(ValueError, "capture"):
            compare.check_capture(self.work, "stock")
        (self.work / "candidate-paint.txt").write_text(
            "1000 1000 0\n1280 800 1\n1365 769 0\n"
        )
        with self.assertRaisesRegex(ValueError, "trial fill"):
            compare.check_capture(self.work, "candidate")

    def test_unknown_provider(self):
        with self.assertRaisesRegex(ValueError, "Unsupported"):
            adjusted("void rectangle(void) {\n    return;\n}\n")


if __name__ == "__main__":
    unittest.main()
