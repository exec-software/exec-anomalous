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
from unittest.mock import Mock, call, patch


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


class uniscreen_tutor_test(unittest.TestCase):
    def run_guest(self, vm, renderer, *options):
        command = ["queue", "run", *renderer, *options]
        session = ((None, 42, 3), None)
        with patch.object(sys, "argv", command), patch.object(bridge, "image", Path(__file__)), \
                patch.object(bridge, "exec_anomalous_uniscreen_queue_session",
                             return_value=nullcontext(session)), \
                patch.object(bridge, "exec_anomalous_uniscreen_queue_boot",
                             return_value=nullcontext(vm)) as boot, redirect_stdout(io.StringIO()):
            result = bridge.main()
            self.assertEqual(boot.call_args.args, (42 if renderer else None,))
            self.assertTrue(boot.call_args.kwargs["interactive"])
            return result

    def test_optional_tutor_opens_only_one_guide_after_presentation(self):
        for renderer in ([], ["queue-host"]):
            vm = Mock()
            vm.process.wait.return_value = 17
            self.assertEqual(self.run_guest(vm, renderer), 17)
            self.assertEqual(vm.mock_calls, [call.process.wait()])
            for number, guide in enumerate(("library", "card-settings", "display",
                                            "shortcuts", "workbench"), start=1):
                with self.subTest(renderer=renderer, guide=guide):
                    vm.reset_mock()
                    self.assertEqual(self.run_guest(vm, renderer, "--tutor", guide), 17)
                    self.assertEqual(vm.mock_calls, [call.frame(), call.key(f"f{number}"), call.process.wait()])

    def test_tutor_never_sends_input_before_a_successful_frame(self):
        vm = Mock()
        vm.frame.side_effect = RuntimeError("no frame")
        with self.assertRaisesRegex(RuntimeError, "no frame"):
            self.run_guest(vm, [], "--tutor", "library")
        self.assertEqual(vm.mock_calls, [call.frame()])

    def test_tutor_rejects_unknown_guides_and_noninteractive_modes_before_boot(self):
        invalid = [[mode, "--tutor", "display"] for mode in (
            "smoke", "reference", "guest-check", "views-check", "desks-check", "canvas-check")]
        invalid += [["run", "--tutor", value] for value in ("", "f1", "display q", "../library")]
        invalid.append(["run", "--tutor"])
        for args in invalid:
            with self.subTest(args=args), patch.object(sys, "argv", ["queue", *args]), \
                    patch.object(bridge, "image", Path(__file__)), \
                    patch.object(bridge, "exec_anomalous_uniscreen_queue_boot") as boot, \
                    patch.object(bridge, "exec_anomalous_uniscreen_queue_session") as session, \
                    redirect_stderr(io.StringIO()), self.assertRaises(SystemExit) as error:
                bridge.main()
            self.assertEqual(error.exception.code, 2)
            session.assert_not_called()
            boot.assert_not_called()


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
            boot.assert_called_once_with(None, interactive=True, canvas_profile=self.profile,
                                         desks_profile=None, views_profile=None)
            boot.reset_mock()
            command[2:] = ["--desks-profile", str(self.profile)]
            self.assertEqual(bridge.main(), 0)
            boot.assert_called_once_with(None, interactive=True, canvas_profile=None,
                                         desks_profile=self.profile, views_profile=None)
            boot.reset_mock()
            command[2:] = ["--views-profile", str(self.profile)]
            self.assertEqual(bridge.main(), 0)
            boot.assert_called_once_with(None, interactive=True, canvas_profile=None,
                                         desks_profile=None, views_profile=self.profile)
            boot.reset_mock()
            command[2:] = []
            self.assertEqual(bridge.main(), 0)
            boot.assert_called_once_with(None, interactive=True, canvas_profile=None,
                                         desks_profile=None, views_profile=None)
            for profile in ("--canvas-profile", "--desks-profile", "--views-profile"):
                command[1:] = ["smoke", profile, str(self.profile)]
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


def views_event(sequence, words):
    body = b",".join(str(value).encode() for value in words)
    return (b'{"schema":1,"event":"workspace.views_applied","level":"info",'
            b'"sequence":%d,"views":[%s]}\r\n' % (sequence, body))


