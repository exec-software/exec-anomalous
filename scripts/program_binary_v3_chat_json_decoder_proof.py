#!/usr/bin/env python3
"""Qualify the retained Antimatter JSON chat decoder in binary NIL v3."""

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
from program_binary_v3_text_from_byte_proof import integer
from program_binary_v5_proof import base, invoke, require

intent = "Check the nominal JSON decoder choices and signed decimal conversion"
compiler_inputs = {
    "decode-chat-packet.matrix": "bae1f047e6cb8fdbf21141d96bed69047d5320b02092c309f70ddff96d0cf5d1",
    "preferences.matrix": "c7071a63dfbb43f7154d6dc52ff025bf3ab851714201b5236eb77f69e5918fb3",
    "convert.ny": "01e6606546bc5736a2a648e1ada5767800f0ea48b0a81c33a4d7d0e124bc5f92",
    "nildata.ny": "4ca25193c9a69a227dc78ceb89679639d07d4f7bbf8fc1241f481299b4cbb27d",
    "option.ny": "ccf4982b44825a46f04fc063c9e3de4e16062fa5d0c622fc50fec187172e5a3a",
    "result.ny": "fffaa13e10caa68e7ec29948a2c1f08d12a3eae1dbdfaeb04a16a97d88a08386",
    "decode-chat-packet-v3.nil": "26a47da54384b6a354afb5aec0131f34c7e28853bcf620c119235ed18bfe7176",
    "decode-chat-packet-text.nil": "77c7e862a210af4ad44b0d270b361b4fa413ccc4770038df6da9f9a9cccfdac0",
    "convert-replies.ny": "af28db781d6db9efc0a9fefacd488e74a2ea744a431d01398a6ecd4a512b97c5",
    "convert-replies-v3.nil": "89153dbe70056324cac1bde4bc62b31a4c47687b7356a89678049d1b11a58bd7",
    "convert-replies-text.nil": "039ce485896bdf0a472a5b6e10645b0cf691e3dce9fbb81a87d38c580648fa9c",
    "convert-direct-v3.nil": "b2e6d51079ccf8ad899af25f695c0e131e43c04a5b82408bf32cd82e837ab8bd",
    "decimal-result-schema-v3.nil": "bd05ce610bbb543659cdb43ce60bace4e9b585165158645d5fac48f97378b43d",
    "decoder-next-verification.json": "89780edf8ad628dbf4776773859e59ffb2c399dba3606050bd0470849d59a974",
    "nildata-control-v3.nil": "de428ef89ceec8cecf269a66984cda4231803d21947dd4076a41356db789eddf",
    "diagnostic/decode-and-accept-bounded-v3.nil": "b5db16410fde74cf5015550cccf9a4cf6a8c78c089f4177ff4a64eedcc772a86",
    "diagnostic/decode-and-accept-bounded-text.nil": "39c9a075d9152fe54ea0c5f42268a3f785d5e6fc9b3a72c44dd9ecdba8d36b58",
    "diagnostic/convert-edge-v3.nil": "099ec18bd6b0b5f041f6afbf5f063941dfeaff3fe16f90b3d5b44c15a23ecd60",
    "diagnostic/convert-edge-text.nil": "7e4e741186d5c9fe8f3540191566a2acd49cab500ed323d8ce77e321c2d0f102",
    "diagnostic/followup-verification.json": "16dda997851367af31d9ec3290a0d15067ac18ec26c385cc695448802b6e023a",
}
value = "nil::std::nildata::Value"
value_option = f"nil::std::core::Option<{value}>"
value_option_alias = "antimatter::chat_protocol::Option_nil__std__nildata__Value_"
optional_result = f"nil::std::core::Result<{value_option},text>"
integer_result = "nil::std::core::Result<i64,text>"
boolean_result = "nil::std::core::Result<bool,text>"
option_rows = (("Some", value), ("None", ""))
records = ((value, (("encoded", "String"),)),)
layouts = (
    (integer_result, (("Ok", "i64"), ("Error", "text"))),
    (boolean_result, (("Ok", "bool"), ("Error", "text"))),
    (optional_result, (("Ok", value_option), ("Error", "text"))),
    (value_option, option_rows),
)
strings = (
    "+0008", " 8", "convert.try_to_i64: value contains a digit outside the requested base",
    '"before"', '"after"',
)
convert = ("INTEROP_CALL", "intrinsic", "convert.try_to_i64", "1", integer_result)
new_value = ("NEW_STRUCT", value)
new_some = ("NEW_VARIANT", "Option::Some", "1", value_option, value)
new_none = ("NEW_VARIANT", "Option::None", "0", value_option, "void")
new_option_ok = ("NEW_VARIANT", "Result::Ok", "1", optional_result, value_option)
unwrap_option_ok = ("UNWRAP_VARIANT", "1", optional_result, value_option)
unwrap_some = ("UNWRAP_VARIANT", "1", value_option, value)
new_boolean_ok = ("NEW_VARIANT", "Result::Ok", "1", boolean_result, "bool")
unwrap_boolean = ("UNWRAP_VARIANT", "1", boolean_result, "bool")
zero = integer(0)
one = integer(1)
ret = ("RET",)
pop = ("POP",)
finish = (zero, ret)
failed = ("JMP_IF_NOT", "failed")


