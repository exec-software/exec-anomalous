#!/usr/bin/env python3
"""Qualify immutable i64 and text arrays in bounded binary NIL v3."""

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

minimum = -(1 << 63)
maximum = (1 << 63) - 1
intent = "Check immutable integer and text array reads"
authored_result = 77
compiler_inputs = {
    "immutable-arrays.ny": "2b72d6d076572b732d2bd3c82c5433a984dc6536c434566b2a5a08bc50b097bf",
    "immutable-arrays-v3.nil": "6bca5ee3faf075b75dacc95e89311bafa088ee70caae8c0ec48b2d9479105e91",
    "immutable-arrays-text.nil": "d18071e67e7f312c01358044ed2c862216cfcc20daa1d2dee0cc43bfd08cb77f",
}


def wire_fixture():
    constants = ('a\t\n\\"', "é", "🙂", "", "é🙂")
    instructions = [
        ("PUSH_CONST", str(minimum)), ("PUSH_CONST", "41"), ("PUSH_CONST", str(maximum)),
        ("NEW_ARRAY_LITERAL", "3", "i64"), ("STORE_LOCAL", "numbers"),
        ("PUSH_CONST_STR", "S0"), ("PUSH_CONST_STR", "S1"), ("PUSH_CONST_STR", "S2"),
        ("STR_CONCAT",), ("PUSH_CONST_STR", "S3"),
        ("NEW_ARRAY_LITERAL", "3", "text"), ("STORE_LOCAL", "texts"),
        ("LOAD_LOCAL", "texts"), ("STORE_LOCAL", "alias"),
        ("NEW_ARRAY_LITERAL", "0", "i64"), ("STORE_LOCAL", "empty_numbers"),
        ("NEW_ARRAY_LITERAL", "0", "text"), ("STORE_LOCAL", "empty_texts"),
    ]

    def check(name, operations, expected):
        instructions.extend((
            ("LOAD_LOCAL", name), *operations, expected, ("CMP_EQ",), ("JMP_IF_NOT", "failed"),
        ))

    for name, size in [("numbers", 3), ("alias", 3), ("empty_numbers", 0), ("empty_texts", 0)]:
        check(name, (("LEN",),), ("PUSH_CONST", str(size)))
    for index, expected in [
        (0, minimum), (1, 41), (2, maximum), (-1, 0), (minimum, 0), (3, 0), (maximum, 0),
    ]:
        check("numbers", (("PUSH_CONST", str(index)), ("GET_INDEX",)), ("PUSH_CONST", str(expected)))
    for index, expected in [(0, "S0"), (1, "S4"), (2, "S3"), (-1, "S3"), (3, "S3"), (maximum, "S3")]:
        check("alias", (("PUSH_CONST", str(index)), ("GET_INDEX",)), ("PUSH_CONST_STR", expected))
    check("empty_numbers", (("PUSH_CONST", "0"), ("GET_INDEX",)), ("PUSH_CONST", "0"))
    check("empty_texts", (("PUSH_CONST", "0"), ("GET_INDEX",)), ("PUSH_CONST_STR", "S3"))
    instructions.extend((
        ("PUSH_CONST", "78"), ("RET",), ("LABEL", "failed"), ("PUSH_CONST", "1"), ("RET",),
    ))
    return binary_edition(instructions, constants, intent=intent)


def array_limit(args):
    path = args.output / "descriptor-limit.nil"
    instructions = (("NEW_ARRAY_LITERAL", "0", "i64"), ("POP",)) * 129 + (("PUSH_CONST", "0"), ("RET",))
    path.write_bytes(binary_edition(instructions, intent=intent))
    raw = invoke(args.candidate, path, args.output, "descriptor-limit-raw", ceiling=0)
    production = invoke(args.production_candidate, path, args.output, "descriptor-limit-production",
                        production=True, ceiling=0)
    require(raw == production and raw["status"] == "execution_refused" and raw["error"] == "array_limit"
            and raw["result"] is None and raw["console_calls"] == raw["output_bytes"] == 0
            and raw["output_hex"] == "", "expected bounded descriptor exhaustion")
    return {"raw": raw, "production": production}


