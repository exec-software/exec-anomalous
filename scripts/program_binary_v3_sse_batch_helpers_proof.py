#!/usr/bin/env python3
"""Qualify SSE batch Result helpers and bounded panic in binary NIL v3."""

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
from program_binary_v3_text_from_byte_proof import from_byte
from program_binary_v5_proof import base, require

intent = "Check Result helper faults without console output"
compiler_inputs = {
    "result.ny": "81686c297e1c128496938bfd477b4f2bf78b2872be6e826c0d7ff4595aa449ee",
    "batch-result-ok.matrix": "9597999d8147bb7b4fe6668e4fd54fd121ae63986ba3a83cf55d4ae639109c66",
    "batch-result-ok-v3.nil": "7978c078b295c57f0f333e144f2504b3f5282860b9e76a7ef869820675e95fb8",
    "batch-result-ok-text.nil": "de9ca4491d0913eac8768c538e485f02b013e59c9a69987f0eacd6098f4c2dae",
    "batch-result-panic-unwrap.matrix": "0653075cbeb0f6b3387b000278b8adcf73f5593e021a924d05bdb6443d882fa6",
    "batch-result-panic-unwrap-v3.nil": "b34ea6aafbf9988b95f46bf7ba570f338d728ee2114a093b9c2b9cd3a94bc894",
    "batch-result-panic-unwrap-text.nil": "1530365b88bd50a05f695b1832f5bf659a111c7b4877de492314a3bffbfa4f74",
    "batch-result-panic-unwrap-error.matrix": "9581288e557883ca5ef3a9da742614d09715e54e29053b13ffd81e92fe1e84a4",
    "batch-result-panic-unwrap-error-v3.nil": "6e9022bbe0e9f0dc7a5eecc93adeeeaab78af63f1b4f5df2a42f4475cbf26771",
    "batch-result-panic-unwrap-error-text.nil": "80f1f202dc890fcada415a953144640d51e8dac95b2ba315e95c705b687a129e",
}
panic = ("CALL", "panic", "1")
marker = ("RET", "$ny.generated.nonvoid-fallthrough")
load_text = ("PUSH_CONST_STR", "S0")
zero = ("PUSH_CONST", "0")
end = (zero, ("RET",))


def fixture(instructions, *, helpers=()):
    return binary_edition(instructions, ("wire panic",), intent=intent, helpers=helpers)


def wire_fixture():
    return fixture((
        ("JMP", "done"), load_text, panic, marker, ("LABEL", "done"), ("PUSH_CONST", "93"), ("RET",),
    ))


def sdk_panic(args, path, label, message):
    process, stdout, stderr = base.run(
        [args.sdk, "--no-ai", path], args.output / label, environment=base.clean_environment(),
    )
    expected = f"NIL interpreter runtime error: panic: {message}\n".encode()
    require(not process["timed_out"] and process["exit_code"] == 1 and stdout == b"" and stderr == expected,
            f"{label} failed: status {process['exit_code']}, stdout {stdout!r}, stderr {stderr!r}")
    return process


