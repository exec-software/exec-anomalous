"""The v1 comparator must reject shared errors as well as differences."""

from copy import deepcopy
from hashlib import sha256
import json
import unittest
from unittest.mock import Mock

import compare_antimatter_receipts as receipts
import preview_native_antimatter as preview


def synthetic_reference():
    proposal = json.dumps(preview.sample(), separators=(",", ":")).encode()
    exchanges = []
    for index in range(4):
        request = proposal if index == 1 else b""
        exchanges.append({
            "method": "conversations:save" if request else "conversations:load",
            "request_bytes": len(request), "request_sha256": sha256(request).hexdigest(),
            "reply_bytes": 1303 if index else 106,
            "reply_sha256": ("0dcb493a7097b0c4285d9bf851ec306f97e5fd4336ed88bfb9f11f886bb3b556" if index
                             else "f4c3403e97bfc331b0227f7ca01d0f163c6c5a6969ca6a48e7bbd7163b692201"),
        })
    closed = {"termination": "closed", "authority_revoked": True, "resources_restored": True}
    return {
        "schema": "anomalous.antimatter.conversations.v1", "target": "native",
        "boot_sha256": "a" * 64, "accelerator": "tcg", "round_trip_ns": [1, 2, 3, 4],
        "packages": {name: digest for name, (_, _, digest) in preview.packages.items()},
        "exchanges": exchanges, "frames_rgb24_sha256": receipts.frames.copy(),
        "native": {
            "logical_disk_sha256": receipts.logical_disk,
            "boots": [
                dict(closed, program_tasks=8, commits=1, sector_flushes=2, sector_writes=129),
                dict(closed, program_tasks=2, commits=0, sector_flushes=0, sector_writes=0),
            ],
        },
    }


class receipt_test(unittest.TestCase):
    def setUp(self):
        self.reference = synthetic_reference()
        self.application = {"schema": self.reference["schema"], "target": "linux-elf",
                            "exchanges": deepcopy(self.reference["exchanges"])}

    def test_rebuilds_and_accelerators_can_change(self):
        other = dict(self.reference, boot_sha256="b" * 64, accelerator="kvm", round_trip_ns=[5] * 4)
        receipts.compare(self.reference, other, False)
        receipts.compare(self.reference, self.application, True)
        with self.assertRaises(ValueError):
            receipts.compare(self.reference, self.application, False)

    def check_invalid_native(self, invalid):
        for left, right, application_only in [
            (self.reference, invalid, False), (invalid, invalid, False), (invalid, self.application, True)
        ]:
            with self.assertRaises(ValueError):
                receipts.compare(left, right, application_only)

    def test_required_reference_fields(self):
        for section in ((), ("native",), ("native", "boots", 1), ("frames_rgb24_sha256",),
                        ("packages",), ("exchanges", 0)):
            record = deepcopy(self.reference)
            fields = record
            for key in section:
                fields = fields[key]
            for key in list(fields):
                with self.subTest(section=section, key=key):
                    value = fields.pop(key)
                    self.check_invalid_native(record)
                    fields[key] = value

    def test_matching_but_invalid_native_records(self):
        for path, replacement in [
            (("target",), "other"), (("schema",), "unknown"), (("accelerator",), "unknown"),
            (("boot_sha256",), "q" * 64), (("boot_sha256",), "a" * 63),
            (("round_trip_ns",), [1, 2, 3]), (("round_trip_ns", 0), True), (("round_trip_ns", 1), -1),
            (("frames_rgb24_sha256", "down"), "a" * 64), (("frames_rgb24_sha256", "pgdn"), "x"),
            (("native", "logical_disk_sha256"), "b" * 64),
            (("native", "boots", 0, "authority_revoked"), 1),
            (("native", "boots", 0, "commits"), True),
            (("native", "boots", 1, "resources_restored"), False),
            (("native", "boots", 1, "sector_writes"), 0.0),
            (("native", "boots", 1, "sector_flushes"), 1),
            (("native", "boots", 1, "termination"), "other"),
        ]:
            with self.subTest(path=path, replacement=replacement):
                record = deepcopy(self.reference)
                fields = record
                for key in path[:-1]:
                    fields = fields[key]
                fields[path[-1]] = replacement
                self.check_invalid_native(record)

    def test_application_exchanges_must_match_exactly(self):
        for index, original in enumerate(self.application["exchanges"]):
            for key in original:
                with self.subTest(index=index, key=key):
                    candidate = deepcopy(self.application)
                    exchange = candidate["exchanges"][index]
                    value = exchange[key]
                    exchange[key] = float(value) if type(value) is int else "other"
                    with self.assertRaises(ValueError):
                        receipts.compare(self.reference, candidate, True)
        self.application["exchanges"][0]["request_bytes"] = False
        with self.assertRaises(ValueError):
            receipts.compare(self.reference, self.application, True)
        self.application["exchanges"][0]["request_bytes"] = 0
        self.application["exchanges"].pop()
        with self.assertRaises(ValueError):
            receipts.compare(self.reference, self.application, True)

    def test_duplicate_json_fields_fail_before_comparison(self):
        path = Mock()
        path.read_bytes.return_value = json.dumps(self.reference).replace(
            '"commits": 1', '"commits": 0, "commits": 1').encode()
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            receipts.read(path)
