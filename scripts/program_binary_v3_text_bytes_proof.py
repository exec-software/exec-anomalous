#!/usr/bin/env python3
"""Qualify exact v3 byte indexing and byte length against the pinned SDK."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v3_execution_proof import fixtures as previous_fixtures, v3_header
from program_binary_v3_integer_text_proof import (
    binary_edition, interpreter_pin, pure_result, refused, sdk_result, wire_string,
)
from program_binary_v3_proof import edition_pins, pinned
from program_binary_v5_proof import base, invoke, require

compiler_inputs = {
    "text-bytes.ny": "fc9a7b27bff4e99f805a53b065b32b5304cbe2c6f5db5fbba8e4b02fe76d040d",
    "text-bytes-v3.nil": "63be38140e2f963e01479b3a090e319e83c865bb2e56117e4668ec94538f434e",
    "text-bytes-text.nil": "ec79435f8b041be293917baa565fe0dde2191befcd3dd4df7a8f6547a37f6157",
}
byte_at = ("INTEROP_CALL", "intrinsic", "text.byte_at", "2", "i64")
length = ("STRLEN",)
intent = "Check the decoded text byte length and indexed reads"


def wire_fixture():
    constants = ("", "é🙂", 'a\t\n\\"')
    empty = (("PUSH_CONST_STR", "S0"),)
    multibyte = (("PUSH_CONST_STR", "S1"),)
    escaped = (("PUSH_CONST_STR", "S2"),)
    computed = (*multibyte, *escaped, ("STR_CONCAT",))
    formatted = (("PUSH_CONST", "-42"), ("CAST", "text"))
    instructions = []

    def check(operands, operation, expected):
        instructions.extend((
            *operands, operation, ("PUSH_CONST", str(expected)),
            ("CMP_EQ",), ("JMP_IF_NOT", "failed"),
        ))

    for value, size in [(empty, 0), (multibyte, 6), (escaped, 5), (computed, 11), (formatted, 3)]:
        check(value, length, size)
    for value, index, expected in (
        (empty, 0, -1), (multibyte, 0, 195), (multibyte, 1, 169),
        (multibyte, 2, 240), (multibyte, 5, 130), (multibyte, 6, -1),
        (multibyte, -1, -1), (multibyte, -(1 << 63), -1), (multibyte, (1 << 63) - 1, -1),
        (escaped, 1, 9), (escaped, 2, 10), (escaped, 3, 92), (escaped, 4, 34),
        (computed, 1, 169), (computed, 6, 97), (computed, 7, 9),
        (computed, 10, 34), (computed, 11, -1), (formatted, 0, 45),
    ):
        check((*value, ("PUSH_CONST", str(index))), byte_at, expected)
    instructions.extend((
        ("PUSH_CONST", "76"), ("RET",), ("LABEL", "failed"), ("PUSH_CONST", "1"), ("RET",),
    ))
    return binary_edition(instructions, constants, intent=intent)


def qualification(args):
    inputs = [pinned(args.sdk, interpreter_pin)]
    inputs.extend(base.record_tool(path) for path in (
        args.candidate, args.production_candidate, args.previous_candidate,
        args.previous_production_candidate, Path(__file__).resolve(),
    ))
    for name, digest in compiler_inputs.items():
        inputs.append(pinned(args.fixtures / name, digest))
    authored = args.fixtures / "text-bytes-v3.nil"
    authored_data = authored.read_bytes()
    require(authored_data.startswith(v3_header), "authored edition is not binary v3")
    meter = args.meter
    inputs.append(pinned(meter, previous_fixtures["authored-meter"][1]))
    applications = {}
    for name, (_, _, digest, _) in edition_pins.items():
        path = args.bundle / f"{name}.nil"
        inputs.append(pinned(path, digest))
        applications[name] = path

    args.output.mkdir(parents=True)
    wire = args.output / "text-byte-reads-wire.nil"
    wire.write_bytes(wire_fixture())
    inputs.append(base.record_tool(wire))
    base.write_json(args.output / "inputs.json", inputs)
    outcomes = {
        "authored_v3": pure_result(args, authored, "authored", 75),
        "authored_text_sdk": sdk_result(args, args.fixtures / "text-bytes-text.nil", "authored-text-sdk", 75),
        "wire_v3": pure_result(args, wire, "wire", 76),
    }
    negatives = [
        refused(args, authored, "prior-profile-authored", "manifest_unsupported", previous=True),
        refused(args, wire, "prior-profile-wire", "manifest_unsupported", previous=True),
        refused(args, meter, "console-ceiling", "manifest_ceiling"),
    ]
    permitted_meter = invoke(args.production_candidate, meter, args.output, "console-permitted", production=True)
    previous_meter = invoke(args.previous_production_candidate, meter, args.output, "prior-console-permitted",
                            production=True)
    require(permitted_meter == previous_meter and permitted_meter["status"] == "returned"
            and permitted_meter["result"] == 7 and permitted_meter["output_hex"] == b"meter\n21\n".hex(),
            "profile 24 changed the console service")
    outcomes["console_permitted"] = permitted_meter

    marker = wire_string('@intrinsic("text.byte_at")')
    require(authored_data.count(marker) == 1, "expected the one compiler wrapper annotation")
    missing_marker = args.output / "wrong-wrapper-marker.nil"
    missing_marker.write_bytes(authored_data.replace(marker, wire_string('@intrinsic("text.byte_up")'), 1))
    negatives.append(refused(args, missing_marker, "wrong-wrapper-marker", "manifest_unsupported"))
    text_value = ("PUSH_CONST_STR", "S0")
    int_value = ("PUSH_CONST", "0")
    for label, operations, error in (
        ("wrong-provider", (text_value, int_value, ("INTEROP_CALL", "runtime", *byte_at[2:])), "manifest_unsupported"),
        ("wrong-target", (text_value, int_value, ("INTEROP_CALL", "intrinsic", "text.from_byte", "2", "i64")),
         "manifest_unsupported"),
        ("wrong-arity", (text_value, int_value, ("INTEROP_CALL", "intrinsic", "text.byte_at", "1", "i64")),
         "manifest_unsupported"),
        ("wrong-result-type", (text_value, int_value, ("INTEROP_CALL", *byte_at[1:4], "text")),
         "manifest_unsupported"),
        ("wrong-index-kind", (text_value, text_value, byte_at), "manifest_syntax"),
        ("wrong-text-kind", (int_value, int_value, byte_at), "manifest_syntax"),
        ("wrong-length-kind", (int_value, length), "manifest_syntax"),
        ("length-with-operand", (text_value, ("STRLEN", "text")), "manifest_syntax"),
    ):
        path = args.output / f"{label}.nil"
        path.write_bytes(binary_edition((*operations, ("POP",), int_value, ("RET",)), ("text",), intent=intent))
        negatives.append(refused(args, path, label, error))
    for name, path in applications.items():
        negatives.append(refused(args, path, "antimatter-" + name, "manifest_limit"))
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "receipts.json", {"matched": outcomes, "refusals": negatives})
    summary = {
        "status": "bounded_v3_text_bytes_passed", "language_profile": 24,
        "sdk_revision": base.revision, "zero_service_v3_fixtures": 2,
        "pre_execution_boundary_refusals": len(negatives), "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_wire_fixture_covers_lengths_and_exact_read_shape(self):
        edition = wire_fixture()
        self.assertTrue(edition.startswith(v3_header))
        self.assertEqual(edition.count(wire_string("STRLEN")), 5)
        self.assertEqual(edition.count(wire_string("text.byte_at")), 19)
        self.assertIn("é🙂".encode(), edition)
        self.assertIn(b'a\t\n\\"', edition)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    paths = ("candidate", "production-candidate", "previous-candidate", "previous-production-candidate",
             "fixtures", "meter", "sdk", "bundle", "output")
    for name in paths:
        parser.add_argument("--" + name, type=lambda path: Path(path).resolve())
    args = parser.parse_args()
    if args.self_test:
        result = unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(proof_tests))
        return 0 if result.wasSuccessful() else 1
    for name in paths:
        if getattr(args, name.replace("-", "_")) is None:
            parser.error("--" + name + " is required")
    try:
        qualification(args)
    except (AssertionError, ValueError, OSError) as error:
        print(f"Binary NIL v3 text byte qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
