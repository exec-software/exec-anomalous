#!/usr/bin/env python3
"""Qualify the retained Antimatter chat packet Result in binary NIL v3."""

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
from program_binary_v3_sse_feed_proof import (
    array as sse_array, batch as sse_batch, empty as sse_empty, event as sse_event,
    event_fields as sse_fields, new_ok as new_batch, schema as sse_schema,
    unwrap_ok as unwrap_batch,
)
from program_binary_v3_text_from_byte_proof import integer
from program_binary_v5_proof import base, invoke, require

intent = "Check the nominal record and error of a chat packet Result"
compiler_inputs = {
    "accept-packet.matrix": "8e533f61f77bae15e5551a9af7c26fdd54857d797a968be69af88c9340985ca7",
    "packet-decoder-stubs.matrix": "b9043c0f910b37a0bcf8f39b15cd9dfb29a99881eb3b88b9c6f5842b1d68c3a2",
    "result.ny": "81686c297e1c128496938bfd477b4f2bf78b2872be6e826c0d7ff4595aa449ee",
    "accept-packet-v3.nil": "07b995c3ef2c5dcb45fdef4e4a0cff80c66abb9eafc5616cfef0b7ebbc382bd3",
    "accept-packet-text.nil": "4f1f7174a1302d441d3f08c312cb0095b3edd4df3dad0d980ff32bd07f787005",
    "complete-turn-v3.nil": "4e641993f4d8e9df02dd878c4b033a274d374a6916b2d40bd3f9871380818112",
    "complete-turn-text.nil": "124e3d98f4913e830f5d70816ace340caffa5ce99d693a730c932c3f4b476bb2",
    "previous-verification.json": "04fbbe37370f679b1ad0b1206bc47a55cda03af991fb6f6e3f669636df9257e1",
}
packet = "antimatter::chat_protocol::Chat_packet"
schema = f"nil::std::core::Result<{packet},text>"
variants = (("Ok", packet), ("Error", "text"))
enum_rows = ((schema, variants),)
fields = (("content", "String"), ("reasoning", "String"), ("finished", "bool"))
records = (("lookalike", fields), (packet, fields))
strings = ("first", "café", "packet ", "error", "packet error")
new_packet = ("NEW_STRUCT", packet)
new_ok = ("NEW_VARIANT", "Result::Ok", "1", schema, packet)
new_error = ("NEW_VARIANT", "Result::Error", "1", schema, "text")
is_ok = ("IS_VARIANT", "Result::Ok", schema, packet)
is_error = ("IS_VARIANT", "Result::Error", schema, "text")
unwrap_ok = ("UNWRAP_VARIANT", "1", schema, packet)
unwrap_error = ("UNWRAP_VARIANT", "1", schema, "text")
set_content = ("SET_FIELD", "content")
get_content = ("GET_FIELD", "content")
pop = ("POP",)
ret = ("RET",)
zero = integer(0)
one = integer(1)
finish = (zero, ret)
failed = ("JMP_IF_NOT", "failed")


def text(index):
    return ("PUSH_CONST_STR", f"S{index}")


def load(name):
    return ("LOAD_LOCAL", name)


def store(name):
    return ("STORE_LOCAL", name)


def check(*operations):
    return (*operations, ("CMP_EQ",), failed)


def fixture(operations, *, layouts=records, enumerations=enum_rows, helpers=()):
    return binary_edition(operations, strings, intent=intent, records=layouts,
                          enumerations=enumerations, helpers=helpers)


def wire_fixture():
    return fixture((
        new_packet, text(0), set_content, store("packet"),
        load("packet"), new_ok, store("result"),
        load("packet"), text(1), set_content, pop,
        load("result"), is_ok, failed,
        load("result"), is_error, ("JMP_IF", "failed"),
        *check(load("result"), unwrap_ok, get_content, text(1)),
        text(2), text(3), ("STR_CONCAT",), new_error, store("error"),
        load("error"), is_error, failed,
        load("error"), is_ok, ("JMP_IF", "failed"),
        *check(load("error"), unwrap_error, text(4)),
        *check(sse_empty, new_batch, unwrap_batch, ("LEN",), zero),
        integer(99), ret, ("LABEL", "failed"), one, ret,
    ), layouts=(*records, (sse_event, sse_fields)), enumerations=(*enum_rows, *sse_schema))


