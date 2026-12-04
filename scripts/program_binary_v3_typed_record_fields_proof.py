#!/usr/bin/env python3
"""Qualify bounded typed record fields in binary NIL v3."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v3_execution_proof import fixtures as execution_fixtures, v3_header
from program_binary_v3_integer_text_proof import (
    binary_edition, interpreter_pin, pure_result, refused, sdk_result, wire_string,
)
from program_binary_v3_proof import edition_pins, pinned
from program_binary_v5_proof import base, invoke, require

intent = "Check typed SSE record fields and aliasing"
compiler_inputs = {
    "sse-decoder.matrix": "83c81667cd7dae51442f981cb7a518fcd6ab73abb0d65052edef42f593f3b816",
    "sse-decoder-v3.nil": "036376518975d9a601c5000e84ea291898d666f6ff1ec3952052ab47910d8be1",
    "sse-decoder-text.nil": "1916f5d604ada5ffa9cef8f1c374640c497029ef352750fda467f4a1bd3ff296",
}
layout = (("count", "i64"), ("open", "bool"), ("name", "text"), ("parts", "array<text>"))
make = ("NEW_STRUCT", "decoder")
zero = ("PUSH_CONST", "0")
one = ("PUSH_CONST", "1")
text0 = ("PUSH_CONST_STR", "S0")
empty_parts = ("NEW_ARRAY_LITERAL", "0", "text")


def fixture(instructions, constants=(), fields=layout):
    return binary_edition(instructions, constants, intent=intent, records=(("decoder", fields),))


def wire_fixture():
    instructions = [
        make, one, ("CAST", "bool"), ("SET_FIELD", "open"),
        text0, ("PUSH_CONST_STR", "S1"), ("STR_CONCAT",), ("SET_FIELD", "name"),
        text0, ("NEW_ARRAY_LITERAL", "1", "text"), ("SET_FIELD", "parts"), ("STORE_LOCAL", "record"),
        ("LOAD_LOCAL", "record"), ("STORE_LOCAL", "alias"),
        ("LOAD_LOCAL", "alias"), ("GET_FIELD", "parts"), ("STORE_LOCAL", "old_parts"),
        text0, ("NEW_ARRAY_LITERAL", "1", "text"), ("STORE_LOCAL", "neighbor"),
        ("LOAD_LOCAL", "record"), ("GET_FIELD", "parts"), ("PUSH_CONST_STR", "S1"), ("CALL", "array__push", "2"),
    ]

    def equal(operations, expected):
        instructions.extend((*operations, expected, ("CMP_EQ",), ("JMP_IF_NOT", "failed")))

    instructions.extend((("LOAD_LOCAL", "alias"), ("GET_FIELD", "open"), ("JMP_IF_NOT", "failed")))
    equal((("LOAD_LOCAL", "alias"), ("GET_FIELD", "name")), ("PUSH_CONST_STR", "S2"))
    equal((("LOAD_LOCAL", "alias"), ("GET_FIELD", "count")), zero)
    equal((("LOAD_LOCAL", "old_parts"), one, ("GET_INDEX",)), ("PUSH_CONST_STR", "S1"))
    instructions.extend((
        ("LOAD_LOCAL", "alias"), zero, ("CAST", "bool"), ("SET_FIELD", "open"),
        empty_parts, ("SET_FIELD", "parts"), ("POP",),
        ("LOAD_LOCAL", "record"), ("GET_FIELD", "open"), ("JMP_IF", "failed"),
    ))
    equal((("LOAD_LOCAL", "record"), ("GET_FIELD", "parts"), ("LEN",)), zero)
    equal((("LOAD_LOCAL", "old_parts"), ("LEN",)), ("PUSH_CONST", "2"))
    equal((("LOAD_LOCAL", "neighbor"), zero, ("GET_INDEX",)), text0)
    instructions.extend((("PUSH_CONST", "84"), ("RET",), ("LABEL", "failed"), one, ("RET",)))
    return fixture(instructions, ("é", "🙂", "é🙂"))


def runtime_fault(args, path, label, error):
    raw = invoke(args.candidate, path, args.output, label + "-raw", ceiling=0)
    prod = invoke(args.production_candidate, path, args.output, label + "-production", production=True, ceiling=0)
    require(raw == prod and raw["status"] == "execution_refused" and raw["error"] == error
            and raw["result"] is None and raw["instructions"] > 0 and raw["output_hex"] == ""
            and raw["console_calls"] == raw["output_bytes"] == 0, f"expected runtime {error} from {label}")
    return {"raw": raw, "production": prod}


def qualification(args):
    inputs = [pinned(args.sdk, interpreter_pin), pinned(args.meter, execution_fixtures["authored-meter"][1])]
    inputs.extend(base.record_tool(path) for path in (
        args.candidate, args.production_candidate, args.previous_candidate, args.previous_production_candidate,
        Path(__file__).resolve(),
    ))
    for name, digest in compiler_inputs.items():
        inputs.append(pinned(args.fixtures / name, digest))
    authored = args.fixtures / "sse-decoder-v3.nil"
    require(authored.read_bytes().startswith(v3_header), "authored edition is not binary v3")
    applications = {}
    for name, (_, _, digest, _) in edition_pins.items():
        path = args.bundle / f"{name}.nil"
        inputs.append(pinned(path, digest))
        applications[name] = path

    args.output.mkdir(parents=True)
    wire = args.output / "typed-record-fields-wire.nil"
    wire.write_bytes(wire_fixture())
    inputs.append(base.record_tool(wire))
    base.write_json(args.output / "inputs.json", inputs)
    outcomes = {
        "authored_v3": pure_result(args, authored, "authored", 83),
        "authored_text_sdk": sdk_result(args, args.fixtures / "sse-decoder-text.nil", "authored-text-sdk", 83),
        "wire_v3": pure_result(args, wire, "wire", 84),
    }
    negatives = [
        refused(args, authored, "prior-profile-authored", "manifest_syntax", previous=True),
        refused(args, wire, "prior-profile-wire", "manifest_syntax", previous=True),
        refused(args, args.meter, "console-ceiling", "manifest_ceiling"),
    ]
    meter = invoke(args.production_candidate, args.meter, args.output, "console-permitted", production=True)
    prior_meter = invoke(args.previous_production_candidate, args.meter, args.output,
                         "prior-console-permitted", production=True)
    require(meter == prior_meter and meter["result"] == 7 and meter["output_hex"] == b"meter\n21\n".hex(),
            "profile 27 changed the console service")
    outcomes["console_permitted"] = meter

    for label, operations in (
        ("text-field-integer-store", (make, one, ("SET_FIELD", "name"), ("POP",))),
        ("bool-field-i64-store", (make, one, ("SET_FIELD", "open"), ("POP",))),
        ("array-field-integer-array-store", (
            make, ("NEW_ARRAY_LITERAL", "0", "i64"), ("SET_FIELD", "parts"), ("POP",),
        )),
        ("array-field-scalar-store", (make, text0, ("SET_FIELD", "parts"), ("POP",))),
        ("scalar-field-receiver", (one, text0, ("SET_FIELD", "name"), ("POP",))),
    ):
        path = args.output / f"{label}.nil"
        path.write_bytes(fixture((*operations, zero, ("RET",)), ("sample",)))
        negatives.append(refused(args, path, label, "manifest_syntax"))
    for label, field in (
        ("integer-array-field", "array<i64>"),
        ("bool-array-field", "array<bool>"),
        ("nested-array-field", "array<array<text>>"),
        ("noncanonical-array-field", "array< text >"),
    ):
        path = args.output / f"{label}.nil"
        path.write_bytes(fixture((zero, ("RET",)), fields=(("invalid", field),)))
        negatives.append(refused(args, path, label, "manifest_syntax"))
    for name, path in applications.items():
        negatives.append(refused(args, path, "antimatter-" + name, "manifest_limit"))

    faults = {}
    for field in ("name", "open", "parts"):
        label = f"uninitialized-{field}"
        path = args.output / f"{label}.nil"
        path.write_bytes(fixture((make, ("GET_FIELD", field), ("POP",), zero, ("RET",))))
        faults[label] = runtime_fault(args, path, label, "record_uninitialized")
    path = args.output / "record-limit.nil"
    path.write_bytes(fixture((make, ("POP",)) * 129 + (zero, ("RET",))))
    faults["record-limit"] = runtime_fault(args, path, "record-limit", "record_limit")
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "receipts.json", {"matched": outcomes, "refusals": negatives, "faults": faults})
    summary = {
        "status": "bounded_v3_typed_record_fields_passed", "language_profile": 27,
        "sdk_revision": base.revision, "zero_service_v3_fixtures": 2,
        "pre_execution_boundary_refusals": len(negatives), "runtime_boundary_refusals": len(faults),
        "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_wire_fixture_has_exact_layout_and_array_mutation(self):
        edition = wire_fixture()
        self.assertTrue(edition.startswith(v3_header))
        for field, kind in layout:
            self.assertIn(wire_string(field) + wire_string(kind), edition)
        self.assertEqual(edition.count(wire_string("SET_FIELD")), 5)
        self.assertEqual(edition.count(wire_string("array__push")), 1)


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
        print(f"Binary NIL v3 typed record field qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
