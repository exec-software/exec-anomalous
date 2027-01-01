# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT
"""Exercise the Uniscreen launcher boundary without QEMU or a renderer."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import nullcontext, redirect_stderr, redirect_stdout
import importlib.util
import io
import os
from pathlib import Path
import stat
import sys
import tempfile
import unittest
from unittest.mock import Mock, patch


spec = importlib.util.spec_from_file_location("bridge", Path(__file__).with_name("uniscreen-queue.py"))
bridge = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bridge)
plain = 0x43410000
field = 0x43411000
tide = 0x4341ebfe


def frame(sequence):
    return (b'{"schema":1,"event":"workspace_service.frame_presented","level":"info",'
            b'"sequence":%d,"rows":768,"width":1024,"height":768}\r\n' % sequence)


def applied(sequence, word):
    return (b'{"schema":1,"event":"workspace.canvas_applied","level":"info",'
            b'"sequence":%d,"profile":%d}\r\n' % (sequence, word))


class uniscreen_canvas_test(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.profile = Path(directory.name) / "desk"
        self.log = self.profile.with_name("serial.log")

    def test_only_exact_supported_words_seed_a_launch(self):
        load = bridge.exec_anomalous_uniscreen_canvas_load
        self.assertEqual(load(self.profile), 0)
        for valid in (plain, field, tide):
            self.profile.write_bytes(valid.to_bytes(4, "little"))
            self.assertEqual(load(self.profile), valid)
        for invalid in (b"", b"CA", tide.to_bytes(4, "little") + b"x",
                        *(word.to_bytes(4, "little") for word in (
                            0, 0x42410000, plain | 1, plain | 0x3000, field | 0xc00))):
            self.profile.write_bytes(invalid)
            self.assertEqual(load(self.profile), 0)
            self.log.write_bytes(frame(1))
            bridge.exec_anomalous_uniscreen_profiles_save(self.profile, 0, self.log)
            self.assertEqual(self.profile.read_bytes(), invalid)
            self.log.write_bytes(frame(1) + applied(1, plain))
            with self.assertRaisesRegex(RuntimeError, "unrecognized"):
                bridge.exec_anomalous_uniscreen_profiles_save(self.profile, 0, self.log)
            self.assertEqual(self.profile.read_bytes(), invalid)

    def test_only_the_matching_complete_frame_can_apply(self):
        event = applied(2, tide)
        for invalid in (event, frame(1) + event, frame(2) + event[:-1], frame(2) + b">" + event,
                        frame(2) + b"x" * 256 + event, frame(2) + b"unrelated\n" + event,
                        frame(2) + event.replace(b'"schema":1', b'"schema":true'),
                        frame(2) + event.replace(b'"profile"', b'"profile":0,"profile"'),
                        frame(2) + event.replace(b'workspace.', b'workspace/'),
                        frame(2) + applied(2, tide | 1), frame(2) + applied(2, 0),
                        frame(0) + applied(0, tide), frame(2**64) + applied(2**64, tide),
                        frame(2) + event + b'{"reason":"watchdog"}\r\n',
                        frame(2) + event + b'{"reason":"controlled_fault"}\r\n',
                        frame(2) + event + b'{"reason":"frame_readback"}\r\n'):
            with self.subTest(invalid=invalid):
                self.log.write_bytes(invalid)
                bridge.exec_anomalous_uniscreen_profiles_save(self.profile, 0, self.log)
                self.assertFalse(self.profile.exists())

    def test_last_verified_edit_wins_and_unchanged_does_not_replace(self):
        self.log.write_bytes(frame(1) + applied(1, plain) + frame(2) + applied(2, tide)
                             + applied(2, field) + frame(3) + applied(3, field)[:-2])
        save = bridge.exec_anomalous_uniscreen_profiles_save
        save(self.profile, 0, self.log)
        self.assertEqual(self.profile.read_bytes(), tide.to_bytes(4, "little"))
        self.assertEqual(stat.S_IMODE(self.profile.stat().st_mode), 0o600)
        with patch.object(os, "replace") as replace:
            save(self.profile, tide, self.log)
            replace.assert_not_called()

    def test_failed_write_or_external_change_preserves_the_original(self):
        self.log.write_bytes(frame(1) + applied(1, tide))
        self.profile.write_bytes(field.to_bytes(4, "little"))
        save = bridge.exec_anomalous_uniscreen_profiles_save
        with self.assertRaisesRegex(RuntimeError, "changed"):
            save(self.profile, plain, self.log)
        with patch.object(os, "replace", side_effect=OSError), self.assertRaises(OSError):
            save(self.profile, field, self.log)
        self.assertEqual(self.profile.read_bytes(), field.to_bytes(4, "little"))
        self.assertEqual(set(self.profile.parent.iterdir()), {self.log, self.profile})
        linked = self.profile.with_name("other")
        linked.symlink_to(self.profile)
        with self.assertRaises(OSError):
            bridge.exec_anomalous_uniscreen_canvas_load(linked)

    def test_two_first_saves_cannot_overwrite_each_other(self):
        profile = self.profile / "new"
        other = self.log.with_name("other.log")
        self.log.write_bytes(frame(1) + applied(1, plain))
        other.write_bytes(frame(1) + applied(1, tide))
        with ThreadPoolExecutor(max_workers=2) as executor:
            attempts = [executor.submit(bridge.exec_anomalous_uniscreen_profiles_save, profile, 0, log)
                        for log in (self.log, other)]
            errors = [job.exception() for job in attempts if job.exception()]
        self.assertEqual(len(errors), 1)
        self.assertIsInstance(errors[0], RuntimeError)
        self.assertIn(bridge.exec_anomalous_uniscreen_canvas_load(profile), (plain, tide))

    def test_private_seed_and_clean_window_close_on_cpu_and_queue(self):
        vm = Mock(log=self.log)
        self.log.write_bytes(frame(1) + applied(1, tide))
        for fd, wake, code in ((None, None, 1), (42, Mock(), 0), (None, None, 0)):
            vm.process.poll.return_value = code
            if wake:
                wake.fileno.return_value = 43
            expected = tide if self.profile.exists() else 0
            with patch.object(bridge.uniscreen, "boot", return_value=nullcontext(vm)) as boot:
                with bridge.exec_anomalous_uniscreen_queue_boot(
                        fd, interactive=True, wake=wake, canvas_profile=self.profile):
                    args, options = boot.call_args
                    source = options["pass_fds"][-1]
                    self.assertIn(f"name=opt/anomalous/uniscreen-canvas,file=/proc/self/fd/{source}", args)
                    self.assertNotIn(str(self.profile), str(args))
                    self.assertEqual(os.pread(source, 5, 0), expected.to_bytes(4, "little"))
                    with self.assertRaises(OSError):
                        os.pwrite(source, b"x", 0)
                    self.assertEqual(options["pass_fds"][:-1], () if fd is None else (42, 43))
            self.assertEqual(self.profile.exists(), code == 0)
            if not code:
                self.assertEqual(bridge.exec_anomalous_uniscreen_canvas_load(self.profile), tide)

    def test_no_opt_in_no_host_profile(self):
        vm = Mock(log=self.log)
        vm.process.poll.return_value = 0
        with patch.object(bridge.uniscreen, "boot", return_value=nullcontext(vm)) as boot:
            with bridge.exec_anomalous_uniscreen_queue_boot(42):
                args, options = boot.call_args
                self.assertNotIn("-fw_cfg", args)
                self.assertEqual(options["pass_fds"], (42,))
        self.assertFalse(self.profile.exists())

    def test_profile_cli_is_interactive_only_and_accepts_cpu(self):
        vm = Mock()
        vm.process.wait.return_value = 0
        command = ["queue", "run", "--canvas-profile", str(self.profile)]
        with patch.object(sys, "argv", command), patch.object(bridge, "image", Path(__file__)), \
                patch.object(bridge, "exec_anomalous_uniscreen_queue_boot",
                             return_value=nullcontext(vm)) as boot, redirect_stdout(io.StringIO()):
            self.assertEqual(bridge.main(), 0)
            boot.assert_called_once_with(None, interactive=True, canvas_profile=self.profile, desks_profile=None)
            boot.reset_mock()
            command[2:] = ["--desks-profile", str(self.profile)]
            self.assertEqual(bridge.main(), 0)
            boot.assert_called_once_with(None, interactive=True, canvas_profile=None, desks_profile=self.profile)
            boot.reset_mock()
            command[2:] = []
            self.assertEqual(bridge.main(), 0)
            boot.assert_called_once_with(None, interactive=True, canvas_profile=None, desks_profile=None)
            command[1:] = ["smoke", "--canvas-profile", str(self.profile)]
            with redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as error:
                bridge.main()
            self.assertEqual(error.exception.code, 2)



def card(x, y, width, height):
    return x | y << 10 | width << 20 | height << 30


left = card(8, 56, 235, 230)
right = card(781, 482, 235, 230)
desks = (left | 1 << 42, right, right | 2 << 40 | 3 << 42 | 1 << 47, left)
held = (desks[0] | 1 << 44 | 1 << 46 | 757 << 48, *desks[1:])


def desk_event(sequence, words):
    return (b'{"schema":1,"event":"workspace.desks_applied","level":"info",'
            b'"sequence":%d,"desks":[%d,%d,%d,%d]}\r\n' % (sequence, *words))


class uniscreen_desks_test(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.profile = Path(directory.name) / "Desks"
        self.canvas = self.profile.with_name("Canvas")
        self.log = self.profile.with_name("serial.log")

    def test_desks_bound_both_rectangles_and_every_split_coordinate(self):
        valid = bridge.exec_anomalous_uniscreen_desks_valid
        for layout in range(4):
            for home in (0, 1):
                for edge in range(1024):
                    pair = (desks[0] | layout << 44 | home << 46 | edge << 48, *desks[1:])
                    expected = (edge == 0 and home == 0, 267 <= edge <= 757,
                                314 <= edge <= 462, edge == 0)[layout]
                    self.assertEqual(valid(pair), expected)
        for index in range(4):
            for box in (card(7, 56, 235, 230), card(8, 55, 235, 230),
                        card(8, 56, 234, 230), card(8, 56, 235, 229),
                        card(8, 56, 1009, 230), card(8, 56, 235, 657)):
                words = list(desks)
                words[index] = (words[index] & ~((1 << 40) - 1)) | box
                self.assertFalse(valid(words))
            words = list(desks)
            words[index] |= 1 << (40 if index % 2 else 58)
            self.assertFalse(valid(words))
        self.assertFalse(valid((desks[0] | 1 << 40, *desks[1:])))

    def test_two_edits_on_one_frame_keep_the_supervisor_order(self):
        latest = bridge.exec_anomalous_uniscreen_profiles_latest
        event = desk_event(2, held)
        self.log.write_bytes(frame(1) + desk_event(1, desks) + frame(2) + applied(2, tide) + event)
        self.assertEqual(latest(self.log), (tide, held))
        for invalid in (event, frame(1) + event, frame(2) + event[:-1],
                        frame(2) + b"x" * 256 + event, frame(2) + b"unrelated\n" + event,
                        frame(2) + applied(1, tide) + event,
                        frame(2) + applied(2, tide) * 2 + event,
                        frame(2) + event.replace(b'"desks"', b'"desks":[],"desks"'),
                        frame(2) + desk_event(2, (*held[:3], 0)),
                        frame(2**64) + desk_event(2**64, held),
                        frame(2) + event + b'{"reason":"watchdog"}\n'):
            self.log.write_bytes(invalid)
            self.assertIsNone(latest(self.log)[1])
        self.log.write_bytes(frame(1) + desk_event(1, desks) + desk_event(1, held))
        self.assertEqual(latest(self.log), (None, desks))

    def test_desks_refuse_stale_and_unrecognized_destinations(self):
        load = bridge.exec_anomalous_uniscreen_desks_load
        record = bridge.desks_struct.pack(b"UDK1", *desks)
        self.log.write_bytes(frame(2) + desk_event(2, held))
        for invalid in (b"", record[:35], record + b"x", b"UDK2" + record[4:],
                        record[:28] + bytes(8)):
            self.profile.write_bytes(invalid)
            self.assertIsNone(load(self.profile))
            with self.assertRaisesRegex(RuntimeError, "unrecognized"):
                bridge.exec_anomalous_uniscreen_profiles_save(None, None, self.log, self.profile, None)
            self.assertEqual(self.profile.read_bytes(), invalid)
        self.profile.write_bytes(record)
        with self.assertRaisesRegex(RuntimeError, "changed"):
            bridge.exec_anomalous_uniscreen_profiles_save(None, None, self.log, self.profile, None)
        self.assertEqual(load(self.profile), desks)
        self.assertFalse(list(self.profile.parent.glob(".desks-*")))

    def test_separate_sealed_seeds_and_clean_exit(self):
        vm = Mock(log=self.log)
        self.log.write_bytes(frame(1) + applied(1, tide) + desk_event(1, held))
        with patch.object(bridge.uniscreen, "boot", return_value=nullcontext(vm)) as boot:
            for status in (1, 0):
                vm.process.poll.return_value = status
                with bridge.exec_anomalous_uniscreen_queue_boot(
                        None, canvas_profile=self.canvas, desks_profile=self.profile):
                    pass
                self.assertEqual(self.profile.exists(), status == 0)
            self.assertEqual(stat.S_IMODE(self.profile.stat().st_mode), 0o600)
            before = self.profile.stat()
            with bridge.exec_anomalous_uniscreen_queue_boot(
                    42, canvas_profile=self.canvas, desks_profile=self.profile):
                args, options = boot.call_args
                scene, canvas, pair = options["pass_fds"]
                self.assertEqual(scene, 42)
                self.assertNotIn(str(self.profile), str(args))
                self.assertIn(f"name=opt/anomalous/uniscreen-desks,file=/proc/self/fd/{pair}", args)
                self.assertEqual(os.pread(canvas, 5, 0), tide.to_bytes(4, "little"))
                self.assertEqual(os.pread(pair, 37, 0), bridge.desks_struct.pack(b"UDK1", *held))
                with self.assertRaises(OSError):
                    os.pwrite(pair, b"x", 0)
            self.assertTrue(os.path.samestat(before, self.profile.stat()))
            with self.assertRaisesRegex(ValueError, "distinct"):
                with bridge.exec_anomalous_uniscreen_queue_boot(
                        None, canvas_profile=self.canvas, desks_profile=self.canvas):
                    self.fail("one destination was accepted for different formats")


if __name__ == "__main__":
    unittest.main()
