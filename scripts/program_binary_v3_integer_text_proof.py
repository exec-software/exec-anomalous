#!/usr/bin/env python3
"""Qualify the four exact v3 integer-to-text interop forms."""

import argparse
import json
from pathlib import Path
import struct
import sys
import unittest

from program_binary_v3_execution_proof import fixtures as previous_fixtures, v3_header
from program_binary_v3_proof import edition_pins, pinned
from program_binary_v5_proof import base, invoke, require, require_empty_refusal

interpreter_pin = "27b5ffe536b4bf4785a17782dea11dc9b50f722b9e0271296371b854cee117df"
compiler_inputs = {
    "integer-text.ny": "f5abfc797333b6b5f34a431ed84fbc762b7f15ed76f0ba110871b27e15284cb3",
    "integer-text-v3.nil": "51436cb39fce130596c8b6e82df1831a6190f094660904ba974fc6a3973d5370",
    "integer-text-text.nil": "378e199ac7ee8f2898985f33167ddb2668546001acf84ebce303d133b193135c",
}
int32 = ("runtime", "_int_to_string", "1", "text")
int64 = ("runtime", "_int64_to_string", "1", "text")
int32_typed = (*int32, "i32")
int64_typed = (*int64, "i64")
wire_cases = (
    (int32, "0", "", "0"),
    (int32_typed, "2147483648", "", "2147483648"),
    (int32_typed, "2147483648", "i32", "-2147483648"),
    (int64, "-9223372036854775808", "", "-9223372036854775808"),
    (int64_typed, "9223372036854775807", "", "9223372036854775807"),
)


def word(value):
    return struct.pack("<I", value)


def wire_string(value):
    data = value.encode()
    return word(len(data)) + data


def function_row(name, result, instructions, *, annotations=()):
    row = (
        wire_string(name) + word(0) + word(0) + wire_string(result)
        + word(0) + word(1) + word(len(annotations))
        + b"".join(wire_string(annotation) for annotation in annotations) + word(len(instructions))
    )
    for opcode, *operands in instructions:
        row += wire_string(opcode) + word(len(operands))
        row += b"".join(wire_string(value) for value in operands) + word(1)
    return row


def binary_edition(instructions, constants=(), *, intent="Check exact runtime integer formatting",
                   records=(), enumerations=(), helpers=()):
    functions = (word(len(helpers) + 1) + function_row(
        "main", "i64", instructions, annotations=(f'@ai_context("{intent}")',),
    ))
    functions += b"".join(function_row(*helper) for helper in helpers)
    string_table = word(len(constants)) + b"".join(
        wire_string(f"S{index}") + wire_string(value) for index, value in enumerate(constants)
    )
    types = word(len(records))
    for name, fields in records:
        types += wire_string(name) + word(len(fields))
        types += b"".join(wire_string(field) + wire_string(kind) for field, kind in fields)
    types += word(len(enumerations))
    for name, variants in enumerations:
        types += wire_string(name) + word(len(variants))
        types += b"".join(wire_string(tag) + wire_string(payload) for tag, payload in variants)
    sections = (types, functions, string_table, word(0), wire_string("root") + word(0))
    offset = len(v3_header) + len(sections) * 20
    header = bytearray(v3_header)
    for tag, section in enumerate(sections, 1):
        header.extend(struct.pack("<IQQ", tag, offset, len(section)))
        offset += len(section)
    return bytes(header) + b"".join(sections)


def wire_fixture():
    instructions = []
    constants = []
    for index, (operands, number, cast, expected) in enumerate(wire_cases):
        instructions.append(("PUSH_CONST", number))
        if cast:
            instructions.append(("CAST", cast))
        instructions.extend((
            ("INTEROP_CALL", *operands), ("PUSH_CONST_STR", f"S{index}"),
            ("CMP_EQ",), ("JMP_IF_NOT", "failed"),
        ))
        constants.append(expected)
    instructions.extend((
        ("PUSH_CONST", "74"), ("RET",), ("LABEL", "failed"), ("PUSH_CONST", "1"), ("RET",),
    ))
    return binary_edition(instructions, constants)


def sdk_result(args, path, label, expected):
    process, stdout, stderr = base.run(
        [args.sdk, "--no-ai", path], args.output / label, environment=base.clean_environment(),
    )
    require(not process["timed_out"] and process["exit_code"] == expected and stdout == stderr == b"",
            f"{label} failed: status {process['exit_code']}, stdout {stdout!r}, stderr {stderr!r}")
    return process


def pure_result(args, path, label, expected):
    raw = invoke(args.candidate, path, args.output, label + "-raw", ceiling=0)
    production = invoke(args.production_candidate, path, args.output, label + "-production",
                        production=True, ceiling=0)
    require(raw == production and raw["status"] == "returned" and raw["result"] == expected
            and raw["output_hex"] == "" and raw["console_calls"] == raw["output_bytes"] == 0,
            f"{label} did not complete on both paths with a zero ceiling")
    return {"raw": raw, "production": production, "sdk": sdk_result(args, path, label + "-sdk", expected)}


