#!/usr/bin/env python3
"""Qualify the nominal Chat_turn.events array field in binary NIL v3."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v3_byte_substring_proof import fault
from program_binary_v3_event_option_proof import event as sse_event, event_fields as sse_fields
from program_binary_v3_execution_proof import v3_header
from program_binary_v3_integer_text_proof import (
    binary_edition, interpreter_pin, pure_result, refused, sdk_result,
)
from program_binary_v3_proof import edition_pins, pinned
from program_binary_v3_text_from_byte_proof import integer
from program_binary_v5_proof import base, invoke, require

intent = "Check the nominal Antimatter chat event array field"
previous_inputs = {
    "accept-stream-array-field-text.nil": "4ca15292914bc86201bbc9cae5185a66dd48e1ae2fb82f8c350b4410ad7903cc",
    "accept-stream-array-field-v3.nil": "f7148f1a98287aeb50acb13d70a1f910a7fb870723b8440c77fee1d111fec7ea",
    "declared-record-array-v3.nil": "52bece4a89c695034edb84af3ceed06976ce5d3c087474fcb86878b900fb2241",
    "declared-text-array-v3.nil": "e32d091bc8c2bd938e07441772ff1bf19f309e2e1a8b622e196db150c9385f51",
    "verification.json": "165df49307bcebc6461261c8e53e84bf2a7359bd5cec5d48058c157c1693ccf1",
}
compiler_inputs = {
    "chat-event-arrays.matrix": "e725de12d7aa3c137ea288ecd164fe98776919169cc6427f4b52106379f6f3aa",
    "chat-packet.matrix": "9a97fcebd54e832ac6a53ebe7319bb17ba76cbd8e5b72d613e5267ba96c6cdca",
    "chat-event-arrays-v3.nil": "d8ceb7069e80d8f49de096b111a303aa6e6cd4cedb9aee1dbea236ee29c06c46",
    "chat-event-arrays-text.nil": "e429b10bba661323d733a46391dedcfad3972fbd4d6e922216a3a18e9de06e81",
    "reference-verification.json": "eb75e6a17973ef8ecbab2fe4d27fc278fbd8e6f4c1b04f4ab944062f578f8d61",
}
event = "antimatter::local_chat::Chat_event"
turn = "antimatter::local_chat::Chat_turn"
event_array = f"array<{event}>"
event_fields = (("kind", "String"), ("content", "String"))
turn_fields = (("events", event_array),)
records = ((turn, turn_fields), (event, event_fields))
values = ("delta", "first", "done", "é🙂", "neighbor", "updated")
new_turn = ("NEW_STRUCT", turn)
new_event = ("NEW_STRUCT", event)
empty = ("NEW_ARRAY_LITERAL", "0", event)
get_events = ("GET_FIELD", "events")
set_events = ("SET_FIELD", "events")
get_content = ("GET_FIELD", "content")
set_content = ("SET_FIELD", "content")
append = ("CALL", "array__push", "2")
length = ("LEN",)
index = ("GET_INDEX",)
pop = ("POP",)
ret = ("RET",)
zero = integer(0)
one = integer(1)
finish = (zero, ret)


def push_text(index):
    return ("PUSH_CONST_STR", f"S{index}")


def load(name):
    return ("LOAD_LOCAL", name)


def store(name):
    return ("STORE_LOCAL", name)


def check(*operands):
    return (*operands, ("CMP_EQ",), ("JMP_IF_NOT", "failed"))


def fixture(instructions, *, layouts=records, helpers=()):
    return binary_edition(instructions, values, intent=intent, records=layouts, helpers=helpers)


def wire_fixture():
    current = (load("current"), get_events)
    first = (*current, zero, index)
    return fixture((
        new_turn, new_event, push_text(0), ("SET_FIELD", "kind"), push_text(1), set_content,
        ("NEW_ARRAY_LITERAL", "1", event), set_events, store("current"),
        *current, store("alias"),
        push_text(4), ("NEW_ARRAY_LITERAL", "1", "text"), store("neighbor"),
        *current, new_event, push_text(2), ("SET_FIELD", "kind"), push_text(3), set_content, append,
        *check(load("alias"), length, integer(2)),
        load("alias"), zero, index, push_text(5), set_content, pop,
        *check(*first, get_content, push_text(5)),
        *check(*current, one, index, ("GET_FIELD", "kind"), push_text(2)),
        *check(*current, one, index, get_content, push_text(3)),
        load("current"), empty, set_events, pop,
        *check(*current, length, zero),
        *check(load("alias"), length, integer(2)),
        *check(load("alias"), zero, index, get_content, push_text(5)),
        *check(load("neighbor"), zero, index, push_text(4)),
        integer(96), ret, ("LABEL", "failed"), one, ret,
    ))


def capacity_fixture(count):
    current = (load("current"), get_events)
    return fixture((
        new_turn, empty, set_events, store("current"),
        new_event, push_text(1), set_content, store("item"),
        integer(count), store("remaining"), ("LABEL", "append_more"),
        *current, load("item"), append,
        load("remaining"), one, ("SUB", "i64"), store("remaining"),
        load("remaining"), zero, ("CMP_GT",), ("JMP_IF", "append_more"),
        *check(*current, length, integer(1024)),
        *check(*current, integer(1023), index, get_content, push_text(1)),
        integer(97), ret, ("LABEL", "failed"), one, ret,
    ))


def invalid_fixtures():
    neighbor = (*records, (sse_event, sse_fields), ("lookalike", event_fields))
    other = ("NEW_STRUCT", "lookalike")
    for name, operations, error in (
        ("wrong-sse-array-field", (new_turn, ("NEW_ARRAY_LITERAL", "0", sse_event), set_events, pop),
         "manifest_syntax"),
        ("wrong-text-array-field", (new_turn, ("NEW_ARRAY_LITERAL", "0", "text"), set_events, pop),
         "manifest_syntax"),
        ("wrong-event-literal", (other, ("NEW_ARRAY_LITERAL", "1", event), pop), "manifest_syntax"),
        ("wrong-event-append", (new_turn, empty, set_events, get_events, other, append), "manifest_syntax"),
        ("wrong-index-kind", (new_turn, empty, set_events, get_events, push_text(0), index, pop),
         "manifest_syntax"),
        ("record-array-set-index", (empty, zero, new_event, ("SET_INDEX",)), "manifest_unsupported"),
        ("lookalike-array", (("NEW_ARRAY_LITERAL", "0", "lookalike"), pop), "manifest_unsupported"),
    ):
        yield name, fixture((*operations, *finish), layouts=neighbor), error
    for name, layouts, error in (
        ("wrong-field-name", ((turn, (("other", event_array),)), (event, event_fields)), "manifest_syntax"),
        ("wrong-record-owner", (("other_turn", turn_fields), (event, event_fields)), "manifest_syntax"),
        ("missing-element-record", ((turn, turn_fields),), "manifest_unsupported"),
    ):
        yield name, fixture(finish, layouts=layouts), error
    yield "array-return-signature", fixture(
        finish, helpers=(("returns_events", event_array, (empty, ret)),),
    ), "manifest_syntax"


def qualification(args):
    inputs = [pinned(args.sdk, interpreter_pin)]
    inputs.extend(base.record_tool(path) for path in (
        args.candidate, args.production_candidate, args.previous_candidate, args.previous_production_candidate,
        Path(__file__).resolve(),
    ))
    for name, digest in compiler_inputs.items():
        inputs.append(pinned(args.fixtures / name, digest))
    previous = args.fixtures / "previous"
    for name, digest in previous_inputs.items():
        inputs.append(pinned(previous / name, digest))
    authored = args.fixtures / "chat-event-arrays-v3.nil"
    integrated = previous / "accept-stream-array-field-v3.nil"
    declared = previous / "declared-record-array-v3.nil"
    require(authored.read_bytes().startswith(v3_header), "authored edition is not binary v3")
    applications = {}
    for name, (_, _, digest, _) in edition_pins.items():
        path = args.bundle / f"{name}.nil"
        inputs.append(pinned(path, digest))
        applications[name] = path
    args.output.mkdir(parents=True)

    def write(name, content):
        path = args.output / (name + ".nil")
        path.write_bytes(content)
        inputs.append(base.record_tool(path))
        return path

    wire = write("array-field-wire", wire_fixture())
    capacity = write("array-field-capacity", capacity_fixture(1024))
    control = previous / "declared-text-array-v3.nil"
    outcomes = {
        "authored_v3": pure_result(args, authored, "authored", 95),
        "authored_text_sdk": sdk_result(args, args.fixtures / "chat-event-arrays-text.nil", "authored-text-sdk", 95),
        "integrated_v3": pure_result(args, integrated, "integrated", 94),
        "integrated_text_sdk": sdk_result(args, previous / "accept-stream-array-field-text.nil",
                                          "integrated-text-sdk", 94),
        "declaration": pure_result(args, declared, "declaration", 94),
        "wire_v3": pure_result(args, wire, "wire", 96),
        "at_capacity": pure_result(args, capacity, "at-capacity", 97),
        "prior_text_control": pure_result(args, control, "prior-text-control", 94),
    }
    for tool, production in ((args.previous_candidate, False), (args.previous_production_candidate, True)):
        label = "prior-text-34-production" if production else "prior-text-34-raw"
        receipt = invoke(tool, control, args.output, label, production=production, ceiling=0)
        require(receipt == outcomes["prior_text_control"]["raw"], "profile 35 changed the text-array control")
    negatives = [
        refused(args, path, "prior-profile-" + label, "manifest_syntax", previous=True)
        for label, path in (("authored", authored), ("integrated", integrated), ("declaration", declared),
                            ("wire", wire))
    ]
    for label, data, error in invalid_fixtures():
        negatives.append(refused(args, write(label, data), label, error))
    for name, path in applications.items():
        negatives.append(refused(args, path, "antimatter-" + name, "manifest_limit"))

    faults = {}
    for label, operations, error in (
        ("unset-array-field", (new_turn, get_events, pop, *finish), "record_uninitialized"),
        ("negative-record-index", (new_turn, empty, set_events, get_events, integer(-1), index, pop, *finish),
         "array_bounds"),
        ("empty-record-index", (new_turn, empty, set_events, get_events, zero, index, pop, *finish),
         "array_bounds"),
    ):
        faults[label] = fault(args, write(label, fixture(operations)), label, error)
    exhausted = write("array-field-exhausted", capacity_fixture(1025))
    faults["array_capacity"] = fault(args, exhausted, "array-field-exhausted", "array_limit")

    base.write_json(args.output / "inputs.json", inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "receipts.json", {"matched": outcomes, "refusals": negatives, "faults": faults})
    summary = {
        "status": "bounded_v3_chat_event_arrays_passed", "language_profile": 35,
        "sdk_revision": base.revision, "zero_service_v3_return_fixtures": 6,
        "pre_execution_boundary_refusals": len(negatives), "runtime_boundary_refusals": len(faults),
        "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_wire_declares_the_exact_nominal_element_and_field(self):
        fixture = wire_fixture()
        self.assertTrue(fixture.startswith(v3_header))
        self.assertIn(event_array.encode(), fixture)
        self.assertIn(set_events[0].encode(), fixture)
        self.assertIn(get_events[0].encode(), fixture)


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
        print(f"Binary NIL v3 chat event array qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
