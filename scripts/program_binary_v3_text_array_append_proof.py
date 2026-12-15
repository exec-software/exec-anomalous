#!/usr/bin/env python3
"""Qualify bounded binary NIL v3 text-array append."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v3_execution_proof import fixtures as execution_fixtures, v3_header
from program_binary_v3_immutable_arrays_proof import compiler_inputs as immutable_inputs
from program_binary_v3_integer_text_proof import (
    binary_edition, interpreter_pin, pure_result, refused, sdk_result, wire_string,
)
from program_binary_v3_proof import edition_pins, pinned
from program_binary_v5_proof import base, invoke, require

intent = "Check bounded text array append and aliasing"
authored_result = 79
compiler_inputs = {
    "join-parts.matrix": "7cc356acf4e397745f81a9aebdd464938ff3c08687998c75246eda8d8d5c34d0",
    "join-parts-v3.nil": "bf850404e287369248e8a8ee0aca77ef67f73285732cee96063e58d2e911c4ea",
    "join-parts-text.nil": "87c4fe5d46a51e2b3f6c76d7fa96412732db6ee4b14fbe5c5fdefd5d35484560",
}
append_text = ("CALL", "array__push", "2")
zero = ("PUSH_CONST", "0")
empty_text_array = ("NEW_ARRAY_LITERAL", "0", "text")
text0 = ("PUSH_CONST_STR", "S0")


def wire_fixture():
    fragment = '🙂\t\n\\"'
    constants = ("é", fragment, "", "é" + fragment)
    instructions = [
        text0, ("NEW_ARRAY_LITERAL", "1", "text"), ("STORE_LOCAL", "items"),
        ("LOAD_LOCAL", "items"), ("STORE_LOCAL", "alias"),
        ("PUSH_CONST", "41"), ("NEW_ARRAY_LITERAL", "1", "i64"), ("STORE_LOCAL", "neighbor"),
        ("LOAD_LOCAL", "items"), text0, ("PUSH_CONST_STR", "S1"), ("STR_CONCAT",), append_text,
        ("LOAD_LOCAL", "alias"), ("PUSH_CONST_STR", "S2"), append_text,
        empty_text_array, ("STORE_LOCAL", "other"),
    ]

    def equal(name, read, expected):
        instructions.extend((("LOAD_LOCAL", name), *read, expected, ("CMP_EQ",),
                             ("JMP_IF_NOT", "failed")))

    equal("alias", (("LEN",),), ("PUSH_CONST", "3"))
    equal("other", (("LEN",),), zero)
    equal("neighbor", (zero, ("GET_INDEX",)), ("PUSH_CONST", "41"))
    for index, constant in [(0, "S0"), (1, "S3"), (2, "S2"), (3, "S2"), (-1, "S2")]:
        equal("items", (("PUSH_CONST", str(index)), ("GET_INDEX",)), ("PUSH_CONST_STR", constant))
    instructions.extend((("PUSH_CONST", "82"), ("RET",), ("LABEL", "failed"), ("PUSH_CONST", "1"), ("RET",)))
    return binary_edition(instructions, constants, intent=intent)


def relocation_fixture(filler_cells):
    return binary_edition((
        text0, text0, ("NEW_ARRAY_LITERAL", "2", "text"), ("STORE_LOCAL", "items"),
        empty_text_array, ("STORE_LOCAL", "filler"),
        ("PUSH_CONST", str(filler_cells)), ("STORE_LOCAL", "remaining"),
        ("LABEL", "fill"), ("LOAD_LOCAL", "remaining"), zero, ("CMP_GT",), ("JMP_IF_NOT", "move"),
        ("LOAD_LOCAL", "filler"), text0, append_text,
        ("LOAD_LOCAL", "remaining"), ("PUSH_CONST", "1"), ("SUB", "i64"), ("STORE_LOCAL", "remaining"),
        ("JMP", "fill"),
        ("LABEL", "move"), ("LOAD_LOCAL", "items"), text0, append_text,
        ("LOAD_LOCAL", "items"), ("LEN",), ("RET",),
    ), ("a",), intent=intent)


def runtime_limit(args, path):
    raw = invoke(args.candidate, path, args.output, "relocation-refused-raw", ceiling=0)
    production = invoke(args.production_candidate, path, args.output, "relocation-refused-production",
                        production=True, ceiling=0)
    require(raw == production and raw["status"] == "execution_refused" and raw["error"] == "array_limit"
            and raw["result"] is None and raw["instructions"] > 0 and raw["output_hex"] == ""
            and raw["console_calls"] == raw["output_bytes"] == 0, "expected relocation capacity refusal")
    return {"raw": raw, "production": production}


def qualification(args):
    inputs = [pinned(args.sdk, interpreter_pin), pinned(args.meter, execution_fixtures["authored-meter"][1]),
              pinned(args.immutable_fixture, immutable_inputs["immutable-arrays-v3.nil"])]
    inputs.extend(base.record_tool(path) for path in (
        args.candidate, args.production_candidate, args.previous_candidate,
        args.previous_production_candidate, Path(__file__).resolve(),
    ))
    for name, digest in compiler_inputs.items():
        inputs.append(pinned(args.fixtures / name, digest))
    authored = args.fixtures / "join-parts-v3.nil"
    require(authored.read_bytes().startswith(v3_header), "authored edition is not binary v3")
    applications = {}
    for name, (_, _, digest, _) in edition_pins.items():
        path = args.bundle / f"{name}.nil"
        inputs.append(pinned(path, digest))
        applications[name] = path

    args.output.mkdir(parents=True)
    wire = args.output / "text-array-append-wire.nil"
    at_capacity = args.output / "relocation-at-capacity.nil"
    over_capacity = args.output / "relocation-over-capacity.nil"
    for path, data in ((wire, wire_fixture()), (at_capacity, relocation_fixture(1019)),
                       (over_capacity, relocation_fixture(1020))):
        path.write_bytes(data)
        inputs.append(base.record_tool(path))
    base.write_json(args.output / "inputs.json", inputs)
    outcomes = {
        "authored_v3": pure_result(args, authored, "authored", authored_result),
        "authored_text_sdk": sdk_result(args, args.fixtures / "join-parts-text.nil", "authored-text-sdk",
                                        authored_result),
        "wire_v3": pure_result(args, wire, "wire", 82),
        "relocation_at_capacity": pure_result(args, at_capacity, "relocation-at-capacity", 3),
        "relocation_over_capacity": runtime_limit(args, over_capacity),
        "declared_helper": pure_result(args, args.immutable_fixture, "declared-helper", 77),
    }
    negatives = [
        refused(args, authored, "prior-profile-authored", "manifest_unsupported", previous=True),
        refused(args, wire, "prior-profile-wire", "manifest_unsupported", previous=True),
        refused(args, args.meter, "console-ceiling", "manifest_ceiling"),
    ]
    permitted_meter = invoke(args.production_candidate, args.meter, args.output, "console-permitted",
                             production=True)
    previous_meter = invoke(args.previous_production_candidate, args.meter, args.output, "prior-console-permitted",
                            production=True)
    require(permitted_meter == previous_meter and permitted_meter["status"] == "returned"
            and permitted_meter["result"] == 7 and permitted_meter["output_hex"] == b"meter\n21\n".hex(),
            "profile 26 changed the console service")
    outcomes["console_permitted"] = permitted_meter

    empty_int_array = ("NEW_ARRAY_LITERAL", "0", "i64")
    for label, operations, error in (
        ("integer-array-append", (empty_int_array, zero, append_text), "manifest_syntax"),
        ("wrong-value", (empty_text_array, zero, append_text), "manifest_syntax"),
        ("wrong-receiver", (text0, text0, append_text), "manifest_syntax"),
        ("array-as-value", (empty_text_array, empty_text_array, append_text), "manifest_syntax"),
        ("missing-argument", (empty_text_array, append_text), "manifest_syntax"),
        ("append-result", (empty_text_array, text0, append_text, ("POP",)), "manifest_syntax"),
        ("unsupported-arity", (empty_text_array, ("CALL", "array__push", "1")), "manifest_unsupported"),
        ("dead-unsupported-arity", (
            ("JMP", "done"), empty_text_array, ("CALL", "array__push", "1"), ("LABEL", "done"),
        ), "manifest_unsupported"),
        ("indexed-write", (empty_text_array, zero, text0, ("SET_INDEX",)), "manifest_unsupported"),
        ("buffer-allocation", (zero, ("ALLOC", "i64")), "manifest_unsupported"),
    ):
        path = args.output / f"{label}.nil"
        path.write_bytes(binary_edition((*operations, zero, ("RET",)), ("text",), intent=intent))
        negatives.append(refused(args, path, label, error))
    for name, path in applications.items():
        negatives.append(refused(args, path, "antimatter-" + name, "manifest_limit"))
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "receipts.json", {"matched": outcomes, "refusals": negatives})
    summary = {
        "status": "bounded_v3_text_array_append_passed", "language_profile": 26,
        "sdk_revision": base.revision, "zero_service_v3_fixtures": 4,
        "pre_execution_boundary_refusals": len(negatives), "runtime_boundary_refusals": 1,
        "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_wire_fixture_has_distinct_alias_and_append_operands(self):
        edition = wire_fixture()
        self.assertTrue(edition.startswith(v3_header))
        self.assertEqual(edition.count(wire_string("array__push")), 2)
        self.assertEqual(edition.count(wire_string("NEW_ARRAY_LITERAL")), 3)
        self.assertEqual(edition.count(wire_string("GET_INDEX")), 6)

    def test_relocation_cases_differ_only_in_filler_size(self):
        at_capacity = relocation_fixture(1019)
        self.assertEqual(at_capacity.count(wire_string("1019")), 1)
        self.assertEqual(at_capacity.replace(wire_string("1019"), wire_string("1020")),
                         relocation_fixture(1020))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    paths = ("candidate", "production-candidate", "previous-candidate", "previous-production-candidate",
             "fixtures", "immutable-fixture", "meter", "sdk", "bundle", "output")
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
        print(f"Binary NIL v3 text-array append qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
