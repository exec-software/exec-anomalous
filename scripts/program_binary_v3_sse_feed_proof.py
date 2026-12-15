#!/usr/bin/env python3
"""Qualify nominal SSE event batches in binary NIL v3."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v3_event_option_proof import event, event_fields
from program_binary_v3_execution_proof import v3_header
from program_binary_v3_integer_text_proof import binary_edition, interpreter_pin, pure_result, refused, sdk_result
from program_binary_v3_proof import edition_pins, pinned
from program_binary_v5_proof import base, invoke, require

intent = "Check SSE event batch order, record aliases and error text"
compiler_inputs = {
    "sse-feed.matrix": "bc0c5e0d09343601ab2a2ee98098b444ff6d902a38821e1ea374d14e0ed70c42",
    "text-helpers.ny": "e1d879b488175d7d82dc4f1de10e07f41b5dec57425e5078abd54c07b2d2a3e5",
    "option.ny": "ccf4982b44825a46f04fc063c9e3de4e16062fa5d0c622fc50fec187172e5a3a",
    "result.ny": "1299baa6d311052a29b94114aca6750453dd351f2a00a9e9d1a77e6d1592d1ee",
    "sse-feed-v3.nil": "52e2e8831d958cd426c12306f0e0c2c3531404e81a35b66a76b723de5d19c10c",
    "sse-feed-text.nil": "85b6978955f8c6ba088c605f0cb9a98c5205cf54823d38c6b09a0e316e8f9165",
}
array = f"array<{event}>"
batch = f"nil::std::core::Result<{array},text>"
schema = ((batch, (("Ok", array), ("Error", "text"))),)
record = ("NEW_STRUCT", event)
empty = ("NEW_ARRAY_LITERAL", "0", event)
append = ("CALL", "array__push", "2")
get = ("GET_INDEX",)
new_ok = ("NEW_VARIANT", "Result::Ok", "1", batch, array)
new_error = ("NEW_VARIANT", "Result::Error", "1", batch, "text")
test_ok = ("IS_VARIANT", "Result::Ok", batch, array)
test_error = ("IS_VARIANT", "Result::Error", batch, "text")
unwrap_ok = ("UNWRAP_VARIANT", "1", batch, array)
unwrap_error = ("UNWRAP_VARIANT", "1", batch, "text")
zero = ("PUSH_CONST", "0")
one = ("PUSH_CONST", "1")
text0 = ("PUSH_CONST_STR", "S0")
fail = ("JMP_IF_NOT", "failed")
end = (zero, ("RET",))


def fixture(instructions, *, enums=schema, records=((event, event_fields),), helpers=()):
    return binary_edition(instructions, ("first", "é🙂", "neighbor", "changed", "SSE requires valid UTF-8."),
                          intent=intent, records=records, enumerations=enums, helpers=helpers)


def wire_fixture():
    return fixture((
        record, text0, ("SET_FIELD", "name"), ("STORE_LOCAL", "first"),
        ("LOAD_LOCAL", "first"), ("NEW_ARRAY_LITERAL", "1", event), ("STORE_LOCAL", "items"),
        ("LOAD_LOCAL", "items"), new_ok, ("STORE_LOCAL", "batch"),
        ("PUSH_CONST_STR", "S2"), ("NEW_ARRAY_LITERAL", "1", "text"), ("STORE_LOCAL", "neighbor"),
        ("LOAD_LOCAL", "items"), record, ("PUSH_CONST_STR", "S1"), ("SET_FIELD", "name"), append,
        ("LOAD_LOCAL", "first"), ("PUSH_CONST_STR", "S3"), ("SET_FIELD", "name"), ("POP",),
        ("LOAD_LOCAL", "batch"), test_ok, fail,
        ("LOAD_LOCAL", "batch"), unwrap_ok, ("STORE_LOCAL", "alias"),
        ("LOAD_LOCAL", "alias"), ("LEN",), ("PUSH_CONST", "2"), ("CMP_EQ",), fail,
        ("LOAD_LOCAL", "alias"), zero, get, ("GET_FIELD", "name"), ("PUSH_CONST_STR", "S3"), ("CMP_EQ",), fail,
        ("LOAD_LOCAL", "alias"), one, get, ("GET_FIELD", "name"), ("PUSH_CONST_STR", "S1"), ("CMP_EQ",), fail,
        ("LOAD_LOCAL", "neighbor"), zero, get, ("PUSH_CONST_STR", "S2"), ("CMP_EQ",), fail,
        ("PUSH_CONST_STR", "S4"), new_error, ("STORE_LOCAL", "err"),
        ("LOAD_LOCAL", "err"), test_error, fail,
        ("LOAD_LOCAL", "err"), unwrap_error, ("PUSH_CONST_STR", "S4"), ("CMP_EQ",), fail,
        ("CALL", "empty_batch", "0"), unwrap_ok, ("LEN",), zero, ("CMP_EQ",), fail,
        ("PUSH_CONST", "92"), ("RET",), ("LABEL", "failed"), one, ("RET",),
    ), helpers=(("empty_batch", batch, (empty, new_ok, ("RET",))),))


def capacity_fixture(count):
    return fixture((
        empty, ("STORE_LOCAL", "items"), record, text0, ("SET_FIELD", "name"), ("STORE_LOCAL", "item"),
        ("PUSH_CONST", str(count)), ("STORE_LOCAL", "remaining"), ("LABEL", "append_more"),
        ("LOAD_LOCAL", "items"), ("LOAD_LOCAL", "item"), append,
        ("LOAD_LOCAL", "remaining"), one, ("SUB", "i64"), ("STORE_LOCAL", "remaining"),
        ("LOAD_LOCAL", "remaining"), zero, ("CMP_GT",), ("JMP_IF", "append_more"),
        ("LOAD_LOCAL", "items"), ("PUSH_CONST", "1023"), get, ("GET_FIELD", "name"), text0, ("CMP_EQ",), fail,
        ("LOAD_LOCAL", "items"), ("LEN",), ("PUSH_CONST", "1024"), ("CMP_EQ",), fail,
        ("PUSH_CONST", "94"), ("RET",), ("LABEL", "failed"), one, ("RET",),
    ))


def fault(args, path, label, error):
    raw = invoke(args.candidate, path, args.output, label + "-raw", ceiling=0)
    prod = invoke(args.production_candidate, path, args.output, label + "-production", production=True, ceiling=0)
    require(raw == prod and raw["status"] == "execution_refused" and raw["error"] == error
            and raw["result"] is None and raw["instructions"] > 0 and raw["output_hex"] == ""
            and raw["console_calls"] == raw["output_bytes"] == 0, f"expected runtime {error} for {label}")
    return raw


def qualification(args):
    inputs = [pinned(args.sdk, interpreter_pin)]
    inputs.extend(base.record_tool(path) for path in (
        args.candidate, args.production_candidate, args.previous_candidate, args.previous_production_candidate,
        Path(__file__).resolve(),
    ))
    for name, digest in compiler_inputs.items():
        inputs.append(pinned(args.fixtures / name, digest))
    authored = args.fixtures / "sse-feed-v3.nil"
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

    wire = write("event-array-wire", wire_fixture())
    at_capacity = write("array-at-capacity", capacity_fixture(1024))
    over_capacity = write("array-over-capacity", capacity_fixture(1025))
    outcomes = {
        "authored_v3": pure_result(args, authored, "authored", 91),
        "authored_text_sdk": sdk_result(args, args.fixtures / "sse-feed-text.nil", "authored-text-sdk", 91),
        "wire_v3": pure_result(args, wire, "wire", 92),
        "array_at_capacity": pure_result(args, at_capacity, "array-at-capacity", 94),
    }
    negatives = [
        refused(args, authored, "prior-profile-authored", "manifest_limit", previous=True),
        refused(args, wire, "prior-profile-wire", "manifest_unsupported", previous=True),
    ]
    records = ((event, event_fields), ("other_event", event_fields))
    other = ("NEW_STRUCT", "other_event")
    for name, operations, error in (
        ("other-nominal-array", (("NEW_ARRAY_LITERAL", "0", "other_event"), ("POP",)), "manifest_unsupported"),
        ("wrong-array-literal-item", (other, ("NEW_ARRAY_LITERAL", "1", event), ("POP",)), "manifest_syntax"),
        ("wrong-array-append-item", (empty, other, append), "manifest_syntax"),
        ("wrong-array-append-scalar", (empty, text0, append), "manifest_syntax"),
        ("wrong-array-index", (empty, text0, get, ("POP",)), "manifest_syntax"),
        ("record-array-write", (empty, zero, record, ("SET_INDEX",)), "manifest_unsupported"),
        ("wrong-ok-array", (("NEW_ARRAY_LITERAL", "0", "text"), new_ok, ("POP",)), "manifest_syntax"),
        ("wrong-error-array", (empty, new_error, ("POP",)), "manifest_syntax"),
        ("wrong-ok-metadata", (empty, ("NEW_VARIANT", "Result::Ok", "1", batch, "text"), ("POP",)),
         "manifest_syntax"),
    ):
        path = write(name, fixture((*operations, *end), records=records))
        negatives.append(refused(args, path, name, error))
    for name, enums in (
        ("duplicate-batch-schema", (*schema, *schema)),
        ("wrong-batch-schema", ((batch, (("Ok", "array<text>"), ("Error", "text"))),)),
    ):
        path = write(name, fixture(end, enums=enums))
        negatives.append(refused(args, path, name, "manifest_syntax"))
    for name, path in applications.items():
        negatives.append(refused(args, path, "antimatter-" + name, "manifest_limit"))

    faults = {"array_capacity": fault(args, over_capacity, "array-over-capacity", "array_limit")}
    for label, index in (("array-negative-index", -1), ("array-past-end", 1)):
        path = write(label, fixture((record, ("NEW_ARRAY_LITERAL", "1", event),
                                     ("PUSH_CONST", str(index)), get, ("POP",), *end)))
        faults[label] = fault(args, path, label, "array_bounds")
    wrong_active = write("batch-wrong-active", fixture((text0, new_error, unwrap_ok, ("POP",), *end)))
    faults["wrong_active_variant"] = fault(args, wrong_active, "batch-wrong-active", "enum_shape")
    base.write_json(args.output / "inputs.json", inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "receipts.json", {"matched": outcomes, "refusals": negatives, "faults": faults})
    summary = {
        "status": "bounded_v3_sse_feed_passed", "language_profile": 32,
        "sdk_revision": base.revision, "zero_service_v3_fixtures": 3,
        "pre_execution_boundary_refusals": len(negatives), "runtime_boundary_refusals": len(faults),
        "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_wire_fixture_covers_typed_batch_and_record_reads(self):
        data = wire_fixture()
        self.assertTrue(data.startswith(v3_header))
        self.assertEqual(data.count(b"GET_INDEX"), 3)
        self.assertEqual(data.count(b"UNWRAP_VARIANT"), 3)
        self.assertIn(batch.encode(), data)

    def test_capacity_changes_only_loop_count(self):
        self.assertEqual(capacity_fixture(1024).replace(b"1024", b"1025", 1), capacity_fixture(1025))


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
        print(f"Binary NIL v3 SSE feed qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