class uniscreen_views_test(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.profile = Path(directory.name) / "Views"
        self.log = self.profile.with_name("serial.log")
        # Two full-length names with equal first banks. The same names
        # are legal in a different application. Exercise a long COM1 line.
        bank = sum(38 << (6 * pos) for pos in range(10))
        self.views = (*held[:2], bank, bank, *desks[2:], bank, bank - 1) * 2 + (*held[:2], bank, bank) * 2
        self.empty = (0,) * 24

    def test_canonical_names_and_compact_pairs_per_application(self):
        valid = bridge.exec_anomalous_uniscreen_views_valid
        self.assertTrue(valid(self.views))
        self.assertTrue(valid(self.empty))
        self.assertTrue(valid(self.views[:4] + self.empty[4:]))
        self.assertTrue(valid(self.empty[:8] + self.views[8:]))
        self.assertTrue(valid(self.empty[:16] + self.views[16:20] + self.empty[20:]))
        self.assertTrue(valid(self.empty[:20] + self.views[20:]))
        self.assertTrue(valid((*desks[:2], 1 | 27 << 6 | 29 << 12, 0) + self.empty[4:]))
        self.assertFalse(valid(self.views[:-1]))
        self.assertFalse(valid(self.views + (0,)))
        for offset in (0, 8):
            for pair in (self.empty[:4] + self.views[4:8], self.views[:4] * 2,
                         (0, 0, 1, 0) + self.empty[:4], (*desks[:2], 0, 0) + self.empty[:4]):
                self.assertFalse(valid(self.views[:offset] + pair + self.views[offset + 8:]))
        for offset in range(0, 24, 4):
            for index, value in ((0, 0), (1, 0), (0, 1 << 58), (1, 1 << 40),
                                 (2, 1 << 60), (3, 1 << 60), (2, 28), (2, 39), (2, 63),
                                 (2, 0), (2, 1), (3, 1 << 6), (2, 27 | 1 << 6),
                                 (3, 1 | 27 << 6), (3, 27 | 27 << 6 | 1 << 12)):
                words = list(self.views)
                words[offset + index] = value
                with self.subTest(offset=offset, index=index, value=value):
                    self.assertFalse(valid(words))

    def test_views_follow_the_optional_canvas_and_desk_records(self):
        latest = bridge.exec_anomalous_uniscreen_views_latest
        event = views_event(2, self.views)
        self.assertGreater(len(event), 256)
        for canvas in (b"", applied(2, tide)):
            for pair in (b"", desk_event(2, desks)):
                self.log.write_bytes(frame(2) + canvas + pair + event)
                self.assertEqual(latest(self.log), self.views)
                self.assertEqual(bridge.exec_anomalous_uniscreen_profiles_latest(self.log),
                                 (tide if canvas else None, desks if pair else None))
        for invalid in (event, frame(1) + event, frame(2) + event[:-1], frame(2) + b"x" * 640 + event,
                        frame(2) + b"gap\n" + event, frame(2) + desk_event(1, desks) + event,
                        frame(2) + desk_event(2, desks) * 2 + event,
                        frame(2) + desk_event(2, desks) + applied(2, tide) + event,
                        frame(2) + event.replace(b'"views":[', b'"views":[0'),
                        frame(2) + event.replace(b'"views":[', b'"views":[],"views":['),
                        frame(2) + views_event(2, self.views[:-1]),
                        frame(2) + views_event(2, (0, *self.views[1:])),
                        frame(2**64) + views_event(2**64, self.views),
                        frame(2) + event + b'{"reason":"watchdog"}\r\n'):
            with self.subTest(invalid=invalid):
                self.log.write_bytes(invalid)
                self.assertIsNone(latest(self.log))
        gone = views_event(2, self.empty)
        self.log.write_bytes(frame(2) + event + gone)
        self.assertEqual(latest(self.log), self.views)
        self.log.write_bytes(frame(2) + event + frame(2) + gone)
        self.assertEqual(latest(self.log), self.empty)

    def test_views_reject_unrecognized_and_stale_files_and_save_a_verified_clear(self):
        load = bridge.exec_anomalous_uniscreen_views_load
        save = bridge.exec_anomalous_uniscreen_profiles_save
        record = bridge.views_struct.pack(b"UVW1", *self.views)
        self.assertEqual(len(record), 196)
        self.log.write_bytes(frame(1) + views_event(1, self.empty))
        for damaged in (b"", record[:-1], record + b"x", b"UVW2" + record[4:],
                        record[:4] + bytes(8) + record[12:]):
            self.profile.write_bytes(damaged)
            self.assertIsNone(load(self.profile))
            with self.assertRaisesRegex(RuntimeError, "unrecognized"):
                save(None, None, self.log, views_profile=self.profile)
            self.assertEqual(self.profile.read_bytes(), damaged)
        self.profile.write_bytes(record)
        with self.assertRaisesRegex(RuntimeError, "changed"):
            save(None, None, self.log, views_profile=self.profile)
        self.assertEqual(load(self.profile), self.views)
        save(None, None, self.log, views_profile=self.profile, views=self.views)
        self.assertEqual(self.profile.read_bytes(), b"UVW1" + bytes(192))
        self.assertEqual(load(self.profile), self.empty)
        self.assertFalse(list(self.profile.parent.glob(".views-*")))

    def test_views_use_a_distinct_sealed_seed_and_only_save_on_clean_close(self):
        vm = Mock(log=self.log)
        self.log.write_bytes(frame(1) + views_event(1, self.views))
        boot_guest = bridge.exec_anomalous_uniscreen_queue_boot
        with patch.object(bridge.uniscreen, "boot", return_value=nullcontext(vm)) as boot:
            for status in (1, 0):
                vm.process.poll.return_value = status
                with boot_guest(None, views_profile=self.profile):
                    self.assertEqual(boot.call_args.kwargs["pass_fds"], ())
                self.assertEqual(self.profile.exists(), status == 0)
            before = self.profile.stat()
            self.assertEqual(stat.S_IMODE(before.st_mode), 0o600)
            with boot_guest(42, views_profile=self.profile):
                args, options = boot.call_args
                scene, library = options["pass_fds"]
                self.assertEqual(scene, 42)
                self.assertNotIn(str(self.profile), str(args))
                self.assertIn(f"name=opt/anomalous/uniscreen-views,file=/proc/self/fd/{library}", args)
                self.assertEqual(os.pread(library, 197, 0), self.profile.read_bytes())
                with self.assertRaises(OSError):
                    os.pwrite(library, b"x", 0)
            self.assertTrue(os.path.samestat(before, self.profile.stat()))
            for other in ("desks_profile", "canvas_profile"):
                with self.assertRaisesRegex(ValueError, "distinct"):
                    with boot_guest(None, views_profile=self.profile, **{other: self.profile}):
                        self.fail("duplicated profile destination")


if __name__ == "__main__":
    unittest.main()