def text(index):
    return ("PUSH_CONST_STR", f"S{index}")


def check(*operations):
    return (*operations, ("CMP_EQ",), failed)


def fixture(operations, *, types=layouts, declared=records):
    return binary_edition(operations, strings, intent=intent, records=declared, enumerations=types)


def wire_fixture():
    packet = ("LOAD_LOCAL", "packet")
    return fixture((
        *check(text(0), convert, ("UNWRAP_VARIANT", "1", integer_result, "i64"), integer(8)),
        *check(text(1), convert, ("UNWRAP_VARIANT", "1", integer_result, "text"), text(2)),
        one, ("CAST", "bool"), new_boolean_ok, unwrap_boolean, failed,
        new_value, text(3), ("SET_FIELD", "encoded"), ("STORE_LOCAL", "packet"),
        packet, new_some, new_option_ok, ("STORE_LOCAL", "result"),
        packet, text(4), ("SET_FIELD", "encoded"), pop,
        *check(("LOAD_LOCAL", "result"), unwrap_option_ok, unwrap_some, ("GET_FIELD", "encoded"), text(4)),
        new_none, new_option_ok, unwrap_option_ok, ("IS_VARIANT", "Option::None", value_option, "void"), failed,
        integer(104), ret, ("LABEL", "failed"), one, ret,
    ), types=(*layouts, (value_option_alias, option_rows), (value_option_alias, option_rows)))