def refused(args, path, label, error, *, previous=False, ceiling=0):
    raw_tool = args.previous_candidate if previous else args.candidate
    prod_tool = args.previous_production_candidate if previous else args.production_candidate
    raw = invoke(raw_tool, path, args.output, label + "-raw", ceiling=ceiling)
    prod = invoke(prod_tool, path, args.output, label + "-production", production=True, ceiling=ceiling)
    require_empty_refusal(raw, "validation_refused", error)
    require_empty_refusal(prod, "admission_refused", error)
    return {"name": label, "raw": raw, "production": prod}


def qualification(args):
    inputs = [pinned(args.sdk, interpreter_pin)]
    inputs.extend(base.record_tool(path) for path in (
        args.candidate, args.production_candidate, args.previous_candidate, args.previous_production_candidate,
        Path(__file__).resolve(),
    ))
    for name, digest in compiler_inputs.items():
        inputs.append(pinned(args.fixtures / name, digest))
    authored = args.fixtures / "integer-text-v3.nil"
    require(authored.read_bytes().startswith(v3_header), "authored fixture is not binary v3")
    meter = args.previous_fixtures / "authored-meter-v3.nil"
    inputs.append(pinned(meter, previous_fixtures["authored-meter"][1]))
    applications = {}
    for name, (_, _, digest, _) in edition_pins.items():
        path = args.bundle / f"{name}.nil"
        inputs.append(pinned(path, digest))
        applications[name] = path

    args.output.mkdir(parents=True)
    wire = args.output / "integer-text-widths.nil"
    wire.write_bytes(wire_fixture())
    inputs.append(base.record_tool(wire))
    base.write_json(args.output / "inputs.json", inputs)
    outcomes = {
        "compiler_v3": pure_result(args, authored, "authored", 73),
        "compiler_text_sdk": sdk_result(args, args.fixtures / "integer-text-text.nil", "authored-text-sdk", 73),
        "wire_v3": pure_result(args, wire, "widths", 74),
    }
    negatives = [
        refused(args, authored, "prior-profile-authored", "manifest_unsupported", previous=True),
        refused(args, wire, "prior-profile-wire", "manifest_unsupported", previous=True),
        refused(args, meter, "console-ceiling", "manifest_ceiling"),
    ]
    expected_meter = invoke(args.previous_production_candidate, meter, args.output, "prior-console-permitted",
                            production=True)
    meter_production = invoke(args.production_candidate, meter, args.output, "console-permitted", production=True)
    require(meter_production == expected_meter and expected_meter["status"] == "returned"
            and expected_meter["result"] == 7 and expected_meter["output_hex"] == b"meter\n21\n".hex(),
            "profile 23 changed the existing console service")
    outcomes["console_permitted"] = meter_production

    marker = wire_string('@interop("runtime")')
    authored_data = authored.read_bytes()
    require(authored_data.count(marker) == 2, "expected two compiler wrapper annotations")
    bad_marker = args.output / "unrecognized-wrapper-marker.nil"
    bad_marker.write_bytes(authored_data.replace(marker, wire_string('@interop("console")'), 1))
    negatives.append(refused(args, bad_marker, "unrecognized-wrapper-marker", "manifest_unsupported"))
    for label, operands, error in (
        ("wrong-provider", ("external", *int32[1:]), "manifest_unsupported"),
        ("wrong-target", ("runtime", "_int_to_text", "1", "text"), "manifest_unsupported"),
        ("wrong-value-count", ("runtime", "_int_to_string", "2", "text"), "manifest_unsupported"),
        ("wrong-result-type", ("runtime", "_int_to_string", "1", "void"), "manifest_unsupported"),
        ("wrong-typed-width", (*int32, "i64"), "manifest_unsupported"),
        ("extra-operand", (*int32_typed, "i32"), "manifest_syntax"),
    ):
        invalid = args.output / f"{label}.nil"
        invalid.write_bytes(binary_edition((("PUSH_CONST", "7"), ("INTEROP_CALL", *operands),
                                            ("POP",), ("PUSH_CONST", "0"), ("RET",))))
        negatives.append(refused(args, invalid, label, error))
    invalid = args.output / "wrong-value-kind.nil"
    invalid.write_bytes(binary_edition((
        ("PUSH_CONST_STR", "S0"), ("INTEROP_CALL", *int64), ("POP",), ("PUSH_CONST", "0"), ("RET",),
    ), ("text",)))
    negatives.append(refused(args, invalid, "wrong-value-kind", "manifest_syntax"))
    for name, path in applications.items():
        negatives.append(refused(args, path, "antimatter-" + name, "manifest_limit"))
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "receipts.json", {"matched": outcomes, "refusals": negatives})
    summary = {
        "status": "bounded_v3_integer_text_passed", "language_profile": 23,
        "sdk_revision": base.revision, "exact_operand_forms": 4, "zero_service_v3_fixtures": 2,
        "pre_execution_boundary_refusals": len(negatives), "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_wire_formats_and_explicit_narrowing(self):
        self.assertTrue(wire_fixture().startswith(v3_header))
        self.assertEqual(len({case[0] for case in wire_cases}), 4)
        self.assertEqual(wire_fixture().count(wire_string("CAST")), 1)
        self.assertEqual(
            [case[3] for case in wire_cases if case[0] == int32_typed],
            ["2147483648", "-2147483648"],
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    paths = ("candidate", "production-candidate", "previous-candidate", "previous-production-candidate",
             "fixtures", "previous-fixtures", "sdk", "bundle", "output")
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
        print(f"Binary NIL v3 integer-to-text qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