def invalid_fixtures():
    other = ("NEW_STRUCT", "lookalike")
    wrong_schema = "nil::std::core::Result<lookalike,text>"
    for label, operations, error in (
        ("wrong-ok-record", (other, new_ok, pop), "manifest_syntax"),
        ("wrong-ok-text", (text(0), new_ok, pop), "manifest_syntax"),
        ("wrong-error-record", (new_packet, new_error, pop), "manifest_syntax"),
        ("wrong-ok-metadata", (new_packet, ("NEW_VARIANT", "Result::Ok", "1", schema, "text"), pop),
         "manifest_syntax"),
        ("wrong-error-test", (text(0), new_error, ("IS_VARIANT", "Result::Error", schema, packet), pop),
         "manifest_syntax"),
        ("wrong-unwrap-payload", (new_packet, new_ok, ("UNWRAP_VARIANT", "1", schema, "lookalike"), pop),
         "manifest_syntax"),
        ("wrong-tag", (new_packet, ("NEW_VARIANT", "Option::Some", "1", schema, packet), pop),
         "manifest_unsupported"),
        ("wrong-arity", (new_packet, ("NEW_VARIANT", "Result::Ok", "0", schema, packet), pop),
         "manifest_syntax"),
    ):
        yield label, fixture((*operations, *finish)), error
    for label, enumerations, error in (
        ("duplicate-packet-schema", (*enum_rows, *enum_rows), "manifest_syntax"),
        ("reversed-variants", ((schema, variants[::-1]),), "manifest_syntax"),
        ("wrong-schema-record", ((schema, (("Ok", "lookalike"), ("Error", "text"))),), "manifest_syntax"),
        ("wrong-schema-error", ((schema, (("Ok", packet), ("Error", "i64"))),), "manifest_syntax"),
        ("lookalike-schema", ((wrong_schema, (("Ok", "lookalike"), ("Error", "text"))),), "manifest_unsupported"),
    ):
        yield label, fixture(finish, enumerations=enumerations), error
    yield "missing-packet-record", fixture(finish, layouts=records[:1]), "manifest_unsupported"
    yield "cross-result-unwrap", fixture(
        (sse_empty, new_batch, unwrap_ok, pop, *finish),
        layouts=(*records, (sse_event, sse_fields)), enumerations=(*enum_rows, *sse_schema),
    ), "manifest_syntax"
    yield "cross-result-payload", fixture(
        (new_packet, ("NEW_VARIANT", "Result::Ok", "1", sse_batch, sse_array), pop, *finish),
        layouts=(*records, (sse_event, sse_fields)), enumerations=(*enum_rows, *sse_schema),
    ), "manifest_syntax"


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
    authored = args.fixtures / "accept-packet-v3.nil"
    control = args.fixtures / "complete-turn-v3.nil"
    require(authored.read_bytes().startswith(v3_header), "authored edition is not binary v3")
    args.output.mkdir(parents=True)

    def write(name, data):
        path = args.output / (name + ".nil")
        path.write_bytes(data)
        inputs.append(base.record_tool(path))
        return path

    wire = write("packet-result-wire", wire_fixture())
    results = {
        "authored_v3": pure_result(args, authored, "accept-packet", 98),
        "authored_text_sdk": sdk_result(args, args.fixtures / "accept-packet-text.nil", "accept-packet-text-sdk", 98),
        "wire_v3": pure_result(args, wire, "wire", 99),
        "prior_complete_turn": pure_result(args, control, "complete-turn", 98),
        "prior_complete_turn_text_sdk": sdk_result(
            args, args.fixtures / "complete-turn-text.nil", "complete-turn-text-sdk", 98,
        ),
    }
    for tool, production in ((args.previous_candidate, False), (args.previous_production_candidate, True)):
        label = "prior-complete-turn-35-production" if production else "prior-complete-turn-35-raw"
        receipt = invoke(tool, control, args.output, label, production=production, ceiling=0)
        require(receipt == results["prior_complete_turn"]["raw"], "profile 36 changed the completion control")
    negatives = [
        refused(args, path, "prior-profile-" + label, "manifest_unsupported", previous=True)
        for label, path in (("authored", authored), ("wire", wire))
    ]
    for label, data, error in invalid_fixtures():
        negatives.append(refused(args, write(label, data), label, error))
    for name, path in applications.items():
        negatives.append(refused(args, path, "antimatter-" + name, "manifest_limit"))

    faults = {}
    for label, operations in (
        ("unwrap-packet-from-error", (text(0), new_error, unwrap_ok, pop, *finish)),
        ("unwrap-text-from-ok", (new_packet, new_ok, unwrap_error, pop, *finish)),
    ):
        faults[label] = fault(args, write(label, fixture(operations)), label, "enum_shape")
    base.write_json(args.output / "inputs.json", inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "receipts.json", {"matched": results, "refusals": negatives, "faults": faults})
    summary = {
        "status": "bounded_v3_chat_packet_results_passed", "language_profile": 36,
        "sdk_revision": base.revision, "zero_service_v3_return_fixtures": 3,
        "pre_execution_boundary_refusals": len(negatives), "runtime_boundary_refusals": len(faults),
        "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_wire_has_both_independent_result_layouts(self):
        wire = wire_fixture()
        self.assertTrue(wire.startswith(v3_header))
        self.assertIn(schema.encode(), wire)
        self.assertIn(sse_batch.encode(), wire)
        self.assertIn(unwrap_error[0].encode(), wire)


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
        print(f"Binary NIL v3 chat packet Result qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
