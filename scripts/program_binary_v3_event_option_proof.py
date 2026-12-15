#!/usr/bin/env python3
"""Qualify the SSE event Option and its typed operations in binary NIL v3."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v3_execution_proof import fixtures as execution_fixtures, v3_header
from program_binary_v3_integer_text_proof import binary_edition, interpreter_pin, pure_result, refused, sdk_result
from program_binary_v3_proof import edition_pins, pinned
from program_binary_v5_proof import base, invoke, require

intent = "Check the nominal SSE event Option and its record payload"
compiler_inputs = {
    "sse-dispatch.matrix": "07b8670487d3612005fbdcd20452165a19aa8e2da438d9a5477032e4af579798",
    "text-helpers.ny": "6c6cf70f29945fbd27565252e32a17c2654bc45e428d83d818c21b5d4181761d",
    "option.ny": "ccf4982b44825a46f04fc063c9e3de4e16062fa5d0c622fc50fec187172e5a3a",
    "sse-dispatch-v3.nil": "d5b39ff755d253d6701f364406b3a380c969962938c8c47638b6cad957fea836",
    "sse-dispatch-text.nil": "e4cc084839b5fda7a71031d44c203299794d0441ef209e24cc5d28d5dccc1b82",
}
event = "nilweb::http::sse::sse_event"
option = f"nil::std::core::Option<{event}>"
standalone_alias = "nilweb::http::sse::Option_nilweb__http__sse__sse_event_"
application_alias = "antimatter::main::Option_nilweb__http__sse__sse_event_"
variants = (("Some", event), ("None", ""))
schema = ((option, variants),)
event_fields = (("name", "text"), ("data", "text"), ("last_event_id", "text"))
new_none = ("NEW_VARIANT", "Option::None", "0", option, "void")
new_some = ("NEW_VARIANT", "Option::Some", "1", option, event)
is_none = ("IS_VARIANT", "Option::None", option, "void")
is_some = ("IS_VARIANT", "Option::Some", option, event)
unwrap = ("UNWRAP_VARIANT", "1", option, event)
zero = ("PUSH_CONST", "0")
text0 = ("PUSH_CONST_STR", "S0")


def edition(instructions, enums=schema, *, records=((event, event_fields),)):
    return binary_edition(instructions, ("event", "é🙂", "id"), intent=intent,
                          records=records, enumerations=enums)


def wire_fixture(alias=None):
    enums = schema if alias is None else (*schema, (alias, variants), (alias, variants))
    return edition((
        new_none, ("STORE_LOCAL", "empty"),
        ("LOAD_LOCAL", "empty"), is_none, ("JMP_IF_NOT", "failed"),
        ("LOAD_LOCAL", "empty"), is_some, ("JMP_IF", "failed"),
        ("NEW_STRUCT", event), text0, ("SET_FIELD", "name"),
        ("PUSH_CONST_STR", "S1"), ("SET_FIELD", "data"),
        ("PUSH_CONST_STR", "S2"), ("SET_FIELD", "last_event_id"),
        ("STORE_LOCAL", "event"), ("LOAD_LOCAL", "event"), new_some, ("STORE_LOCAL", "result"),
        ("LOAD_LOCAL", "result"), is_none, ("JMP_IF", "failed"),
        ("LOAD_LOCAL", "result"), is_some, ("JMP_IF_NOT", "failed"),
        ("LOAD_LOCAL", "event"), ("PUSH_CONST_STR", "S2"), ("SET_FIELD", "name"), ("POP",),
        ("LOAD_LOCAL", "result"), unwrap, ("STORE_LOCAL", "payload"),
        ("LOAD_LOCAL", "payload"), ("GET_FIELD", "name"), ("PUSH_CONST_STR", "S2"), ("CMP_EQ",),
        ("JMP_IF_NOT", "failed"),
        ("LOAD_LOCAL", "payload"), ("GET_FIELD", "data"), ("PUSH_CONST_STR", "S1"), ("CMP_EQ",),
        ("JMP_IF_NOT", "failed"),
        ("PUSH_CONST", "87"), ("RET",), ("LABEL", "failed"), ("PUSH_CONST", "1"), ("RET",),
    ), enums)


def qualification(args):
    inputs = [pinned(args.sdk, interpreter_pin), pinned(args.meter, execution_fixtures["authored-meter"][1])]
    inputs.extend(base.record_tool(path) for path in (
        args.candidate, args.production_candidate, args.previous_candidate, args.previous_production_candidate,
        Path(__file__).resolve(),
    ))
    for name, digest in compiler_inputs.items():
        inputs.append(pinned(args.fixtures / name, digest))
    authored = args.fixtures / "sse-dispatch-v3.nil"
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

    wire = write("event-option-wire", wire_fixture())
    standalone = write("sdk-alias-wire", wire_fixture(standalone_alias))
    application = write("application-alias-wire", wire_fixture(application_alias))
    outcomes = {
        "authored_v3": pure_result(args, authored, "authored", 86),
        "authored_text_sdk": sdk_result(args, args.fixtures / "sse-dispatch-text.nil", "authored-text-sdk", 86),
        "wire_v3": pure_result(args, wire, "wire", 87),
        "sdk_alias_v3": pure_result(args, standalone, "sdk-alias", 87),
        "application_alias_v3": pure_result(args, application, "application-alias", 87),
    }
    negatives = [
        refused(args, authored, "prior-profile-authored", "manifest_unsupported", previous=True),
        refused(args, wire, "prior-profile-wire", "manifest_unsupported", previous=True),
        refused(args, args.meter, "console-ceiling", "manifest_ceiling"),
    ]
    meter = invoke(args.production_candidate, args.meter, args.output, "console-permitted", production=True)
    prior_meter = invoke(args.previous_production_candidate, args.meter, args.output,
                         "prior-console-permitted", production=True)
    require(meter == prior_meter and meter["result"] == 7 and meter["output_hex"] == b"meter\n21\n".hex(),
            "profile 29 changed the console service")
    outcomes["console_permitted"] = meter

    for name, enums, error in (
        ("wrong-schema-name", (("Option<i64>", (("Some", "i64"), ("None", ""))),), "manifest_unsupported"),
        ("wrong-schema-payload", ((option, (("Some", "i64"), ("None", ""))),), "manifest_syntax"),
        ("reversed-schema-variants", ((option, variants[::-1]),), "manifest_syntax"),
        ("duplicate-canonical", (*schema, *schema), "manifest_syntax"),
        ("alias-without-canonical", ((standalone_alias, variants),), "manifest_syntax"),
        ("mismatched-alias", (*schema, (standalone_alias, variants), (standalone_alias, variants[::-1])),
         "manifest_syntax"),
        ("mixed-aliases", (*schema, (standalone_alias, variants), (application_alias, variants)),
         "manifest_syntax"),
        ("too-many-rows", (*schema, *((standalone_alias, variants),) * 3), "manifest_limit"),
    ):
        path = write(name, edition((zero, ("RET",)), enums))
        negatives.append(refused(args, path, name, error))

    for name, operations, error in (
        ("missing-option-layout", (new_none, ("POP",)), "manifest_unsupported"),
        ("wrong-some-value", (text0, new_some, ("POP",)), "manifest_syntax"),
        ("wrong-test-value", (zero, is_some, ("POP",)), "manifest_syntax"),
        ("wrong-unwrap-value", (text0, unwrap, ("POP",)), "manifest_syntax"),
        ("wrong-none-arity", (("NEW_VARIANT", "Option::None", "1", option, "void"), ("POP",)),
         "manifest_syntax"),
        ("wrong-some-tag", (("NEW_VARIANT", "Option::Other", "1", option, event), ("POP",)),
         "manifest_unsupported"),
        ("unit-extraction", (new_none, ("UNWRAP_VARIANT", "0", option, "void")), "manifest_syntax"),
        ("alias-operation", (("NEW_VARIANT", "Option::None", "0", standalone_alias, "void"), ("POP",)),
         "manifest_unsupported"),
    ):
        enums = () if name == "missing-option-layout" else (*schema, (standalone_alias, variants),
                                                            (standalone_alias, variants))
        path = write(name, edition((*operations, zero, ("RET",)), enums))
        negatives.append(refused(args, path, name, error))
    wrong_nominal = write("wrong-nominal-payload", edition(
        (("NEW_STRUCT", "other_event"), new_some, ("POP",), zero, ("RET",)),
        records=((event, event_fields), ("other_event", event_fields)),
    ))
    negatives.append(refused(args, wrong_nominal, "wrong-nominal-payload", "manifest_syntax"))
    for name, path in applications.items():
        negatives.append(refused(args, path, "antimatter-" + name, "manifest_limit"))

    invalid_extract = write("wrong-active-variant", edition((new_none, unwrap, ("POP",), zero, ("RET",))))
    raw = invoke(args.candidate, invalid_extract, args.output, "wrong-active-variant-raw", ceiling=0)
    production = invoke(args.production_candidate, invalid_extract, args.output, "wrong-active-variant-production",
                        production=True, ceiling=0)
    require(raw == production and raw["status"] == "execution_refused" and raw["error"] == "enum_shape"
            and raw["result"] is None and raw["instructions"] > 0 and raw["output_hex"] == ""
            and raw["console_calls"] == raw["output_bytes"] == 0, "wrong active variant did not fault")
    base.write_json(args.output / "inputs.json", inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "receipts.json", {
        "matched": outcomes, "refusals": negatives, "faults": {"wrong_active_variant": raw},
    })
    summary = {
        "status": "bounded_v3_event_option_passed", "language_profile": 29,
        "sdk_revision": base.revision, "zero_service_v3_fixtures": 4,
        "pre_execution_boundary_refusals": len(negatives), "runtime_boundary_refusals": 1,
        "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_wire_fixtures_cover_both_observed_aliases(self):
        canonical = wire_fixture()
        self.assertTrue(canonical.startswith(v3_header))
        for alias in (standalone_alias, application_alias):
            self.assertNotIn(alias.encode(), canonical)
            self.assertEqual(wire_fixture(alias).count(alias.encode()), 2)
        self.assertEqual(canonical.count(b"IS_VARIANT"), 4)
        self.assertEqual(canonical.count(b"UNWRAP_VARIANT"), 1)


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
        print(f"Binary NIL v3 SSE event Option qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