def qualification(args):
    inputs = [pinned(args.sdk, interpreter_pin)]
    inputs.extend(base.record_tool(path) for path in (
        args.candidate, args.production_candidate, args.previous_candidate, args.previous_production_candidate,
        Path(__file__).resolve(),
    ))
    for name, digest in compiler_inputs.items():
        inputs.append(pinned(args.fixtures / name, digest))
    authored = args.fixtures / "batch-result-ok-v3.nil"
    require(authored.read_bytes().startswith(v3_header), "authored edition is not binary v3")
    apps = {}
    for name, (_, _, digest, _) in edition_pins.items():
        path = args.bundle / f"{name}.nil"
        inputs.append(pinned(path, digest))
        apps[name] = path
    args.output.mkdir(parents=True)

    def write(name, data):
        path = args.output / (name + ".nil")
        path.write_bytes(data)
        inputs.append(base.record_tool(path))
        return path

    wire = write("batch-helper-wire", wire_fixture())
    terminal_panic = write("terminal-panic", fixture((load_text, panic)))
    terminal_marker = write("generated-fallthrough", fixture((marker,)))
    dead_console = write("panic-before-console", fixture((load_text, panic, ("CONSOLE_WRITELN",), *end)))
    outcomes = {
        "authored_v3": pure_result(args, authored, "authored", 92),
        "authored_text_sdk": sdk_result(args, args.fixtures / "batch-result-ok-text.nil", "authored-text-sdk", 92),
        "wire_v3": pure_result(args, wire, "wire", 93),
    }
    faults = {
        "wire_panic": {
            "candidate": fault(args, terminal_panic, "terminal-panic", "program_panic"),
            "sdk": sdk_panic(args, terminal_panic, "terminal-panic-sdk", "wire panic"),
        },
        "generated_fallthrough": fault(args, terminal_marker, "generated-fallthrough", "generated_fallthrough"),
        "dead_console": fault(args, dead_console, "panic-before-console", "program_panic", ceiling=1),
    }
    for case, message in (
        ("unwrap", "Called unwrap() on Error value"),
        ("unwrap-error", "Called unwrap_error() on Ok value"),
    ):
        binary = args.fixtures / f"batch-result-panic-{case}-v3.nil"
        textual = args.fixtures / f"batch-result-panic-{case}-text.nil"
        require(binary.read_bytes().startswith(v3_header), "panic fixture is not binary v3")
        faults[case] = {
            "candidate": fault(args, binary, case, "program_panic"),
            "sdk": sdk_panic(args, binary, case + "-sdk", message),
            "sdk_text": sdk_panic(args, textual, case + "-text-sdk", message),
        }
    computed = write("computed-panic", fixture((("PUSH_CONST", "255"), from_byte, panic)))
    faults["computed_panic"] = fault(args, computed, "computed-panic", "program_panic")

    negatives = [
        refused(args, authored, "prior-profile-authored", "manifest_syntax", previous=True),
        refused(args, terminal_panic, "prior-profile-panic", "manifest_unsupported", previous=True),
        refused(args, terminal_marker, "prior-profile-generated", "manifest_syntax", previous=True),
        refused(args, dead_console, "ungranted-dead-console", "manifest_ceiling"),
    ]
    for name, operations, error in (
        ("panic-int", (zero, panic), "manifest_syntax"),
        ("panic-missing-value", (panic,), "manifest_syntax"),
        ("panic-zero-arity", (("CALL", "panic", "0"),), "manifest_unsupported"),
        ("panic-oversize-arity", (load_text, load_text, ("CALL", "panic", "2")), "manifest_unsupported"),
        ("panic-qualified-name", (load_text, ("CALL", "ny__lang__core__panic", "1")), "manifest_unsupported"),
        ("wrong-marker", (("RET", "$ny.generated.fallthrough"),), "manifest_syntax"),
        ("extra-marker-operand", ((*marker, "1"),), "manifest_syntax"),
        ("dead-wrong-panic-arity", (load_text, panic, ("CALL", "panic", "2")), "manifest_unsupported"),
    ):
        path = write(name, fixture((*operations, *end)))
        negatives.append(refused(args, path, name, error))
    void_marker = write("void-marker", fixture(end, helpers=(("bad_helper", "void", (marker,)),)))
    negatives.append(refused(args, void_marker, "void-marker", "manifest_syntax"))
    for name, path in apps.items():
        negatives.append(refused(args, path, "antimatter-" + name, "manifest_limit"))

    base.write_json(args.output / "inputs.json", inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "receipts.json", {"matched": outcomes, "refusals": negatives, "faults": faults})
    summary = {
        "status": "bounded_v3_sse_batch_helpers_passed", "language_profile": 33,
        "sdk_revision": base.revision, "zero_service_v3_return_fixtures": 2,
        "pre_execution_boundary_refusals": len(negatives), "runtime_boundary_refusals": len(faults),
        "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_wire_fixture_carries_exact_unreached_forms(self):
        data = wire_fixture()
        self.assertTrue(data.startswith(v3_header))
        self.assertIn(marker[1].encode(), data)
        self.assertIn(panic[1].encode(), data)
        self.assertLess(data.index(b"JMP"), data.index(b"CALL"))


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
        print(f"Binary NIL v3 SSE batch Result helper qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
