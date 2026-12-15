#!/usr/bin/env python3
"""Replay unchanged Matrix editions and qualify bounded host typed faults."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v5_proof import base, binary_header, require, require_empty_refusal
from program_typed_scalars_proof import parse_probe

prior_pins = {
    "corpus.json": "c1ae140ea379a9c687933c986495f0194be36875035a877f515708d58f8af3f1",
    "summary.json": "aba23a22988f1b6b2690fa9c1ef8372ba9e5063b58ac60cc9e5b49014ff39322",
}
fixture_pins = {
    "22.nil": "fed18fd407bc7d2a8ffecee5a3cbff990c8cb3845dcefb9cf8b11e2910152223",
    "24.nil": "362f7f4d2aa3a0c3fc9c011f0bd099f270a02ac0e8cc4973326c9a7dfe6c4000",
    "25.nil": "fed18fd407bc7d2a8ffecee5a3cbff990c8cb3845dcefb9cf8b11e2910152223",
    "22.stdout": "a0de83046be65161ba5b29698e81fe7fd09028e0d53a529020112419690a5514",
    "24.stdout": "a0de83046be65161ba5b29698e81fe7fd09028e0d53a529020112419690a5514",
    "25.stdout": "a0de83046be65161ba5b29698e81fe7fd09028e0d53a529020112419690a5514",
    "sdk-reference.json": "b468c32e5d513617a05b3d8b95d6c2d54fe303eeaba0c9c2f06449c8e3011d8d",
    "authored-faults.matrix": "cea647acb88091ed4ef604a1d561670f84e627d51fff97c1957aefe70dfb48c5",
    "authored-faults-v5.nil": "b354ac414deacfea21361ace632da9f1a01cf68bf1ea4279c53ead2fb67e7ff6",
    "authored-faults-text.nil": "99150c543c6baa30f070e3c8d019bf1a9ad86ed7cf8455129dd3de6b6064b31c",
    "unhandled-fault.matrix": "bc74cad1c952a5d2655e64ed11ee97ac95d002e94ec68ca8f4774461db3dfeb4",
    "unhandled-fault-v5.nil": "1a80401ad200060a105fcf47cea3ec61c777a0cd6dcee9f90e8a2005c54d63d7",
    "unhandled-fault-text.nil": "097daef2e472cb00f7e762991420250734bb2211bc0d67ab83df22927cfe8443",
}
targets = {22: "fault-handling.matrix", 24: "faults-twin.ny", 25: "faults.matrix"}
mixed_ownership_case = 23
corpus_output = b"cleanup\n42\ninput is unavailable\ncleanup\n0\ninput is unavailable\n1\n"
authored_output = b"unavailable\ncleanup\n7\n9\n"
unhandled_output = b"before\ncleanup\n"
unhandled_stderr = b"Ny uncaught fault: proof::unhandled_fault::ReadFault at line 8\n"


def pinned(path, digest):
    identity = base.record_tool(path)
    require(identity["sha256"] == digest, f"pinned input changed: {path}")
    return identity


def invoke(args, edition, label, *, ceiling=1, steps=65536):
    results = {}
    for lane, tool in (("raw", args.candidate), ("production", args.production_candidate)):
        process, stdout, stderr = base.run(
            [tool, edition, ceiling, steps], args.output / f"{label}-{lane}",
            environment=base.clean_environment(),
        )
        require(not stderr, f"{label}/{lane}: unexpected stderr {stderr!r}")
        results[lane] = parse_probe(process, stdout, production=lane == "production")
    return results


def sdk_result(args, edition, label, exit_status, stdout, stderr=b""):
    process, observed_stdout, observed_stderr = base.run(
        [args.sdk, "--no-ai", edition], args.output / f"{label}-sdk", environment=base.clean_environment(),
    )
    require(not process["timed_out"] and process["exit_code"] == exit_status,
            f"{label}: unexpected SDK exit {process['exit_code']}")
    require((observed_stdout, observed_stderr) == (stdout, stderr), f"{label}: SDK byte output differs")
    return {**process, "output_hex": stdout.hex(), "error_text": stderr.decode()}


def require_execution(receipt, label, result, stdout, error=None):
    status = "returned" if error is None else "execution_refused"
    require((receipt["status"], receipt["result"], receipt["error"]) == (status, result, error),
            f"{label}: unexpected outcome {receipt['status']}, {receipt['result']}, {receipt['error']}")
    require(receipt["output_hex"] == stdout.hex() and receipt["output_bytes"] == len(stdout)
            and receipt["console_calls"] == stdout.count(b"\n") and receipt["instructions"] > 0,
            f"{label}: execution progress differs")


def expect_denial(receipts, error):
    require_empty_refusal(receipts["raw"], "validation_refused", error)
    require_empty_refusal(receipts["production"], "admission_refused", error)


def mutate_instruction(edition, instruction, replacement):
    lines = edition.splitlines(keepends=True)
    for index, line in enumerate(lines):
        operands, _, comment = line.partition(b";")
        if tuple(operands.split()[:len(instruction)]) == instruction:
            lines[index] = b"    " + replacement + b"  ;" + comment
            return b"".join(lines)
    raise AssertionError(f"missing mutation anchor {instruction!r}")


def invalid_fixtures(text, binary):
    region = b"proof__typed_faults__guarded__fault_body_region_0"
    landing = b"proof__typed_faults__guarded__fault_body_landing_1"
    end = b"proof__typed_faults__guarded__fault_end_4"
    enter = (b"FAULT_ENTER", region, landing)
    payload = b"proof::typed_faults::ReadFault"
    slot = b"$ny.temp.fault_original.0"
    yield "short-fault-enter", mutate_instruction(text, enter, b"FAULT_ENTER " + region), "manifest_syntax"
    yield "missing-fault-landing", mutate_instruction(
        text, enter, b"FAULT_ENTER " + region + b" missing_fault_landing",
    ), "manifest_syntax"
    yield "ordinary-edge-to-landing", mutate_instruction(
        text, (b"JMP", end), b"JMP " + landing,
    ), "manifest_syntax"
    yield "wrong-nominal-payload", mutate_instruction(
        text, (b"FAULT_RAISE", payload), b"FAULT_RAISE proof::typed_faults::WriteFault",
    ), "manifest_syntax"
    yield "unknown-saved-slot", mutate_instruction(
        text, (b"FAULT_RESUME", slot), b"FAULT_RESUME $ny.temp.fault_unknown.0",
    ), "manifest_syntax"
    yield "truncated-v5", binary[:-1], "manifest_layout"
    yield "unknown-v5-flags", binary[:8] + b"\x04" + binary[9:], "manifest_encoding"


def nominal_bind_fixture(layout):
    return f"""# NIL Textual Module
