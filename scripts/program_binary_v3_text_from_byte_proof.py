#!/usr/bin/env python3
"""Qualify NIL v3 text construction from a single byte."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v3_byte_substring_proof import maximum, minimum, sliced
from program_binary_v3_execution_proof import v3_header
from program_binary_v3_integer_text_proof import binary_edition, interpreter_pin, pure_result, refused, sdk_result
from program_binary_v3_proof import edition_pins, pinned
from program_binary_v3_text_bytes_proof import byte_at, length
from program_binary_v5_proof import base, invoke, require

intent = "Check all binary text bytes, BOM and console policy"
compiler_inputs = {
    "sse-byte-text.matrix": "9d0032832ca413fd279997c20e3d65c4c5bf240a5650003294d35499fa8d7ec6",
    "text-helpers.ny": "e1d879b488175d7d82dc4f1de10e07f41b5dec57425e5078abd54c07b2d2a3e5",
    "sse-byte-text-v3.nil": "6e14414ff25d90ee494d596fe5fc646685299fa8a9ff2b1470225e50add22a50",
    "sse-byte-text-text.nil": "6014d504906419e959c6f0259f6994ae144ad358e3cf8d3f63745aa8f36ebf6b",
}
from_byte = ("INTEROP_CALL", "intrinsic", "text.from_byte", "1", "i64")
text0 = ("PUSH_CONST_STR", "S0")
concat = ("STR_CONCAT",)


def integer(value):
    return ("PUSH_CONST", str(value))


def edition(instructions, constants=()):
    return binary_edition(instructions, constants, intent=intent)


def wire_fixture():
    loaded_code = ("LOAD_LOCAL", "code")
    loaded_byte = ("LOAD_LOCAL", "octet")
    failed = ("JMP_IF_NOT", "failed")
    equal = ("CMP_EQ",)
    zero = integer(0)
    one = integer(1)
    instructions = [
        zero, ("STORE_LOCAL", "code"), ("LABEL", "next"),
        loaded_code, from_byte, ("STORE_LOCAL", "octet"),
        loaded_byte, length, one, equal, failed,
        loaded_byte, zero, byte_at, loaded_code, equal, failed,
        loaded_code, one, ("ADD", "i64"), ("STORE_LOCAL", "code"),
        loaded_code, integer(256), ("CMP_LT",), ("JMP_IF", "next"),
    ]
    for value in (minimum, -1, 256, maximum):
        instructions.extend((integer(value), from_byte, length, zero, equal, failed))
    instructions.extend((
        integer(0xef), from_byte, integer(0xbb), from_byte, concat, integer(0xbf), from_byte, concat,
        text0, equal, failed,
        zero, from_byte, text0, concat, ("STORE_LOCAL", "prefixed"),
        ("LOAD_LOCAL", "prefixed"), zero, byte_at, zero, equal, failed,
        *sliced(("LOAD_LOCAL", "prefixed"), 1, maximum), text0, equal, failed,
        integer(88), ("RET",), ("LABEL", "failed"), one, ("RET",),
    ))
    return edition(instructions, ("\ufeff",))


def capacity_fixture(over):
    full_chunks = (*sliced(text0, 0, 1024), ("POP",)) * 63
    body = [*full_chunks, *sliced(text0, 0, 1023), ("POP",), integer(255), from_byte, ("POP",)]
    if over:
        body.extend((integer(0), from_byte, ("POP",)))
    body.extend((integer(256), from_byte, length, ("RET",)))
    return edition(body, ("x" * 1024,))


def console_fixture(octets):
    instructions = [integer(octets[0]), from_byte]
    for value in octets[1:]:
        instructions.extend((integer(value), from_byte, concat))
    instructions.extend((("CONSOLE_WRITELN",), integer(7), ("RET",)))
    return edition(instructions)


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
    authored = args.fixtures / "sse-byte-text-v3.nil"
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

    wire = write_fixture("all-byte-values", wire_fixture())
    at_capacity = write_fixture("text-at-capacity", capacity_fixture(False))
    over_capacity = write_fixture("text-over-capacity", capacity_fixture(True))
    nul_console = write_fixture("nul-console", console_fixture((0,)))
    invalid_console = write_fixture("invalid-utf8-console", console_fixture((255,)))
    valid_console = write_fixture("joined-utf8-console", console_fixture((195, 169)))
    outcomes = {
        "authored_v3": pure_result(args, authored, "authored", 87),
        "authored_text_sdk": sdk_result(args, args.fixtures / "sse-byte-text-text.nil", "authored-text-sdk", 87),
        "wire_v3": pure_result(args, wire, "wire", 88),
        "text_at_capacity": pure_result(args, at_capacity, "text-at-capacity", 0),
    }
    faults = {
        "text_over_capacity": fault(args, over_capacity, "text-over-capacity", "text_limit"),
        "nul_console": fault(args, nul_console, "nul-console", "output_policy", ceiling=1),
        "invalid_utf8_console": fault(args, invalid_console, "invalid-utf8-console", "output_policy", ceiling=1),
    }
    receipt = run_case(args, valid_console, "joined-utf8-console", ceiling=1)
    require(receipt["status"] == "returned" and receipt["result"] == 7
            and receipt["output_hex"] == "é\n".encode().hex() and receipt["console_calls"] == 1
            and receipt["output_bytes"] == 3, "valid UTF-8 did not publish")
    outcomes["console_joined_text"] = receipt
    negatives = [
        refused(args, authored, "prior-profile-authored", "manifest_unsupported", previous=True),
        refused(args, wire, "prior-profile-wire", "manifest_unsupported", previous=True),
        refused(args, valid_console, "console-ceiling", "manifest_ceiling"),
    ]
    for name, operations, error in (
        ("text-operand", (text0, from_byte), "manifest_syntax"),
        ("bool-operand", (integer(1), ("CAST", "bool"), from_byte), "manifest_syntax"),
        ("missing-operand", (from_byte,), "manifest_syntax"),
        ("wrong-arity", (integer(0), ("INTEROP_CALL", "intrinsic", "text.from_byte", "2", "i64")),
         "manifest_unsupported"),
        ("wrong-type", (integer(0), ("INTEROP_CALL", "intrinsic", "text.from_byte", "1", "u8")),
         "manifest_unsupported"),
        ("wrong-class", (integer(0), ("INTEROP_CALL", "runtime", "text.from_byte", "1", "i64")),
         "manifest_unsupported"),
        ("extra-operand", (integer(0), (*from_byte, "i64")), "manifest_unsupported"),
        ("dead-wrong-arity", (
            ("JMP", "done"), ("INTEROP_CALL", "intrinsic", "text.from_byte", "0", "i64"),
            ("LABEL", "done"), text0,
        ), "manifest_unsupported"),
    ):
        path = write_fixture(name, edition((*operations, ("POP",), integer(0), ("RET",)), ("literal",)))
        negatives.append(refused(args, path, name, error))
    for name, path in applications.items():
        negatives.append(refused(args, path, "antimatter-" + name, "manifest_limit"))
    base.write_json(args.output / "inputs.json", inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "receipts.json", {"matched": outcomes, "refusals": negatives, "faults": faults})
    summary = {
        "status": "bounded_v3_text_from_byte_passed", "language_profile": 30,
        "sdk_revision": base.revision, "zero_service_v3_fixtures": 3, "native_execution": False,
        "pre_execution_boundary_refusals": len(negatives), "runtime_boundary_refusals": len(faults),
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_wire_fixture_covers_signed_extremes_and_bom(self):
        data = wire_fixture()
        self.assertTrue(data.startswith(v3_header))
        self.assertIn(str(minimum).encode(), data)
        self.assertIn(str(maximum).encode(), data)
        self.assertIn("\ufeff".encode(), data)
        self.assertEqual(data.count(b"text.from_byte"), 9)

    def test_capacity_fixture_adds_one_construction(self):
        self.assertEqual(capacity_fixture(False).count(b"text.from_byte"), 2)
        self.assertEqual(capacity_fixture(True).count(b"text.from_byte"), 3)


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
        print(f"Binary NIL v3 text.from_byte qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
