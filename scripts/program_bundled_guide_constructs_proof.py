#!/usr/bin/env python3
"""Qualify the bounded NIL guide constructs against the pinned SDK."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v5_proof import base, require, require_empty_refusal
from program_parallel_time_proof import (
    ceiling_all, console, sleep, wall, expect_denial, expect_execution, expect_services, invoke,
)
from program_typed_faults_proof import mutate_instruction, pinned, sdk_result

prior_pins = {
    "corpus.json": "e526571ce2c5c395c56b18a3b65fdedc5ac2ed0e5212ef7dfcd74409c8b0c5eb",
    "summary.json": "29197b94aae5fe97f865dfc2069717fad74ec9f349ad1821a8485714deab6d88",
}
target = 27
edition_hash = "dffef46eca17dbbb715bbd29caa8f043698e2952938a9f4fb6ef3e21aa54e2d7"
authored_stem = "authored-bundled-guide-constructs"
authored_filename = f"{authored_stem}-text.nil"
authored_stdout = b"19\n20\nclosed\n8\nno sample\nclosed\n5\n0\n255\n0\n6\n14\n31\n1\n"
fixture_pins = {
    "27.nil": edition_hash,
    "stdout.bin": "577c2397264c9b9a7eb23d5ad5bdf950e62ceec233dbd9bbd13eb9c53d015bdc",
    "sdk-reference.json": "678d68c6c77196c641300c570e9729e675497671671196c38c9919fc7ed17938",
    f"{authored_stem}.matrix": "81c4d1d5bd65558b0b8ccf9059b1dab0a3077b353b376c9a25c28e346bf5ae63",
    authored_filename: "9d3cf82d4af8116f63076f3e0544fad3f95efe10f62c98fc1ca91cfb42a202b0",
}


def expect_guide_result(receipt, label, result, output, calls, error=None):
    status = "returned" if error is None else "execution_refused"
    require((receipt["status"], receipt["result"], receipt["error"]) == (status, result, error),
            f"{label}: unexpected outcome {receipt}")
    require(receipt["output_hex"] == output.hex() and receipt["output_bytes"] == len(output)
            and receipt["console_calls"] == calls and receipt["instructions"] > 0,
            f"{label}: execution progress differs")


def corpus_proof(args, prior, inputs):
    require(len(prior) == 45, "prior corpus count changed")
    results = []
    for index, row in enumerate(prior):
        require(row["invocation"] == index, "prior corpus order changed")
        edition = Path(row["source"])
        identity = pinned(edition, row["edition_sha256"])
        require(identity["bytes"] == row["edition_bytes"], f"corpus {index}: length changed")
        inputs.append(identity)
        label = f"corpus-{index:03}"
        current = invoke(args, edition, label)
        executions = {name: receipt["execution"] for name, receipt in current.items()}
        if index != target:
            for lane, receipt in current.items():
                require(executions[lane] == row[lane], f"{label}/{lane}: prior execution changed")
                if executions[lane]["status"] in ("validation_refused", "admission_refused"):
                    expect_services(receipt, edition, None)
                elif "time_services" in row:
                    require(receipt["services"] == row["time_services"], f"{label}/{lane}: time receipt changed")
                else:
                    required = receipt["services"]["required_services"]
                    require(required in (0, console), f"{label}/{lane}: new authority")
                    expect_services(receipt, edition, required)
            results.append({**row, **executions})
            continue

        require(row["category"] == "root_execution" and row["root_case"] == "guide-constructs.matrix"
                and row["raw"]["status"] == "validation_refused" and row["reference"] is None,
                "guide root identity changed")
        require((args.fixtures / "27.nil").read_bytes() == edition.read_bytes(), "copy differs from unchanged edition")
        corpus_stdout = (args.fixtures / "stdout.bin").read_bytes()
        require(len(corpus_stdout) == 283, "retained SDK output changed")
        sdk = sdk_result(args, edition, label, 0, corpus_stdout)
        expect_guide_result(executions["raw"], label, 0, corpus_stdout, 48)
        expect_services(current["raw"], edition, ceiling_all, (None, 1, None))
        require_empty_refusal(executions["production"], "admission_refused", "manifest_intent")
        expect_services(current["production"], edition, None)
        reference = {
            "schema": 1, "status": "returned", "result": 0, "error": None,
            "output_hex": corpus_stdout.hex(), "source_debug": [],
        }
        results.append({**row, **executions, "reference": reference, "reference_process": sdk,
                        "time_services": current["raw"]["services"]})

    roots = [row for row in results if row["category"] == "root_execution"]
    matches = sum(row["reference"] is not None for row in results)
    root_matches = sum(row["reference"] is not None for row in roots)
    refused = sum(row["production"]["status"] == "admission_refused" for row in results)
    require((matches, root_matches, len(roots), refused) == (42, 35, 38, 45), "corpus totals changed")
    base.write_json(args.output / "corpus.json", results)
    return {
        "invocations": len(results), "roots": len(roots), "raw_matches": matches,
        "root_matches": root_matches, "production_refusals": refused, "additional_matches": [target],
    }

def compile_edition(compiler, stdlib, source, edition):
    receipt, _, stderr = base.run(
        [compiler, "--no-bundle", "-I", stdlib, "--no-context-registration", "--output", edition, source],
        edition.parent, environment=base.clean_environment(),
    )
    require(receipt["exit_code"] == 0 and not receipt["timed_out"] and not stderr,
            f"{source.name}: SDK compilation failed")
    return receipt


def authored_proof(args, compiler, stdlib):
    edition = args.fixtures / authored_filename
    source = args.fixtures / f"{authored_stem}.matrix"
    rebuilt = args.output / "authored-rebuild" / authored_filename
    receipt = compile_edition(compiler, stdlib, source, rebuilt)
    require(rebuilt.read_bytes() == edition.read_bytes(), "authored rebuild differs")
    sdk = sdk_result(args, edition, "authored", 120, authored_stdout)
    receipts = invoke(args, edition, "authored")
    expect_execution(receipts, edition, ceiling_all, (None, 2, None), 120, authored_stdout)
    denied = {}
    for name, ceiling in (("no-console", ceiling_all & ~console), ("console-only", console),
                          ("no-clock", console | sleep), ("no-sleep", console | wall)):
        denied[name] = invoke(args, edition, f"authored-{name}", ceiling=ceiling)
        expect_denial(denied[name], edition, "manifest_ceiling")
    return {"rebuilt": receipt, "sdk": sdk, **receipts, "service_ceilings": denied}


def time_proof(args):
    edition = args.fixtures / authored_filename
    durations = (None, 2, None)
    prefix = authored_stdout.removesuffix(b"1\n")
    controls = {}
    for name, output in (("backwards", prefix + b"0\n"), ("negative", authored_stdout)):
        controls[name] = invoke(args, edition, f"time-{name}", mode=name)
        expect_execution(controls[name], edition, ceiling_all, durations, 120, output)
    for count, name in enumerate(("absent", "refuse-first", "refuse-second", "refuse-third")):
        controls[name] = invoke(args, edition, f"time-{name}", mode=name)
        expect_execution(controls[name], edition, ceiling_all, durations[:count], None, prefix, "service")
    return controls


def replace_once(data, before, after):
    require(data.count(before) == 1, f"expected unique anchor {before!r}")
    return data.replace(before, after)


def dead_application_rows(data, rows):
    body = b"\n".join(b"    " + row for row in rows)
    return data + b"\n# declaration_line 1\nfunction unused_control -> void:\n    RET\n" + body + b"\nend function\n"


def negative_fixtures(text):
    yield "modified-core-catalogue", mutate_instruction(
        text, (b"STORE_LOCAL", b"message"), b"LOAD_LOCAL message",
    ), "manifest_edition"
    yield "modified-sort-catalogue", replace_once(
        text, b"function nil__std__core__merge_sort_indices__i32(",
        b"function nil__std__core__merge_sort_indices__altered(",
    ), "manifest_edition"
    yield "modified-shared-empty-string", replace_once(
        text, b'const S1 = ""\n', b'const S1 = "altered"\n',
    ), "manifest_edition"
    yield "modified-dormant-enum", replace_once(
        text, b"enum nil::std::core::ordering\n", b"enum nil::std::core::ordering_changed\n",
    ), "manifest_edition"
    yield "malformed-time-declaration", replace_once(
        text, b"INTEROP_CALL intrinsic time.sleep 1 void",
        b"INTEROP_CALL intrinsic time.sleep 1 i64",
    ), "manifest_unsupported"
    for label, row in (
        ("core-call", b"CALL nil__std__core__min_i32 2"),
        ("sort-address", b"PUSH_FN_PTR nil__std__core__merge_sort_indices__i32"),
        ("catalogue-constant", b"PUSH_CONST_STR S2"),
        ("inert-time-call", b"CALL proof__bundled_guide__matrix_now_milliseconds 0"),
        ("raw-time-call", b"INTEROP_CALL intrinsic time.now 0 i64"),
        ("unknown-application-opcode", b"UNKNOWN_APPLICATION_OPCODE"),
    ):
        yield f"dead-{label}", dead_application_rows(text, (row,)), "manifest_unsupported"
    fault_landing = b"proof__bundled_guide__guarded__fault_body_landing_1"
    body_region = b"proof__bundled_guide__guarded__fault_body_region_0"
    yield "missing-fault-landing", mutate_instruction(
        text, (b"FAULT_ENTER", body_region, fault_landing),
        b"FAULT_ENTER " + body_region + b" missing_landing",
    ), "manifest_syntax"
    worker_header = b"function proof__bundled_guide__encode_sample(raw: i64) -> i64:\n"
    yield "clock-in-parallel-worker", replace_once(
        text, worker_header, worker_header + b"    TIME_NOW\n    STORE_LOCAL captured_time\n",
    ), "manifest_unsupported"
    yield "guide-over-edition-limit", text.ljust(256 * 1024 + 1, b" "), "manifest_edition"
    yield "over-public-edition-limit", text.ljust(416 * 1024 + 1, b" "), "manifest_edition"


def boundary_proof(args):
    text = (args.fixtures / authored_filename).read_bytes()
    receipts = {}
    for label, data, error in negative_fixtures(text):
        path = args.output / f"{label}.nil"
        path.write_bytes(data)
        observed = invoke(args, path, label)
        expect_denial(observed, path, error)
        receipts[label] = {"edition": base.record_tool(path), **observed}
    return receipts


def qualification(args):
    compiler = args.sdk.with_name("nilcompiler")
    stdlib = compiler.parents[3] / "nilstd/src"
    require(stdlib.is_dir(), f"pinned SDK standard library missing: {stdlib}")
    inputs = [pinned(args.sdk, base.interpreter_hash), pinned(compiler, base.compiler_hash)]
    inputs.extend(base.record_tool(path) for path in (args.candidate, args.production_candidate, Path(__file__)))
    inputs.extend(pinned(args.fixtures / name, digest) for name, digest in fixture_pins.items())
    inputs.extend(pinned(args.previous_proof / name, digest) for name, digest in prior_pins.items())
    prior = base.strict_json((args.previous_proof / "corpus.json").read_text())
    args.output.mkdir(parents=True)
    authored = authored_proof(args, compiler, stdlib)
    boundary = boundary_proof(args)
    time = time_proof(args)
    corpus = corpus_proof(args, prior, inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "pinned input changed")
    base.write_json(args.output / "inputs.json", inputs)
    base.write_json(args.output / "boundary.json", {
        "authored": authored, "pre_execution": boundary, "time": time,
    })
    summary = {
        "status": "bounded_bundled_guide_constructs_passed", "language_profile": 50, "corpus": corpus,
        "candidate_qualified": False, "production_admission_waived": False, "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_catalogue_call_witness_is_in_a_dead_body(self):
        ed = dead_application_rows(b"# NIL Textual Module\n", (b"CALL target 0",))
        self.assertTrue(ed.endswith(b"    RET\n    CALL target 0\nend function\n"))

    def test_text_mutation_rejects_ambiguous_match(self):
        with self.assertRaises(AssertionError):
            replace_once(b"twice twice", b"twice", b"changed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    paths = ("candidate", "production-candidate", "fixtures", "previous-proof", "sdk", "output")
    for name in paths:
        parser.add_argument(f"--{name}", type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    if args.self_test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(proof_tests)
        return 0 if unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful() else 1
    for name in paths:
        if getattr(args, name.replace("-", "_")) is None:
            parser.error(f"--{name} is required")
    try:
        qualification(args)
    except (AssertionError, ValueError, OSError) as error:
        print(f"Bundled guide constructs qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