def invalid_fixtures():
    for label, operations, error in (
        ("integer-to-convert", (zero, convert, pop), "manifest_syntax"),
        ("wrong-convert-result", (text(0), (*convert[:-1], boolean_result), pop), "manifest_unsupported"),
        ("wrong-convert-arity", (text(0), (*convert[:3], "2", integer_result), pop), "manifest_unsupported"),
        ("wrong-bool-payload", (one, new_boolean_ok, pop), "manifest_syntax"),
        ("wrong-nested-payload", (new_value, new_option_ok, pop), "manifest_syntax"),
    ):
        yield label, fixture((*operations, *finish)), error
    for label, types, declared, error in (
        ("boolean-schema-as-i64", ((boolean_result, (("Ok", "i64"), ("Error", "text"))),),
         records, "manifest_syntax"),
        ("missing-value-option", (layouts[2],), records, "manifest_unsupported"),
        ("alias-without-canonical", ((value_option_alias, option_rows),), records, "manifest_syntax"),
        ("alias-record-collision", (*layouts, (value_option_alias, option_rows)),
         (*records, (value_option_alias, ())), "manifest_syntax"),
        ("wrong-alias-owner", (*layouts, ("example::Option_nil__std__nildata__Value_", option_rows)),
         records, "manifest_unsupported"),
        ("mixed-alias-owners", (*layouts, (value_option_alias, option_rows),
                                ("antimatter::main::Option_nil__std__nildata__Value_", option_rows)),
         records, "manifest_syntax"),
        ("over-alias-limit", (*layouts, *((value_option_alias, option_rows),) * 5),
         records, "manifest_limit"),
        ("alias-payload-mismatch", (*layouts, (value_option_alias, (("Some", "text"), ("None", "")))),
         records, "manifest_syntax"),
    ):
        yield label, fixture(finish, types=types, declared=declared), error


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
    decoder = args.fixtures / "decode-chat-packet-v3.nil"
    convert_cases = args.fixtures / "convert-replies-v3.nil"
    control = args.fixtures / "nildata-control-v3.nil"
    diagnostic = args.fixtures / "diagnostic"
    require(decoder.read_bytes().startswith(v3_header), "decoder edition is not binary v3")
    args.output.mkdir(parents=True)

    def write(name, data):
        path = args.output / (name + ".nil")
        path.write_bytes(data)
        inputs.append(base.record_tool(path))
        return path

    wire = write("decoder-choices-wire", wire_fixture())
    results = {
        "decoder_v3": pure_result(args, decoder, "decoder", 99),
        "decoder_text_sdk": sdk_result(args, args.fixtures / "decode-chat-packet-text.nil", "decoder-text-sdk", 99),
        "conversion_v3": pure_result(args, convert_cases, "conversion", 101),
        "conversion_text_sdk": sdk_result(args, args.fixtures / "convert-replies-text.nil", "conversion-text-sdk", 101),
        "conversion_schema": pure_result(args, args.fixtures / "decimal-result-schema-v3.nil", "conversion-schema", 101),
        "combined_v3": pure_result(args, diagnostic / "decode-and-accept-bounded-v3.nil", "combined", 102),
        "combined_text_sdk": sdk_result(args, diagnostic / "decode-and-accept-bounded-text.nil", "combined-text-sdk", 102),
        "conversion_edges_v3": pure_result(args, diagnostic / "convert-edge-v3.nil", "conversion-edges", 103),
        "conversion_edges_text_sdk": sdk_result(args, diagnostic / "convert-edge-text.nil", "conversion-edges-text-sdk", 103),
        "wire_v3": pure_result(args, wire, "wire", 104),
        "prior_nildata_control": pure_result(args, control, "nildata-control", 99),
    }
    for tool, production in ((args.previous_candidate, False), (args.previous_production_candidate, True)):
        label = "prior-nildata-37-production" if production else "prior-nildata-37-raw"
        receipt = invoke(tool, control, args.output, label, production=production, ceiling=0)
        require(receipt == results["prior_nildata_control"]["raw"], "profile 38 changed the NILData control")
    negatives = [
        refused(args, decoder, "prior-profile-decoder", "manifest_limit", previous=True),
        refused(args, convert_cases, "prior-profile-conversion", "manifest_unsupported", previous=True),
        refused(args, args.fixtures / "convert-direct-v3.nil", "undeclared-conversion-result", "manifest_unsupported"),
    ]
    for label, data, error in invalid_fixtures():
        negatives.append(refused(args, write(label, data), label, error))
    for name, path in applications.items():
        negatives.append(refused(args, path, "antimatter-" + name, "manifest_limit"))

    faults = {}
    for label, operations in (
        ("nested-none-unwrap", (new_none, new_option_ok, unwrap_option_ok, unwrap_some, pop, *finish)),
        ("boolean-error-unwrap", (text(2), ("NEW_VARIANT", "Result::Error", "1", boolean_result, "text"),
                                  unwrap_boolean, pop, *finish)),
    ):
        faults[label] = fault(args, write(label, fixture(operations)), label, "enum_shape")
    base.write_json(args.output / "inputs.json", inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "receipts.json", {"matched": results, "refusals": negatives, "faults": faults})
    summary = {
        "status": "bounded_v3_chat_json_decoder_passed", "language_profile": 38,
        "sdk_revision": base.revision, "zero_service_v3_return_fixtures": 7,
        "pre_execution_boundary_refusals": len(negatives), "runtime_boundary_refusals": len(faults),
        "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_wire_carries_typed_conversion_and_nested_option(self):
        wire = wire_fixture()
        self.assertTrue(wire.startswith(v3_header))
        self.assertIn(convert[2].encode(), wire)
        self.assertIn(optional_result.encode(), wire)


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
        print(f"Binary NIL v3 chat JSON decoder qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
