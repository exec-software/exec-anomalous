#!/usr/bin/env python3
"""Qualify the retained Antimatter JSON-over-SSE pipeline in binary NIL v3."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v3_integer_text_proof import (
    binary_edition, interpreter_pin, pure_result, refused, sdk_result, wire_string,
)
from program_binary_v3_proof import edition_pins, pinned
from program_binary_v5_proof import base, invoke, require

fixtures = {
    "genuine-json-sse-v3.nil": "9733cc135e5e17382baecfafee38062672097bfe651dc669b441da32b5be48d4",
    "genuine-json-sse-text.nil": "8ddaeb576e1cb12f6b7f7a6707b0370d99905faa8de4268ccf0c864cb1f7d37f",
    "genuine-json-sse-verification.json": "ce971cb160aa95ff592f3ae35f9dadeee6fa7238d2a720acf5ed8207d2eee06f",
    "local-chat.matrix": "b405430d84f5803a61f4ca3b72471a7e4f23cd24d2e1e7fcff5f7530a855c992",
    "compact-control-v3.nil": "b5db16410fde74cf5015550cccf9a4cf6a8c78c089f4177ff4a64eedcc772a86",
    "compact-control-text.nil": "39c9a075d9152fe54ea0c5f42268a3f785d5e6fc9b3a72c44dd9ecdba8d36b58",
}
completion_fixtures = {
    "genuine-json-sse-completion-v3.nil": "ea8ba173330a9471970863067d46ff53f27e3fe03fffb65faa4affcd0950e628",
    "genuine-json-sse-completion-text.nil": "1a0503a7bef22bb65b7436eebbc8d452c3a56476e84215197f35607ee1e9797e",
    "local-chat.matrix": "4190e09f85a33baa72573ba294a220da36622af315b8c1e56f5eb8a88d55ddd9",
}
wire_limit = 128 * 1024
decoded_limit = 160 * 1024
function_limit = 80
block_limit = 512
intent = "Check the binary v3 JSON-over-SSE edition bounds"
success = (("PUSH_CONST", "106"), ("RET",))


def padded_edition(length):
    empty = binary_edition(success, ("",), intent=intent)
    return binary_edition(success, ("q" * (length - len(empty)),), intent=intent)


def function_edition(count):
    helpers = tuple((f"helper_{index}", "void", (("RET",),)) for index in range(count - 1))
    return binary_edition(success, intent=intent, helpers=helpers)


def block_edition(count):
    # The entry, each conditional fallthrough and the common target are block starts.
    branches = (("PUSH_CONST", "0"), ("CAST", "bool"), ("JMP_IF", "done")) * (count - 2)
    return binary_edition((*branches, *success, ("LABEL", "done"), *success), intent=intent)


def escaping_edition(length):
    # Every backslash takes two bytes in the lowered quoted literal.
    return binary_edition(success, ("\\" * length,), intent=intent)


def qualification(args):
    inputs = [pinned(args.sdk, interpreter_pin)]
    inputs.extend(base.record_tool(path) for path in (
        args.candidate, args.production_candidate, args.previous_candidate,
        args.previous_production_candidate, Path(__file__).resolve(),
    ))
    inputs.extend(pinned(args.fixtures / name, digest) for name, digest in fixtures.items())
    if args.completion_fixtures is not None:
        inputs.extend(pinned(args.completion_fixtures / name, digest)
                      for name, digest in completion_fixtures.items())
    applications = {}
    for name, (_, _, digest, _) in edition_pins.items():
        path = args.bundle / f"{name}.nil"
        inputs.append(pinned(path, digest))
        applications[name] = path
    args.output.mkdir(parents=True)

    def write(name, data):
        path = args.output / f"{name}.nil"
        path.write_bytes(data)
        inputs.append(base.record_tool(path))
        return path

    genuine = args.fixtures / "genuine-json-sse-v3.nil"
    compact = args.fixtures / "compact-control-v3.nil"
    decoded_above_previous = write("decoded-above-previous", escaping_edition(40 * 1024))
    functions_above_previous = write("functions-above-previous", function_edition(65))
    blocks_above_previous = write("blocks-above-previous", block_edition(257))
    results = {
        "genuine_v3": pure_result(args, genuine, "genuine", 104),
        "genuine_text_sdk": sdk_result(args, args.fixtures / "genuine-json-sse-text.nil",
                                       "genuine-text-sdk", 104),
        "compact_v3": pure_result(args, compact, "compact", 102),
        "compact_text_sdk": sdk_result(args, args.fixtures / "compact-control-text.nil",
                                       "compact-text-sdk", 102),
        "wire_limit": pure_result(args, write("wire-limit", padded_edition(wire_limit)), "wire-limit", 106),
        "function_limit": pure_result(args, write("function-limit", function_edition(function_limit)),
                                      "function-limit", 106),
        "block_limit": pure_result(args, write("block-limit", block_edition(block_limit)), "block-limit", 106),
        "decoded_above_previous": pure_result(args, decoded_above_previous, "decoded-above-previous", 106),
        "functions_above_previous": pure_result(args, functions_above_previous, "functions-above-previous", 106),
        "blocks_above_previous": pure_result(args, blocks_above_previous, "blocks-above-previous", 106),
    }
    if args.completion_fixtures is not None:
        completion = args.completion_fixtures / "genuine-json-sse-completion-v3.nil"
        completion_text = args.completion_fixtures / "genuine-json-sse-completion-text.nil"
        results["completion_v3"] = pure_result(args, completion, "completion", 105)
        results["completion_text_sdk"] = sdk_result(args, completion_text, "completion-text-sdk", 105)
    for tool, production in ((args.previous_candidate, False), (args.previous_production_candidate, True)):
        name = "compact-profile-38-production" if production else "compact-profile-38-raw"
        receipt = invoke(tool, compact, args.output, name, production=production, ceiling=0)
        require(receipt == results["compact_v3"]["raw"], "profile 39 changed the compact control")
    negatives = [
        refused(args, genuine, "genuine-profile-38", "manifest_limit", previous=True),
        refused(args, decoded_above_previous, "decoded-profile-38", "manifest_output", previous=True),
        refused(args, functions_above_previous, "functions-profile-38", "manifest_limit", previous=True),
        refused(args, blocks_above_previous, "blocks-profile-38", "manifest_limit", previous=True),
    ]
    for label, data, error in (
        ("wire-over-limit", padded_edition(wire_limit + 1), "manifest_limit"),
        ("decoded-over-limit", escaping_edition(90 * 1024), "manifest_output"),
        ("functions-over-limit", function_edition(function_limit + 1), "manifest_limit"),
        ("blocks-over-limit", block_edition(block_limit + 1), "manifest_limit"),
    ):
        negatives.append(refused(args, write(label, data), label, error))
    for name, path in applications.items():
        negatives.append(refused(args, path, f"antimatter-{name}", "manifest_limit"))
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "inputs.json", inputs)
    base.write_json(args.output / "receipts.json", {"matched": results, "refusals": negatives})
    summary = {
        "status": "bounded_v3_genuine_json_sse_passed", "language_profile": 39,
        "sdk_revision": base.revision, "retained_wire_bytes": genuine.stat().st_size,
        "retained_return": results["genuine_v3"]["raw"]["result"],
        "retained_instructions": results["genuine_v3"]["raw"]["instructions"],
        "limits": {"wire_bytes": wire_limit, "decoded_bytes": decoded_limit,
                   "functions": function_limit, "basic_blocks": block_limit},
        "pre_execution_boundary_refusals": len(negatives), "native_execution": False,
    }
    if "completion_v3" in results:
        receipt = results["completion_v3"]["raw"]
        summary["completion"] = {"wire_bytes": completion.stat().st_size, "return": receipt["result"],
                                 "instructions": receipt["instructions"]}
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_independent_budget_fixtures(self):
        self.assertEqual(len(padded_edition(wire_limit)), wire_limit)
        self.assertEqual(len(padded_edition(wire_limit + 1)), wire_limit + 1)
        self.assertLess(len(escaping_edition(90 * 1024)), wire_limit)
        self.assertGreater(2 * 90 * 1024, decoded_limit)
        self.assertIn(wire_string("helper_78"), function_edition(function_limit))
        self.assertEqual(block_edition(block_limit).count(wire_string("JMP_IF")), block_limit - 2)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--completion-fixtures", type=lambda path: Path(path).resolve(),
                        help="also qualify the retained completion and no-answer branches")
    paths = ("candidate", "production-candidate", "previous-candidate", "previous-production-candidate",
             "fixtures", "sdk", "bundle", "output")
    for name in paths:
        parser.add_argument(f"--{name}", type=lambda path: Path(path).resolve())
    args = parser.parse_args()
    if args.self_test:
        result = unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(proof_tests))
        return 0 if result.wasSuccessful() else 1
    for name in paths:
        if getattr(args, name.replace("-", "_")) is None:
            parser.error(f"--{name} is required")
    try:
        qualification(args)
    except (AssertionError, ValueError, OSError) as error:
        print(f"Binary NIL v3 JSON-over-SSE qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
