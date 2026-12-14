#!/usr/bin/env python3
"""Qualify the retained Antimatter SSE predicates in binary NIL v3."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v3_execution_proof import v3_header
from program_binary_v3_integer_text_proof import (
    binary_edition, interpreter_pin, pure_result, refused, sdk_result,
)
from program_binary_v3_proof import edition_pins, pinned
from program_binary_v3_text_from_byte_proof import from_byte, integer
from program_binary_v5_proof import base, invoke, require

intent = "Check the typed text comparisons and branch conditions used in SSE"
compiler_inputs = {
    "sse-event.matrix": "99facc3c01a0b9e51c73c6db9fc7ba89ac189339a4136bb72ff76724d4b8c85e",
    "stream-edges.matrix": "ceb1f13665eccaf9c5a7a71d6522dd43cd3a1f2b57d8c489eb0c42ab399a5975",
    "stream-edges-v3.nil": "4489cfd67e0f61222ac603fbe7baff5c5e7d5073a5499c64f297e38556f496d2",
    "stream-edges-text.nil": "d989ba1b208a8fb06779046ade71820fddc4860326e0760952e2587c51ce3098",
    "reference-verification.json": "a7198e703d00195b29c8bf66ba52287069e882f4873256ed01cc02746c518553",
}
compare_ne = ("CMP_NE",)
compare_eq = ("CMP_EQ",)
concat = ("STR_CONCAT",)
return_value = ("RET",)
cast_bool = ("CAST", "bool")
zero = integer(0)
one = integer(1)
temp = "$ny.temp.logical_and.0"
failed = ("JMP_IF_NOT", "failed")
constants = ("", "é", "é", "ê", "e\u0301", "ca", "fé", "café")


def literal(index):
    return ("PUSH_CONST_STR", f"S{index}")


def fixture(operations):
    return binary_edition(operations, constants, intent=intent)


def finish(result):
    return (integer(result), return_value, ("LABEL", "failed"), one, return_value)


def expect_ne(left, right, truth):
    return (*left, *right, compare_ne, integer(truth), compare_eq, failed)


def text_wire():
    cases = (
        ((literal(1),), (literal(2),), 0),
        ((literal(1),), (literal(3),), 1),
        ((literal(0),), (literal(1),), 1),
        ((literal(1),), (literal(4),), 1),
        ((literal(5), literal(6), concat), (literal(7),), 0),
        ((literal(7),), (literal(5), literal(1), concat), 1),
        ((zero, from_byte), (literal(0),), 1),
        ((integer(255), from_byte), (integer(255), from_byte), 0),
        ((integer(255), from_byte), (integer(254), from_byte), 1),
    )
    instructions = [op for left, right, truth in cases for op in expect_ne(left, right, truth)]
    return fixture((*instructions, *finish(94)))


def mixed_local(selector, boolean, *, name=temp, label="mixed", fallback=zero):
    return (
        integer(selector), ("JMP_IF_NOT", f"{label}_false"),
        integer(boolean), cast_bool, ("STORE_LOCAL", name), ("JMP", f"{label}_join"),
        ("LABEL", f"{label}_false"), fallback, ("STORE_LOCAL", name),
        ("LABEL", f"{label}_join"), ("LOAD_LOCAL", name),
    )


def branch_wire():
    instructions = []
    for index, (selector, boolean, expected) in enumerate(((1, 1, 1), (1, 0, 0), (0, 1, 0))):
        label = f"case_{index}"
        instructions.extend(mixed_local(selector, boolean, name=f"$ny.temp.logical_and.{index}", label=label))
        instructions.extend((
            ("JMP_IF_NOT", f"{label}_off"), one, ("JMP", f"{label}_exit"),
            ("LABEL", f"{label}_off"), zero, ("LABEL", f"{label}_exit"),
            integer(expected), compare_eq, failed,
        ))
    return fixture((*instructions, *finish(95)))


def prior_control():
    return fixture((
        *expect_ne((integer(-1),), (one,), 1),
        *expect_ne((one,), (one,), 0),
        literal(1), literal(2), compare_eq, failed,
        *mixed_local(1, 1), cast_bool, ("JMP_IF_NOT", "failed"), *finish(96),
    ))


def invalid_wires():
    branch = ("JMP_IF_NOT", "failed")
    mixed = mixed_local(1, 1)
    return {
        "text-integer-ne": (literal(1), zero, compare_ne, ("POP",)),
        "integer-text-ne": (zero, literal(1), compare_ne, ("POP",)),
        "text-ordered": (literal(1), literal(3), ("CMP_LT",), ("POP",)),
        "bool-integer-ne": (one, cast_bool, one, compare_ne, ("POP",)),
        "plain-mixed-local": (*mixed_local(1, 1, name="ordinary"), branch),
        "mixed-other-temp": (*mixed_local(1, 1, name="$ny.temp.logical_or.0"), branch),
        "mixed-noncanonical-temp": (*mixed_local(1, 1, name="$ny.temp.logical_and.01"), branch),
        "mixed-local-wrong-polarity": (*mixed, ("JMP_IF", "failed")),
        "mixed-local-gap": (*mixed, ("NOP",), branch),
        "mixed-local-label-between-load-and-branch": (*mixed, ("LABEL", "branch_target"), branch),
        "mixed-local-return": (*mixed, return_value),
        "mixed-local-not": (*mixed, ("NOT",), branch),
        "mixed-local-text": (*mixed_local(1, 1, fallback=literal(1)), branch),
        "mixed-local-undefined-edge": (
            one, ("JMP_IF_NOT", "mixed_join"), *mixed, branch,
        ),
    }


def qualification(args):
    inputs = [pinned(args.sdk, interpreter_pin)]
    inputs.extend(base.record_tool(path) for path in (
        args.candidate, args.production_candidate, args.previous_candidate, args.previous_production_candidate,
        Path(__file__).resolve(),
    ))
    for name, digest in compiler_inputs.items():
        inputs.append(pinned(args.fixtures / name, digest))
    authored = args.fixtures / "stream-edges-v3.nil"
    require(authored.read_bytes().startswith(v3_header), "authored edition is not binary v3")
    applications = {}
    for name, (_, _, digest, _) in edition_pins.items():
        path = args.bundle / f"{name}.nil"
        inputs.append(pinned(path, digest))
        applications[name] = path
    args.output.mkdir(parents=True)

    def write(name, data):
        path = args.output / (name + ".nil")
        path.write_bytes(data)
        inputs.append(base.record_tool(path))
        return path

    text = write("text-ne", text_wire())
    branch = write("mixed-branch", branch_wire())
    control = write("prior-control", prior_control())
    matched = {
        "authored_v3": pure_result(args, authored, "authored", 93),
        "authored_text_sdk": sdk_result(args, args.fixtures / "stream-edges-text.nil", "authored-text-sdk", 93),
        "text_wire_v3": pure_result(args, text, "text-ne", 94),
        "branch_wire_v3": pure_result(args, branch, "mixed-branch", 95),
        "prior_control": pure_result(args, control, "prior-control", 96),
    }
    for tool, production in ((args.previous_candidate, False), (args.previous_production_candidate, True)):
        label = "prior-control-33-production" if production else "prior-control-33-raw"
        receipt = invoke(tool, control, args.output, label, production=production, ceiling=0)
        require(receipt == matched["prior_control"]["raw"], "profile 34 changed the prior control")
    negatives = [
        refused(args, path, "prior-profile-" + label, "manifest_syntax", previous=True)
        for label, path in (("authored", authored), ("text-ne", text), ("mixed-branch", branch))
    ]
    for label, operations in invalid_wires().items():
        path = write(label, fixture((*operations, *finish(0))))
        negatives.append(refused(args, path, label, "manifest_syntax"))
    for name, path in applications.items():
        negatives.append(refused(args, path, "antimatter-" + name, "manifest_limit"))

    base.write_json(args.output / "inputs.json", inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "receipts.json", {"matched": matched, "refusals": negatives})
    summary = {
        "status": "bounded_v3_accept_stream_conditions_passed", "language_profile": 34,
        "sdk_revision": base.revision, "zero_service_v3_return_fixtures": 4,
        "pre_execution_boundary_refusals": len(negatives), "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_independent_wires_carry_the_new_forms(self):
        text = text_wire()
        branch = branch_wire()
        self.assertTrue(text.startswith(v3_header))
        self.assertTrue(branch.startswith(v3_header))
        self.assertEqual(text.count(b"CMP_NE"), 9)
        self.assertNotIn(b"CMP_NE", branch)
        self.assertIn(temp.encode(), branch)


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
        print(f"Binary NIL v3 accept-stream condition qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
