#!/usr/bin/env python3
"""Offline rejection cases for the paused q35 aperture check."""
from copy import deepcopy
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch


spec = importlib.util.spec_from_file_location("aperture", Path(__file__).with_name("threshold-aperture.py"))
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)


class aperture_tests(unittest.TestCase):
    def setUp(self):
        self.fields = [b"ANOMBOOT", 2, 88, 128, 3, 0xd0000000, 3072, 1024, 768, 24,
                       16, 8, 8, 8, 0, 8, 0x11000, 9, 24]
        self.display = dict(schema=1, event="boot.display.ready", width=1024, height=768, pitch=3072, bpp=24)
        self.bar = dict(bar=0, address=self.fields[5], type="memory", mem_type_64=False,
                        prefetch=True, size=16 << 20)
        self.control = dict(self.bar, bar=2, address=0xf1000000, size=4096, prefetch=False)
        self.device = dict(qdev_id="threshold-vga", bus=0, slot=1, function=0,
                           id=dict(vendor=0x1234, device=0x1111), class_info={"class": 0x0300},
                           regions=[self.bar, self.control])
        self.devices = [self.device]
        self.buses = [dict(bus=0, devices=self.devices)]

    def compare(self):
        return check.compare(check.omen.pack(*self.fields), self.display, self.buses)

    def reject(self, reason):
        with self.assertRaisesRegex(check.refusal, "^" + reason + "$"):
            self.compare()

    def test_geometry_and_endpoints(self):
        self.assertEqual(self.compare(), (2359296, 16 << 20))
        # Include row padding, permit an exclusive end exactly at 4 GiB.
        self.fields[5] = self.bar["address"] = (1 << 32) - (16 << 20)
        self.fields[6] = self.display["pitch"] = 4096
        self.fields[8] = self.display["height"] = 4096
        self.assertEqual(self.compare(), (16 << 20, 16 << 20))
        self.fields[8] = self.display["height"] = 4097
        self.reject("identity_limit")
        self.fields[5] = self.bar["address"] = 0xd0000000
        self.reject("extent_outside_bar")

    def test_omen(self):
        raw = check.omen.pack(*self.fields)
        for broken in (raw[:-1], raw + b"x"):
            with self.assertRaisesRegex(check.refusal, "omen_length"):
                check.geometry(broken, self.display)
        for index, value, reason in (
                (0, b"INVALID!", "omen_schema"), (1, 1, "omen_schema"), (2, 87, "omen_schema"),
                (4, 2, "omen_schema"), (6, 3071, "geometry"), (7, 0, "geometry"),
                (8, 0, "geometry"), (9, 33, "geometry"), (10, 17, "channel"), (11, 0, "channel"),
                (12, 7, "overlapping_channels"), (15, 17, "channel"), (16, 0, "map_header"),
                (17, 65, "map_header"), (18, 20, "map_header"), (6, 3100, "display_mismatch"),
                (5, self.fields[5] + 4, "base_mismatch")):
            with self.subTest(field=index, reason=reason):
                self.fields[index] = value
                self.reject(reason)
                self.fields = list(check.omen.unpack(raw))

    def test_bar_and_identity(self):
        for obj, key, value, reason in (
                (self.bar, "size", 0, "bar_assignment"), (self.bar, "size", 1 << 24 | 1, "bar_assignment"),
                (self.bar, "address", -1, "invalid_number"), (self.bar, "address", 1 << 32, "bar_assignment"),
                (self.bar, "address", self.fields[5] + 4096, "bar_assignment"),
                (self.bar, "address", 0, "bar_assignment"), (self.bar, "type", "io", "bar_assignment"),
                (self.bar, "prefetch", False, "bar_assignment"), (self.bar, "mem_type_64", True, "bar_assignment"),
                (self.bar, "bar", False, "invalid_number"), (self.control, "bar", 0, "vga_layout"),
                (self.control, "address", self.fields[5], "control_assignment"),
                (self.device["id"], "device", 1, "vga_identity"), (self.device, "slot", 2, "vga_identity"),
                (self.device, "qdev_id", "other", "vga_identity"), (self.device, "regions", [self.bar], "vga_layout"),
                (self.device["class_info"], "class", 0x0200, "display_count")):
            with self.subTest(field=key, reason=reason):
                old = obj[key]
                obj[key] = value
                self.reject(reason)
                obj[key] = old
        self.device["pci_bridge"] = {}
        self.reject("topology")

    def test_only_the_expected_pair_counts(self):
        second = deepcopy(self.device)
        second.update(qdev_id="second-vga", slot=2, class_info={"class": 0x0380})
        second["regions"][0]["address"] += 16 << 20
        second["regions"][1]["address"] += 16 << 20
        self.devices.insert(0, second)
        self.reject("ambiguous_display")
        second["qdev_id"] = "unrelated"
        self.reject("vga_identity")
        second["qdev_id"] = "second-vga"
        second["class_info"]["class"] = 0x0300
        self.reject("vga_identity")
        second["class_info"]["class"] = 0x0380
        for index, address in ((1, self.control["address"]), (1, self.fields[5]),
                               (0, self.control["address"] & ~((16 << 20) - 1))):
            with self.subTest(index=index, address=address):
                original = second["regions"][index]["address"]
                second["regions"][index]["address"] = address
                self.reject("overlapping_assignment")
                second["regions"][index]["address"] = original
        second["regions"][0]["address"] = self.fields[5]
        self.reject("duplicate_aperture")
        self.devices.append(second)
        self.reject("display_count")

    def test_serial_requires_one_ready_display(self):
        display = json.dumps(self.display).encode() + b"\n"
        ready = b'{"schema":1,"event":"boot.ready","framebuffer":true}\n'
        self.assertEqual(check.boot_display(display + ready), self.display)
        for data in (ready, display, display + ready * 2, display * 2 + ready, display + ready.replace(b"true", b"false")):
            with self.assertRaisesRegex(check.refusal, "boot_display"):
                check.boot_display(data)

    def conflict_log(self):
        return [
            dict(schema=1, event="boot.kernel.enter", level="info"),
            dict(schema=1, event="kernel.fault_path.ready", level="info"),
            dict(schema=1, event="boot.omen.accepted", level="info", version=2),
            dict(schema=1, event="boot.memory.invalid", level="fatal", reason="framebuffer_conflict"),
            dict(schema=1, event="boot.memory.diagnostic", level="info", surface="vga_text"),
        ]

    def test_conflict_must_finish_without_framebuffer_output(self):
        events = self.conflict_log()
        for records in (events[:-1], events[:3] + events[:2:-1],
                        events[:3] + [dict(events[3], reason="handoff_schema"), events[4]],
                        events[:-1] + [dict(events[-1], surface="framebuffer")],
                        events + [dict(event="boot.ready")], events + [events[-1]]):
            with self.assertRaisesRegex(check.refusal, "unexpected_conflict_result"):
                check.conflict_records("\n".join(map(json.dumps, records)).encode())

    def test_conflict_requires_one_complete_usable_ram_extent(self):
        start, length = check.ram_target, 2359296
        entry = check.region.pack
        ram = entry(start, length, 1, 1)
        check.confirmed_ram(ram, length)
        check.confirmed_ram(entry(start - 1, length + 1, 1, 1) + entry(start + length, 1, 2, 1), length)
        for data in (b"", ram[:-1], ram * 65, ram + ram, entry(start, length, 1, 0),
                     entry(start, length, 1, 3), entry(start, length, 2, 1), entry(start, length - 1, 1, 1),
                     ram + entry(start + length - 1, 1, 2, 1), ram + entry((1 << 64) - 1, 2, 1, 1)):
            with self.assertRaises(check.refusal):
                check.confirmed_ram(data, length)
        for size in (0, check.vga_bytes + 1):
            with self.assertRaisesRegex(check.refusal, "ram_bounds"):
                check.confirmed_ram(ram, size)

    def test_conflict_checks_all_bytes_and_never_follows_a_guest_pointer(self):
        with tempfile.TemporaryDirectory() as directory, patch.object(check, "command") as command:
            root = Path(directory)
            self.fields[-2] = 1
            (root / "single.bin").write_bytes(check.omen.pack(*self.fields))
            length = self.fields[6] * self.fields[8]
            table = self.fields[16] + 16
            self.fields[5], self.fields[16] = check.ram_target, table
            (root / "conflict.bin").write_bytes(check.omen.pack(*self.fields))
            (root / "map.bin").write_bytes(check.region.pack(check.ram_target, length, 1, 1))
            (root / "before.bin").write_bytes(bytes(length))
            (root / "after.bin").write_bytes(bytes(length))
            transcript = "\n".join(map(json.dumps, self.conflict_log())).encode()
            args = root, None, transcript, 65536, table, length
            check.check_conflict(*args)
            self.assertEqual(command.call_count, 3)
            (root / "after.bin").write_bytes(bytes(length - 1) + b"x")
            with self.assertRaisesRegex(check.refusal, "ram_modified"):
                check.check_conflict(*args)
            command.reset_mock()
            self.fields[16] += 8
            (root / "conflict.bin").write_bytes(check.omen.pack(*self.fields))
            with self.assertRaisesRegex(check.refusal, "unexpected_handoff"):
                check.check_conflict(*args)
            self.assertEqual(command.call_count, 1)


if __name__ == "__main__":
    unittest.main()