def qualification(args):
    inputs = [pinned(args.sdk, interpreter_pin)]
    inputs.extend(base.record_tool(path) for path in (
        args.candidate, args.production_candidate, args.previous_candidate,
        args.previous_production_candidate, Path(__file__).resolve(),
    ))
    for name, digest in compiler_inputs.items():
        inputs.append(pinned(args.fixtures / name, digest))
    authored = args.fixtures / "immutable-arrays-v3.nil"
    require(authored.read_bytes().startswith(v3_header), "authored edition is not binary v3")
    meter = args.meter
    inputs.append(pinned(meter, previous_fixtures["authored-meter"][1]))
    applications = {}
    for name, (_, _, digest, _) in edition_pins.items():
        path = args.bundle / f"{name}.nil"
        inputs.append(pinned(path, digest))
        applications[name] = path

    args.output.mkdir(parents=True)
    wire = args.output / "immutable-arrays-wire.nil"
    wire.write_bytes(wire_fixture())
    inputs.append(base.record_tool(wire))
    base.write_json(args.output / "inputs.json", inputs)
    outcomes = {
        "authored_v3": pure_result(args, authored, "authored", authored_result),
        "authored_text_sdk": sdk_result(args, args.fixtures / "immutable-arrays-text.nil",
                                        "authored-text-sdk", authored_result),
        "wire_v3": pure_result(args, wire, "wire", 78),
    }
    negatives = [
        refused(args, authored, "prior-profile-authored", "manifest_syntax", previous=True),
        refused(args, wire, "prior-profile-wire", "manifest_unsupported", previous=True),
        refused(args, meter, "console-ceiling", "manifest_ceiling"),
    ]
    permitted_meter = invoke(args.production_candidate, meter, args.output, "console-permitted", production=True)
    previous_meter = invoke(args.previous_production_candidate, meter, args.output, "prior-console-permitted",
                            production=True)
    require(permitted_meter == previous_meter and permitted_meter["status"] == "returned"
            and permitted_meter["result"] == 7 and permitted_meter["output_hex"] == b"meter\n21\n".hex(),
            "profile 25 changed the console service")
    outcomes["console_permitted"] = permitted_meter

    text = ("PUSH_CONST_STR", "S0")
    integer = ("PUSH_CONST", "0")
    array = ("NEW_ARRAY_LITERAL", "0", "i64")
    for label, operations, error in (
        ("wrong-i32-storage", (("NEW_ARRAY_LITERAL", "0", "i32"),), "manifest_unsupported"),
        ("wrong-byte-storage", (("NEW_ARRAY_LITERAL", "0", "u8"),), "manifest_unsupported"),
        ("oversize-literal", (("NEW_ARRAY_LITERAL", "257", "i64"),), "manifest_limit"),
        ("negative-literal-count", (("NEW_ARRAY_LITERAL", "-1", "i64"),), "manifest_syntax"),
        ("missing-element-kind", (("NEW_ARRAY_LITERAL", "0"),), "manifest_syntax"),
        ("wrong-element-kind", (text, ("NEW_ARRAY_LITERAL", "1", "i64")), "manifest_syntax"),
        ("nested-array-element", (array, ("NEW_ARRAY_LITERAL", "1", "i64")), "manifest_syntax"),
        ("length-of-scalar", (text, ("LEN",)), "manifest_syntax"),
        ("wrong-index-kind", (array, text, ("GET_INDEX",)), "manifest_syntax"),
        ("index-on-scalar", (integer, integer, ("GET_INDEX",)), "manifest_syntax"),
        ("indexed-write", (array, integer, integer, ("SET_INDEX",)), "manifest_unsupported"),
        ("undeclared-array-push", (array, integer, ("CALL", "array__push", "2")), "manifest_unsupported"),
        ("unreachable-array-push", (
            ("JMP", "done"), array, integer, ("CALL", "array__push", "2"), ("LABEL", "done"), integer,
        ), "manifest_unsupported"),
    ):
        path = args.output / f"{label}.nil"
        path.write_bytes(binary_edition((*operations, ("POP",), integer, ("RET",)), ("text",), intent=intent))
        negatives.append(refused(args, path, label, error))
    for name, path in applications.items():
        negatives.append(refused(args, path, "antimatter-" + name, "manifest_limit"))
    outcomes["descriptor_limit"] = array_limit(args)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "receipts.json", {"matched": outcomes, "refusals": negatives})
    summary = {
        "status": "bounded_v3_immutable_arrays_passed", "language_profile": 25,
        "sdk_revision": base.revision, "zero_service_v3_fixtures": 2,
        "pre_execution_boundary_refusals": len(negatives), "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_wire_fixture_covers_types_and_signed_indexes(self):
        edition = wire_fixture()
        self.assertTrue(edition.startswith(v3_header))
        self.assertEqual(edition.count(wire_string("NEW_ARRAY_LITERAL")), 4)
        self.assertEqual(edition.count(wire_string("LEN")), 4)
        self.assertEqual(edition.count(wire_string("GET_INDEX")), 15)
        self.assertIn(wire_string(str(minimum)), edition)
        self.assertIn(wire_string(str(maximum)), edition)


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
        print(f"Binary NIL v3 immutable array qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
