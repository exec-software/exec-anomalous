"""Encrypted preview guard checks without QEMU or a desktop keyring."""

from contextlib import ExitStack
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import antimatter_baseline_volume as volume


class volume_test(unittest.TestCase):
    def setUp(self):
        stack = ExitStack()
        self.addCleanup(stack.close)
        directory = stack.enter_context(tempfile.TemporaryDirectory())
        self.path = Path(directory) / "conversations.luks"
        self.path.touch(mode=0o600)
        self.raw = bytearray(self.open().seed)
        stack.enter_context(patch.object(volume, "_identify", return_value="test"))
        stack.enter_context(patch.object(volume, "_keyring", return_value=b"0" * 64))
        stack.enter_context(patch.object(volume, "_run", side_effect=self.convert))

    def open(self, **options):
        return volume.encrypted_volume(self.path, persistent=True, **options)

    def convert(self, command, *, fds):
        self.assertEqual(command[1], "convert")
        self.assertEqual(os.write(fds[-1], self.raw), len(self.raw))

    def test_same_seed_and_original_slots_in_either_mode(self):
        self.assertEqual(len(self.raw), 2048 * 512)
        self.assertEqual(self.raw, self.open(history=True).seed)
        self.assertEqual(self.raw[320 * 512:], b"\xa5" * (1728 * 512))
        self.raw[33 * 512:291 * 512] = b"x" * (258 * 512)
        for history in (False, True):
            with self.open(history=history) as disk:
                self.assertEqual(disk.initial, self.raw)
                self.assertEqual(disk.read(), self.raw)

    def test_only_history_mode_allows_the_additional_slot_pairs(self):
        with self.open() as legacy:
            for page in range(24):
                start = (320 + page * 72) * 512
                self.raw[start:start + 66 * 512] = b"x" * (66 * 512)
            with self.assertRaisesRegex(RuntimeError, "--history"):
                legacy.read()
        with self.assertRaisesRegex(RuntimeError, "--history"), self.open():
            self.fail("The legacy launcher opened a paged profile.")
        with self.open(history=True) as disk:
            self.assertEqual(disk.initial, self.raw)
            self.assertEqual(disk.read(), self.raw)

    def test_protected_bytes_checked_at_open_and_after_guest_exit(self):
        guards = [0, 32 * 512, 33 * 512 - 1, 291 * 512, 320 * 512 - 1]
        for page in range(24):
            end = (320 + (page + 1) * 72) * 512
            guards.extend([end - 6 * 512, end - 1])
        with self.open(history=True) as disk:
            for offset in guards:
                with self.subTest(offset=offset):
                    self.raw[offset] ^= 1
                    with self.assertRaisesRegex(RuntimeError, "guard checks"):
                        disk.read()
                    self.raw[offset] ^= 1
        self.raw[-1] ^= 1
        for history in (False, True):
            with self.assertRaisesRegex(RuntimeError, "guard checks"), self.open(history=history):
                self.fail("A damaged profile opened.")

    def test_rejects_truncated_and_oversized_readbacks(self):
        with self.open(history=True) as disk:
            for size in (2048 * 512 - 1, 2048 * 512 + 1):
                self.raw = disk.seed[:size].ljust(size, b"\xa5")
                with self.assertRaisesRegex(RuntimeError, "guard checks"):
                    disk.read()


if __name__ == "__main__":
    unittest.main()
