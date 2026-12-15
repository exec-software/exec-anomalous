#!/usr/bin/env python3
"""Qualify the exact nested SSE Result and erased compiler operations in NIL v3."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v3_event_option_proof import event, event_fields, new_some, option, schema
from program_binary_v3_execution_proof import v3_header
from program_binary_v3_integer_text_proof import binary_edition, interpreter_pin, pure_result, refused, sdk_result
from program_binary_v3_proof import edition_pins, pinned
from program_binary_v5_proof import base, invoke, require

intent = "Check the SSE Result, event aliases and error payload"
compiler_inputs = {
    "sse-process-line.matrix": "aa8aa9271ad79d0c86e459b74551dd9b53ba1551374cb5e2701ad60b6a94d173",
    "text-helpers.ny": "e1d879b488175d7d82dc4f1de10e07f41b5dec57425e5078abd54c07b2d2a3e5",
    "option.ny": "ccf4982b44825a46f04fc063c9e3de4e16062fa5d0c622fc50fec187172e5a3a",
    "result.ny": "1299baa6d311052a29b94114aca6750453dd351f2a00a9e9d1a77e6d1592d1ee",
    "sse-process-line-v3.nil": "a3361562de4b10a83ef48cd0e7b22a03a4109bcedeb7a14f932ebd575731a841",
    "sse-process-line-text.nil": "e56deb305bb3ac7459da72d81f17591db20b573c4d96b91fe1cff04bdc8a8ce1",
}
wire_result = f"nil::std::core::Result<nil::std::core::Option<{event},text>>"
new_none = ("NEW_VARIANT", "Option::None", "0")
new_ok = ("NEW_VARIANT", "Result::Ok", "1")
new_error = ("NEW_VARIANT", "Result::Error", "1")
unwrap = ("UNWRAP_VARIANT", "1")
zero = ("PUSH_CONST", "0")
text0 = ("PUSH_CONST_STR", "S0")
fail = ("JMP_IF_NOT", "failed")


def extract(local, test, reload=None):
    return (
        ("LOAD_LOCAL", local), ("IS_VARIANT", test), fail,
        ("LOAD_LOCAL", local if reload is None else reload), unwrap,
    )


def fixture(instructions, *, result=wire_result, enums=schema):
    helpers = () if result is None else (("empty_result", result, (new_none, new_ok, ("RET",))),)
    return binary_edition(instructions, ("event", "é🙂", "updated", "SSE data exceeds 256 KiB."),
                          intent=intent, records=((event, event_fields),), enumerations=enums,
                          helpers=helpers)


def wire_fixture():
    return fixture((
        ("CALL", "empty_result", "0"), ("STORE_LOCAL", "empty"),
        *extract("empty", "Result::Ok"), ("IS_VARIANT", "Option::None"), fail,
        ("NEW_STRUCT", event), text0, ("SET_FIELD", "name"),
        ("PUSH_CONST_STR", "S1"), ("SET_FIELD", "data"), ("STORE_LOCAL", "record"),
        ("LOAD_LOCAL", "record"), new_some, new_ok, ("STORE_LOCAL", "populated"),
        ("LOAD_LOCAL", "record"), ("PUSH_CONST_STR", "S2"), ("SET_FIELD", "name"), ("POP",),
        *extract("populated", "Result::Ok"), ("STORE_LOCAL", "inner"),
        *extract("inner", "Option::Some"), ("STORE_LOCAL", "payload"),
        ("LOAD_LOCAL", "payload"), ("GET_FIELD", "name"), ("PUSH_CONST_STR", "S2"), ("CMP_EQ",), fail,
        ("LOAD_LOCAL", "payload"), ("GET_FIELD", "data"), ("PUSH_CONST_STR", "S1"), ("CMP_EQ",), fail,
        ("PUSH_CONST_STR", "S3"), new_error, ("STORE_LOCAL", "err"),
        *extract("err", "Result::Error"), ("PUSH_CONST_STR", "S3"), ("CMP_EQ",), fail,
        ("PUSH_CONST", "90"), ("RET",), ("LABEL", "failed"), ("PUSH_CONST", "1"), ("RET",),
    ))


def qualification(args):
    inputs = [pinned(args.sdk, interpreter_pin)]
    inputs.extend(base.record_tool(path) for path in (
        args.candidate, args.production_candidate, args.previous_candidate, args.previous_production_candidate,
        Path(__file__).resolve(),
    ))
    for name, digest in compiler_inputs.items():
        inputs.append(pinned(args.fixtures / name, digest))
    authored = args.fixtures / "sse-process-line-v3.nil"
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

    wire = write("nested-result-wire", wire_fixture())
    outcomes = {
        "authored_v3": pure_result(args, authored, "authored", 89),
        "authored_text_sdk": sdk_result(args, args.fixtures / "sse-process-line-text.nil", "authored-text-sdk", 89),
        "wire_v3": pure_result(args, wire, "wire", 90),
    }
    negatives = [
        refused(args, authored, "prior-profile-authored", "manifest_syntax", previous=True),
        refused(args, wire, "prior-profile-wire", "manifest_syntax", previous=True),
    ]
    end = (zero, ("RET",))
    bad = (("LABEL", "failed"), ("PUSH_CONST", "1"), ("RET",))
    for name, operations, error in (
        ("wrong-ok-payload", (text0, new_ok, ("POP",)), "manifest_syntax"),
        ("wrong-error-payload", (zero, new_error, ("POP",)), "manifest_syntax"),
        ("wrong-option-some-arity", (("NEW_VARIANT", "Option::Some", "1"), ("POP",)), "manifest_unsupported"),
        ("wrong-none-arity", (("NEW_VARIANT", "Option::None", "1"), ("POP",)), "manifest_syntax"),
        ("unknown-test-tag", (new_none, ("IS_VARIANT", "Result::Other"), ("POP",)), "manifest_unsupported"),
        ("unguarded-extraction", (
            ("CALL", "empty_result", "0"), unwrap, ("POP",),
        ), "manifest_unsupported"),
        ("changed-local-extraction", (
            ("CALL", "empty_result", "0"), ("STORE_LOCAL", "value"),
            ("CALL", "empty_result", "0"), ("STORE_LOCAL", "other"),
            *extract("value", "Result::Ok", "other"), ("POP",),
        ), "manifest_unsupported"),
        ("none-extraction", (new_none, ("STORE_LOCAL", "item"), *extract("item", "Option::None"), ("POP",)),
         "manifest_unsupported"),
        ("wrong-test-layout", (new_none, ("IS_VARIANT", "Result::Ok"), ("POP",)), "manifest_syntax"),
    ):
        path = write(name, fixture((*operations, *end, *bad)))
        negatives.append(refused(args, path, name, error))
    for name, content, error in (
        ("no-result-signature", fixture((new_none, new_ok, ("POP",), *end), result=None), "manifest_unsupported"),
        ("no-option-schema", fixture(end, enums=()), "manifest_syntax"),
        ("other-result-signature", fixture(end, result="nil::std::core::Result<i64,text>"), "manifest_syntax"),
    ):
        path = write(name, content)
        negatives.append(refused(args, path, name, error))
    for name, path in applications.items():
        negatives.append(refused(args, path, "antimatter-" + name, "manifest_limit"))

    wrong_active = write("typed-option-wrong-active", fixture((
        new_none, ("UNWRAP_VARIANT", "1", option, event), ("POP",), *end,
    )))
    raw = invoke(args.candidate, wrong_active, args.output, "typed-option-wrong-active-raw", ceiling=0)
    prod = invoke(args.production_candidate, wrong_active, args.output, "typed-option-wrong-active-production",
                  production=True, ceiling=0)
    require(raw == prod and raw["status"] == "execution_refused" and raw["error"] == "enum_shape"
            and raw["result"] is None and raw["instructions"] == 2 and raw["output_hex"] == ""
            and raw["console_calls"] == raw["output_bytes"] == 0, "inherited extraction policy changed")
    base.write_json(args.output / "inputs.json", inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "receipts.json", {
        "matched": outcomes, "refusals": negatives, "faults": {"wrong_active_variant": raw},
    })
    summary = {
        "status": "bounded_v3_sse_process_line_passed", "language_profile": 31,
        "sdk_revision": base.revision, "zero_service_v3_fixtures": 2,
        "pre_execution_boundary_refusals": len(negatives), "runtime_boundary_refusals": 1,
        "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_wire_fixture_covers_nested_variants_and_guarded_unwraps(self):
        data = wire_fixture()
        self.assertTrue(data.startswith(v3_header))
        self.assertEqual(data.count(wire_result.encode()), 1)
        self.assertEqual(data.count(b"UNWRAP_VARIANT"), 4)
        self.assertIn(b"SSE data exceeds 256 KiB.", data)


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
        print(f"Binary NIL v3 SSE process-line qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
