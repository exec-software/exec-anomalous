#!/usr/bin/env python3
"""Qualify bounded byte-preserving substring in binary NIL v3."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v3_execution_proof import v3_header
from program_binary_v3_integer_text_proof import (
    binary_edition, interpreter_pin, pure_result, refused, sdk_result, wire_string,
)
from program_binary_v3_proof import edition_pins, pinned
from program_binary_v3_text_bytes_proof import byte_at, length
from program_binary_v5_proof import base, invoke, require

intent = "Check SSE substring byte boundaries and text storage"
compiler_inputs = {
    "sse-fragments.matrix": "158effcb43f00fc33b54909081dc0e663f76d7d3152ab38f477923836b0a74d0",
    "text-helpers.ny": "6c6cf70f29945fbd27565252e32a17c2654bc45e428d83d818c21b5d4181761d",
    "sse-fragments-v3.nil": "ecb55f4c8be573dd9fddd65ccf39b0a58ff03ed5117007c0ce3129ff793fe26c",
    "sse-fragments-text.nil": "b4d60aa855532ecaf3caeed71a1ab9c6553a193d63d2c75560846ca34148411d",
}
substring = ("CALL", "String__substr", "3")
minimum = -(1 << 63)
maximum = (1 << 63) - 1
text0 = ("PUSH_CONST_STR", "S0")
empty = ("PUSH_CONST_STR", "S1")


def integer(value):
    return ("PUSH_CONST", str(value))


def sliced(value, start, count):
    return (value, integer(start), integer(count), substring)


def edition(instructions, constants=()):
    return binary_edition(instructions, constants, intent=intent)


def wire_fixture():
    instructions = []

    def check(operations, expected, *, unequal=False):
        instructions.extend((*operations, expected, ("CMP_EQ",),
                             ("JMP_IF" if unequal else "JMP_IF_NOT", "failed")))

    for start, count, result in (
        (minimum, 2, "S2"), (-1, 2, "S2"), (2, maximum, "S3"), (0, maximum, "S0"),
        (2, minimum, "S1"), (2, -1, "S1"), (2, 0, "S1"),
        (6, maximum, "S1"), (maximum, maximum, "S1"),
    ):
        check(sliced(text0, start, count), ("PUSH_CONST_STR", result))
    check(sliced(empty, 0, maximum), empty)
    check(sliced(("PUSH_CONST_STR", "S4"), 1, 4), ("PUSH_CONST_STR", "S5"))
    instructions.extend((
        *sliced(text0, 0, 1), ("STORE_LOCAL", "first"),
        *sliced(text0, 1, 3), ("STORE_LOCAL", "middle"),
        *sliced(text0, 4, 2), ("STORE_LOCAL", "last"),
    ))
    first = ("LOAD_LOCAL", "first")
    middle = ("LOAD_LOCAL", "middle")
    last = ("LOAD_LOCAL", "last")
    check((first, length), integer(1))
    check((middle, length), integer(3))
    check((last, length), integer(2))
    check((first, integer(0), byte_at), integer(195))
    check((middle, integer(0), byte_at), integer(169))
    check((last, integer(0), byte_at), integer(153))
    check((last, integer(2), byte_at), integer(-1))
    check((middle,), empty, unequal=True)
    check((empty,), middle, unequal=True)
    check(sliced(middle, 0, maximum), middle)
    check((*sliced(middle, 2, 1), integer(0), byte_at), integer(159))
    check((first, middle, ("STR_CONCAT",), last, ("STR_CONCAT",)), text0)
    instructions.extend((integer(86), ("RET",), ("LABEL", "failed"), integer(1), ("RET",)))
    escapes = '\t\n\\"'
    return edition(instructions, ("é🙂", "", "é", "🙂", "a" + escapes, escapes))


def storage_fixture(extra_literal):
    literal = sliced(text0, 0, 1024)
    instructions = [*literal, ("STORE_LOCAL", "retained")]
    instructions.extend((*literal, ("POP",)) * 63)
    if extra_literal:
        instructions.extend((*sliced(text0, 0, 1), ("POP",)))
    instructions.extend((*sliced(("LOAD_LOCAL", "retained"), 1023, maximum), length, ("RET",)))
    return edition(instructions, ("r" * 1024,))


def console_fixture(rejoin):
    instructions = list(sliced(text0, 0, 1))
    if rejoin:
        instructions.extend((*sliced(text0, 1, 1), ("STR_CONCAT",)))
    instructions.extend((("CONSOLE_WRITELN",), integer(7), ("RET",)))
    return edition(instructions, ("é",))


def run_case(args, path, label, *, ceiling=0):
    raw = invoke(args.candidate, path, args.output, label + "-raw", ceiling=ceiling)
    prod = invoke(args.production_candidate, path, args.output, label + "-production",
                  production=True, ceiling=ceiling)
    require(raw == prod, f"execution receipts differ for {label}")
    return raw


def fault(args, path, label, error, *, ceiling=0):
    receipt = run_case(args, path, label, ceiling=ceiling)
    require(receipt["status"] == "execution_refused" and receipt["error"] == error
            and receipt["result"] is None and receipt["instructions"] > 0 and receipt["output_hex"] == ""
            and receipt["console_calls"] == receipt["output_bytes"] == 0, f"expected runtime {error} for {label}")
    return receipt


def qualification(args):
    inputs = [pinned(args.sdk, interpreter_pin)]
    inputs.extend(base.record_tool(path) for path in (
        args.candidate, args.production_candidate, args.previous_candidate,
        args.previous_production_candidate, Path(__file__).resolve(),
    ))
    for name, digest in compiler_inputs.items():
        inputs.append(pinned(args.fixtures / name, digest))
    authored = args.fixtures / "sse-fragments-v3.nil"
    require(authored.read_bytes().startswith(v3_header), "authored edition is not binary v3")
    applications = {}
    for name, (_, _, digest, _) in edition_pins.items():
        path = args.bundle / f"{name}.nil"
        inputs.append(pinned(path, digest))
        applications[name] = path
    args.output.mkdir(parents=True)

    def write_fixture(name, content):
        path = args.output / (name + ".nil")
        path.write_bytes(content)
        inputs.append(base.record_tool(path))
        return path

    wire = write_fixture("substring-wire", wire_fixture())
    at_capacity = write_fixture("text-at-capacity", storage_fixture(False))
    over_capacity = write_fixture("text-over-capacity", storage_fixture(True))
    invalid_console = write_fixture("invalid-console", console_fixture(False))
    valid_console = write_fixture("rejoined-console", console_fixture(True))
    outcomes = {
        "authored_v3": pure_result(args, authored, "authored", 84),
        "authored_text_sdk": sdk_result(args, args.fixtures / "sse-fragments-text.nil", "authored-text-sdk", 84),
        "wire_v3": pure_result(args, wire, "wire", 86),
        "text_at_capacity": pure_result(args, at_capacity, "text-at-capacity", 1),
    }
    faults = {
        "text_over_capacity": fault(args, over_capacity, "text-over-capacity", "text_limit"),
        "partial_console_text": fault(args, invalid_console, "partial-console", "output_policy", ceiling=1),
    }
    receipt = run_case(args, valid_console, "rejoined-console", ceiling=1)
    require(receipt["status"] == "returned" and receipt["result"] == 7
            and receipt["output_hex"] == "é\n".encode().hex() and receipt["console_calls"] == 1
            and receipt["output_bytes"] == 3, "valid rejoined console text did not publish")
    outcomes["console_rejoined_text"] = receipt
    negatives = [
        refused(args, authored, "prior-profile-authored", "manifest_unsupported", previous=True),
        refused(args, wire, "prior-profile-wire", "manifest_unsupported", previous=True),
        refused(args, valid_console, "console-ceiling", "manifest_ceiling"),
    ]
    for name, operations, error in (
        ("integer-text-operand", (integer(0), integer(0), integer(1), substring), "manifest_syntax"),
        ("text-start-operand", (text0, text0, integer(1), substring), "manifest_syntax"),
        ("bool-length-operand", (text0, integer(0), integer(1), ("CAST", "bool"), substring), "manifest_syntax"),
        ("too-few-operands", (text0, integer(0), substring), "manifest_syntax"),
        ("wrong-arity", (text0, integer(0), ("CALL", "String__substr", "2")), "manifest_unsupported"),
        ("different-name", (text0, integer(0), integer(1), ("CALL", "String__substring", "3")),
         "manifest_unsupported"),
        ("dead-wrong-arity", (
            ("JMP", "done"), ("CALL", "String__substr", "4"), ("LABEL", "done"), text0,
        ), "manifest_unsupported"),
    ):
        path = write_fixture(name, edition((*operations, ("POP",), integer(0), ("RET",)), ("é",)))
        negatives.append(refused(args, path, name, error))
    for name, path in applications.items():
        negatives.append(refused(args, path, "antimatter-" + name, "manifest_limit"))
    base.write_json(args.output / "inputs.json", inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "receipts.json", {"matched": outcomes, "refusals": negatives, "faults": faults})
    summary = {
        "status": "bounded_v3_byte_substring_passed", "language_profile": 28,
        "sdk_revision": base.revision, "zero_service_v3_fixtures": 3, "native_execution": False,
        "pre_execution_boundary_refusals": len(negatives), "runtime_boundary_refusals": len(faults),
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_wire_fixture_distinguishes_normalization_and_partial_bytes(self):
        data = wire_fixture()
        self.assertTrue(data.startswith(v3_header))
        self.assertEqual(data.count(wire_string("String__substr")), 16)
        self.assertIn(wire_string(str(minimum)), data)
        self.assertIn(wire_string(str(maximum)), data)

    def test_storage_boundary_adds_one_literal_byte(self):
        self.assertEqual(storage_fixture(False).count(wire_string("String__substr")), 65)
        self.assertEqual(storage_fixture(True).count(wire_string("String__substr")), 66)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    paths = ("candidate", "production-candidate", "previous-candidate", "previous-production-candidate",
             "fixtures", "sdk", "bundle", "output")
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
        print(f"Binary NIL v3 byte substring qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