module root

# Struct definitions
struct proof::fault_bind::First
    code: i64
end struct

struct proof::fault_bind::Second
    code: i64
end struct

@ai_context("Check nominal fault binding.")
# declaration_line 1
function main -> i64:
    FAULT_ENTER body landing
    NEW_STRUCT proof::fault_bind::First
    PUSH_CONST 7
    SET_FIELD code
    FAULT_RAISE proof::fault_bind::First
    LABEL landing
    FAULT_SAVE saved
    FAULT_BIND saved proof::fault_bind::{layout}
    POP
    FAULT_DROP saved
    PUSH_CONST 111
    RET
end function
""".encode()


def nominal_bind_proof(args):
    results = {}
    for layout, result, error, instructions in (("First", 111, None, 12), ("Second", None, "invalid_state", 8)):
        label = f"nominal-bind-{layout.lower()}"
        path = args.output / f"{label}.nil"
        path.write_bytes(nominal_bind_fixture(layout))
        receipts = invoke(args, path, label, ceiling=0)
        require(receipts["raw"] == receipts["production"], f"{label}: host paths differ")
        require_execution(receipts["raw"], label, result, b"", error)
        require(receipts["raw"]["instructions"] == instructions, f"{label}: instruction count changed")
        stderr = b"" if error is None else (
            b"NIL interpreter runtime error: FAULT_BIND payload does not match exact type 'proof::fault_bind::Second'\n"
        )
        reference = sdk_result(args, path, label, 111 if error is None else 1, b"", stderr)
        results[layout] = {"edition": base.record_tool(path), "sdk": reference, **receipts}
    return results


def authored_proof(args, compiler):
    authored = {}
    for name, result, exit_status, stdout, stderr, error in (
        ("authored-faults", 109, 109, authored_output, b"", None),
        ("unhandled-fault", None, 1, unhandled_output, unhandled_stderr, "unhandled_fault"),
    ):
        results = {}
        for form, extra in (("v5", ("--emit-binary-nil",)), ("text", ())):
            label = f"{name}-{form}"
            edition = args.fixtures / f"{label}.nil"
            rebuilt = args.output / f"{label}-rebuild" / edition.name
            flags = ("--no-stdlib", "--no-bundle", "--no-context-registration", "--debug-info", *extra)
            compile_receipt, _, compile_stderr = base.run(
                [compiler, *flags, "--output", rebuilt, args.fixtures / f"{name}.matrix"], rebuilt.parent,
                environment=base.clean_environment(),
            )
            require(compile_receipt["exit_code"] == 0 and not compile_receipt["timed_out"] and not compile_stderr
                    and rebuilt.read_bytes() == edition.read_bytes(), f"{label}: authored rebuild differs")
            require(edition.read_bytes().startswith(binary_header if form == "v5" else b"# NIL Textual Module"),
                    f"{label}: wrong NIL format")
            sdk = sdk_result(args, edition, label, exit_status, stdout, stderr)
            receipts = invoke(args, edition, label)
            require(receipts["raw"] == receipts["production"], f"{label}: host paths differ")
            require_execution(receipts["raw"], label, result, stdout, error)
            require(receipts["raw"]["source_debug"] and receipts["raw"]["f64_literals"] == [],
                    f"{label}: expected source metadata")
            denied = invoke(args, edition, f"{label}-denied-ceiling", ceiling=0)
            expect_denial(denied, "manifest_ceiling")
            results[form] = {"rebuilt": compile_receipt, "sdk": sdk, **receipts, "zero_ceiling": denied}
        require(results["v5"]["raw"] == results["text"]["raw"], f"{name}: v5 and text receipts differ")
        authored[name] = results

    text = (args.fixtures / "authored-faults-text.nil").read_bytes()
    binary = (args.fixtures / "authored-faults-v5.nil").read_bytes()
    negatives = {}
    for name, data, error in invalid_fixtures(text, binary):
        path = args.output / f"{name}.nil"
        path.write_bytes(data)
        receipts = invoke(args, path, name)
        expect_denial(receipts, error)
        negatives[name] = {"edition": base.record_tool(path), "expected_error": error, **receipts}
    return {"formats": authored, "pre_execution_refusals": negatives, "nominal_bind": nominal_bind_proof(args)}


def corpus_proof(args, prior, inputs):
    require(len(prior) == 45, "retained corpus execution count changed")
    results = []
    for index, before in enumerate(prior):
        require(before["invocation"] == index, "retained corpus order changed")
        edition = Path(before["source"])
        identity = pinned(edition, before["edition_sha256"])
        inputs.append(identity)
        require(identity["bytes"] == before["edition_bytes"], f"corpus {index}: length changed")
        label = f"corpus-{index:03}"
        current = invoke(args, edition, label)
        reference = before["reference"]
        extra = {}
        if index in targets:
            require(before["root_case"] == targets[index] and before["category"] == "root_execution",
                    f"corpus {index}: targeted root identity changed")
            require(before["raw"]["status"] == "validation_refused" and reference is None,
                    f"corpus {index}: target was already counted as a match")
            require((args.fixtures / f"{index}.nil").read_bytes() == edition.read_bytes(),
                    f"corpus {index}: target copy differs from the preserved input")
            require((args.fixtures / f"{index}.stdout").read_bytes() == corpus_output,
                    f"corpus {index}: pinned SDK output changed")
            extra["reference_process"] = sdk_result(args, edition, label, 0, corpus_output)
            reference = {
                "schema": 1, "status": "returned", "result": 0, "error": None,
                "output_hex": corpus_output.hex(), "source_debug": [],
            }
            require_execution(current["raw"], label, 0, corpus_output)
            require(current["raw"]["source_debug"] == current["raw"]["f64_literals"] == [],
                    f"corpus {index}: unexpected source metadata")
            require(current["raw"]["instructions"] == 153, f"corpus {index}: instruction count changed")
            require_empty_refusal(current["production"], "admission_refused", "manifest_intent")
        else:
            require(current["raw"] == before["raw"], f"corpus {index}: earlier raw receipt changed")
            if index == mixed_ownership_case:
                require(before["root_case"] == "faults-and-ownership.matrix", "mixed fault fixture identity changed")
                require_empty_refusal(before["production"], "admission_refused", "manifest_unsupported")
                require_empty_refusal(current["production"], "admission_refused", "manifest_intent")
                extra["prior_production"] = before["production"]
            else:
                require(current["production"] == before["production"],
                        f"corpus {index}: earlier production receipt changed")
        results.append({**before, **current, "reference": reference, **extra})
    matched = [row for row in results if row["reference"] is not None]
    roots = [row for row in results if row["category"] == "root_execution"]
    production_refusals = sum(row["production"]["status"] == "admission_refused" for row in results)
    require((len(matched), sum(row in matched for row in roots), len(roots), production_refusals)
            == (31, 24, 38, 45), "corpus coverage differs from the measured slice")
    base.write_json(args.output / "corpus.json", results)
    return {
        "invocations": len(results), "roots": len(roots), "raw_matches": len(matched), "root_matches": 24,
        "production_refusals": production_refusals, "additional_matches": list(targets),
        "production_intent_precedence_changed": [mixed_ownership_case],
    }


def qualification(args):
    compiler = args.sdk.with_name("nilcompiler")
    inputs = [pinned(args.sdk, base.interpreter_hash), pinned(compiler, base.compiler_hash)]
    inputs.extend(base.record_tool(path) for path in (args.candidate, args.production_candidate, Path(__file__)))
    inputs.extend(pinned(args.fixtures / name, digest) for name, digest in fixture_pins.items())
    inputs.extend(pinned(args.previous_proof / name, digest) for name, digest in prior_pins.items())
    before = base.strict_json((args.previous_proof / "corpus.json").read_text())
    args.output.mkdir(parents=True)
    boundaries = authored_proof(args, compiler)
    corpus = corpus_proof(args, before, inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "pinned input changed")
    base.write_json(args.output / "inputs.json", inputs)
    base.write_json(args.output / "boundary.json", boundaries)
    summary = {
        "status": "bounded_typed_faults_passed", "language_profile": 41, "corpus": corpus,
        "candidate_qualified": False, "production_admission_waived": False, "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_single_instruction_mutation_preserves_other_lines(self):
        original = b"    FAULT_RESUME local  ; line 8\n    FAULT_RESUME local  ; line 9\n"
        changed = mutate_instruction(original, (b"FAULT_RESUME", b"local"), b"FAULT_RESUME replacement")
        self.assertEqual(changed, b"    FAULT_RESUME replacement  ; line 8\n    FAULT_RESUME local  ; line 9\n")
        with self.assertRaises(AssertionError):
            mutate_instruction(original, (b"FAULT_SAVE",), b"FAULT_DROP replacement")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    paths = ("candidate", "production-candidate", "fixtures", "previous-proof", "sdk", "output")
    for name in paths:
        parser.add_argument(f"--{name}", type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    if args.self_test:
        tests = unittest.defaultTestLoader.loadTestsFromTestCase(proof_tests)
        return 0 if unittest.TextTestRunner(verbosity=2).run(tests).wasSuccessful() else 1
    for name in paths:
        if getattr(args, name.replace("-", "_")) is None:
            parser.error(f"--{name} is required")
    try:
        qualification(args)
    except (AssertionError, ValueError, OSError) as error:
        print(f"Typed fault qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
