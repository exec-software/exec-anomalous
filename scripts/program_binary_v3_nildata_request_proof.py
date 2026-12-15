#!/usr/bin/env python3
"""Qualify the retained bounded NILData request in binary NIL v3."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v3_byte_substring_proof import fault
from program_binary_v3_execution_proof import v3_header
from program_binary_v3_integer_text_proof import (
    binary_edition, interpreter_pin, pure_result, refused, sdk_result,
)
from program_binary_v3_proof import edition_pins, pinned
from program_binary_v3_text_from_byte_proof import from_byte, integer
from program_binary_v5_proof import base, invoke, require

intent = "Check bounded NILData JSON requests and replies"
compiler_inputs = {
    "nildata-request.ny": "b94384d6fe5bec09559cf3af84eb8e6031d7f6fb3d9d4617f15e305cc3eb70fc",
    "nildata-request-v3.nil": "de428ef89ceec8cecf269a66984cda4231803d21947dd4076a41356db789eddf",
    "nildata-request-text.nil": "cc74ead3eaf7d82dd2d410431a2ee290a48b9c0c839da49f7d7f62260f8f2a81",
    "decode-chat-packet-v3.nil": "26a47da54384b6a354afb5aec0131f34c7e28853bcf620c119235ed18bfe7176",
    "previous-verification.json": "46de3b9e3e7c752047024efb4969b51b1e7cf9e980ccdb55f2cd8051334d23d0",
    "diagnostic/check-replies-v3.nil": "fa7249af402d7d23645f2c925575b06a8d510950afeae7fac1830a90e06d0cef",
    "diagnostic/check-replies-text.nil": "71d3afefbabc2bfce34232b5f81ff03f4f73df2750bf11f147b54c74bb3459ff",
    "diagnostic/operation-matrix.json": "d563ec781ae182e9964d75436cdd2a1ddecd0d012c0cfbd645f9df5a58d233be",
    "diagnostic/reference-verification.json": "4245a577d1e00c82c5750d8121f679ae95aea226836b9292f2d7b318f8d9ce3f",
    "accept-packet-control-v3.nil": "07b995c3ef2c5dcb45fdef4e4a0cff80c66abb9eafc5616cfef0b7ebbc382bd3",
}
request = ("INTEROP_CALL", "intrinsic", "nildata.request", "4", "array<text>")
zero = integer(0)
one = integer(1)
ret = ("RET",)
pop = ("POP",)
finish = (zero, ret)
load_reply = ("LOAD_LOCAL", "reply")
get_index = ("GET_INDEX",)
failed = ("JMP_IF_NOT", "failed")
equal = ("CMP_EQ",)


def literal(index):
    return ("PUSH_CONST_STR", f"S{index}")


def fixture(operations, constants=()):
    return binary_edition(operations, constants, intent=intent)


def check_reply(expected_error, expected_value):
    return (
        ("STORE_LOCAL", "reply"), load_reply, ("LEN",), integer(2), equal, failed,
        load_reply, zero, get_index, expected_error, equal, failed,
        load_reply, one, get_index, expected_value, equal, failed,
    )


def wire_fixture():
    cases = (
        ("from_json", r'{ "z": -0, "a": [1.50,1e+02,"\ud83d\ude42"] }', "", 0, "",
         '{"a":[1.50,1e+02,"🙂"],"z":-0}'),
        ("kind", "1e+02", "", 0, "", "decimal"),
        ("get", "{}", "a\n\"é", 0, r'missing object member "a\u000a\"é"', ""),
        ("at", '[null,"café"]', "", -1, "array index out of range", ""),
        ("text", r'"caf\u00e9\n"', "", 0, "", "café\n"),
        ("from_json", r'{"k":1,"\u006b":2}', "", 0, "duplicate JSON field: k at JSON byte 17", ""),
        ("from_json", r'{"a\u0000z":1,"a\u0000z":2}', "", 0, "duplicate JSON field: a", ""),
    )
    ids = {"": 0}

    def add(text):
        return literal(ids.setdefault(text, len(ids)))

    instructions = []
    for op, source, argument, index, error, response in cases:
        instructions.extend((add(op), add(source), add(argument), integer(index), request))
        instructions.extend(check_reply(add(error), add(response)))
    for octet, error in (
        (0, "runtime input contains raw NUL; encode it as a JSON Unicode escape"),
        (255, "JSON requires valid UTF-8"),
    ):
        instructions.extend((add("from_json"), integer(octet), from_byte, add(""), zero, request))
        instructions.extend(check_reply(add(error), add("")))
    instructions.extend((integer(101), ret, ("LABEL", "failed"), one, ret))
    return fixture(instructions, tuple(ids))


def request_fixture(op, source, count=1):
    call = (literal(0), literal(1), literal(2), zero, request, pop)
    if count == 1:
        instructions = (*call, *finish)
    else:
        instructions = (
            integer(count), ("STORE_LOCAL", "remaining"), ("LABEL", "again"), *call,
            ("LOAD_LOCAL", "remaining"), one, ("SUB", "i64"), ("STORE_LOCAL", "remaining"),
            ("LOAD_LOCAL", "remaining"), ("JMP_IF", "again"), *finish,
        )
    return fixture(instructions, (op, source, ""))


def invalid_fixtures():
    inputs = (literal(0), literal(1), literal(2), zero)
    for label, before, operation, error in (
        ("wrong-provider", inputs, ("INTEROP_CALL", "runtime", "nildata.request", "4", "array<text>"),
         "manifest_unsupported"),
        ("wrong-name", inputs, ("INTEROP_CALL", "intrinsic", "nildata.lookup", "4", "array<text>"),
         "manifest_unsupported"),
        ("wrong-wire-arity", inputs, ("INTEROP_CALL", "intrinsic", "nildata.request", "3", "array<text>"),
         "manifest_unsupported"),
        ("wrong-wire-result", inputs, ("INTEROP_CALL", "intrinsic", "nildata.request", "4", "text"),
         "manifest_unsupported"),
        ("extra-wire-type", inputs, (*request, "i64"), "manifest_unsupported"),
        ("wrong-index-type", (*inputs[:3], literal(2)), request, "manifest_syntax"),
        ("wrong-source-type", (literal(0), zero, literal(2), zero), request, "manifest_syntax"),
        ("missing-argument", (literal(0), literal(1), zero), request, "manifest_syntax"),
    ):
        yield label, fixture((*before, operation, pop, *finish), ("kind", "null", "")), error


def qualification(args):
    inputs = [pinned(args.sdk, interpreter_pin)]
    inputs.extend(base.record_tool(path) for path in (
        args.candidate, args.production_candidate, args.previous_candidate, args.previous_production_candidate,
        Path(__file__).resolve(),
    ))
    for name, digest in compiler_inputs.items():
        inputs.append(pinned(args.fixtures / name, digest))
    applications = {}
    for name, (_, _, digest, _) in edition_pins.items():
        path = args.bundle / f"{name}.nil"
        inputs.append(pinned(path, digest))
        applications[name] = path
    authored = args.fixtures / "nildata-request-v3.nil"
    matrix = args.fixtures / "diagnostic/check-replies-v3.nil"
    decoder = args.fixtures / "decode-chat-packet-v3.nil"
    control = args.fixtures / "accept-packet-control-v3.nil"
    require(authored.read_bytes().startswith(v3_header), "authored edition is not binary v3")
    args.output.mkdir(parents=True)

    def write(name, data):
        path = args.output / (name + ".nil")
        path.write_bytes(data)
        inputs.append(base.record_tool(path))
        return path

    wire = write("nildata-request-wire", wire_fixture())
    results = {
        "authored_v3": pure_result(args, authored, "authored", 99),
        "authored_text_sdk": sdk_result(args, args.fixtures / "nildata-request-text.nil", "authored-text-sdk", 99),
        "matrix_v3": pure_result(args, matrix, "matrix", 100),
        "matrix_text_sdk": sdk_result(args, args.fixtures / "diagnostic/check-replies-text.nil", "matrix-text-sdk", 100),
        "wire_v3": pure_result(args, wire, "wire", 101),
        "prior_packet_control": pure_result(args, control, "packet-control", 98),
    }
    for tool, production in ((args.previous_candidate, False), (args.previous_production_candidate, True)):
        label = "prior-packet-36-production" if production else "prior-packet-36-raw"
        receipt = invoke(tool, control, args.output, label, production=production, ceiling=0)
        require(receipt == results["prior_packet_control"]["raw"], "profile 37 changed the packet control")
    negatives = [
        refused(args, authored, "prior-profile-authored", "manifest_unsupported", previous=True),
        refused(args, wire, "prior-profile-wire", "manifest_unsupported", previous=True),
        refused(args, decoder, "decoder-choice-bound", "manifest_limit"),
    ]
    for label, data, error in invalid_fixtures():
        negatives.append(refused(args, write(label, data), label, error))
    for name, path in applications.items():
        negatives.append(refused(args, path, "antimatter-" + name, "manifest_limit"))

    faults = {}
    for label, data, error in (
        ("unqualified-operation", request_fixture("dump", "{}"), "nildata_operation"),
        ("node-exhaustion", request_fixture("kind", "[" + ",".join("0" for _ in range(1024)) + "]"),
         "nildata_limit"),
        ("work-exhaustion", request_fixture("kind", '"' + "x" * 16384 + '"', count=128), "nildata_limit"),
        ("array-exhaustion", request_fixture("kind", "null", count=129), "array_limit"),
    ):
        faults[label] = fault(args, write(label, data), label, error)
    base.write_json(args.output / "inputs.json", inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "receipts.json", {"matched": results, "refusals": negatives, "faults": faults})
    summary = {
        "status": "bounded_v3_nildata_request_passed", "language_profile": 37,
        "sdk_revision": base.revision, "zero_service_v3_return_fixtures": 4,
        "pre_execution_boundary_refusals": len(negatives), "runtime_boundary_refusals": len(faults),
        "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_wire_has_the_exact_abi_and_preserves_text_escapes(self):
        wire = wire_fixture()
        self.assertTrue(wire.startswith(v3_header))
        self.assertIn(b"nildata.request", wire)
        self.assertIn(b"array<text>", wire)
        self.assertIn(br"\u006b", wire)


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
        print(f"Binary NIL v3 NILData qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
