#!/usr/bin/env python3
"""Qualify the bounded bundled contracts edition against the pinned SDK."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v5_proof import base, require, require_empty_refusal
from program_parallel_time_proof import (
    console, expect_denial, expect_execution, expect_services, invoke,
)
from program_typed_faults_proof import mutate_instruction, pinned, require_execution, sdk_result

prior_pins = {
    "corpus.json": "4e92cdcdc407323c5fb7ce0455d42013c6714af96b121285ef8ab4473911c0e9",
    "summary.json": "fc6e2b85e06858d0d5d46510cbb60ece77042704770f3abc55aa08f380709536",
}
target = 16
edition_hash = "cb114345ee8bf1abdfb85e32f5698a29795113c196c0c363507925a619549fe6"
corpus_stdout = b"20\n42\n84\n213\n42\n213\n"
authored_stem = "authored-bundled-contracts"
authored_filename = f"{authored_stem}-no-registration-text.nil"
fixture_pins = {
    "16.nil": edition_hash,
    "stdout.bin": "d886e3827d90bf27ad824857cf72d0ecb255bf6598d0df977e33ba08caa6010c",
    "prior-contracts-reference.json": "fe2de6f9a1ffd864108e0fea8b175b0e1acd85a0a65c4a37a61e734f7d1297eb",
    "sdk-reference.json": "20a5b82f7b828a383a5a62fc0ac97119674112d9d709e7e963b2759fed285cee",
    f"{authored_stem}.matrix": "37665ea39b2b639dade21fce8abcfb11b3d5a3bd2ab0978bb42664cf190ffe66",
    authored_filename: "0c2800782a201fef4376d5f43225ede56200a857b9cfc1a40ea78b9298d1000a",
    f"{authored_stem}-text.nil": "7f04e0b687cf8f8b1ae4d114bd03750f4c9ac112d2554eeb3d0eaf30ce84558f",
}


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

        require(row["category"] == "root_execution" and row["root_case"] == "contracts.matrix"
                and row["raw"]["status"] == "validation_refused" and row["reference"] is None,
                "contracts root identity changed")
        require((args.fixtures / "16.nil").read_bytes() == edition.read_bytes(), "copy differs from unchanged edition")
        require((args.fixtures / "stdout.bin").read_bytes() == corpus_stdout, "retained SDK output changed")
        sdk = sdk_result(args, edition, label, 0, corpus_stdout)
        require_execution(executions["raw"], label, 0, corpus_stdout)
        expect_services(current["raw"], edition, console)
        require_empty_refusal(executions["production"], "admission_refused", "manifest_intent")
        expect_services(current["production"], edition, None)
        reference = {
            "schema": 1, "status": "returned", "result": 0, "error": None,
            "output_hex": corpus_stdout.hex(), "source_debug": [],
        }
        results.append({**row, **executions, "reference": reference, "reference_process": sdk})

    roots = [row for row in results if row["category"] == "root_execution"]
    matches = sum(row["reference"] is not None for row in results)
    root_matches = sum(row["reference"] is not None for row in roots)
    refused = sum(row["production"]["status"] == "admission_refused" for row in results)
    require((matches, root_matches, len(roots), refused) == (38, 31, 38, 45), "corpus totals changed")
    base.write_json(args.output / "corpus.json", results)
    return {
        "invocations": len(results), "roots": len(roots), "raw_matches": matches,
        "root_matches": root_matches, "production_refusals": refused, "additional_matches": [target],
    }

def authored_proof(args, compiler, stdlib):
    variants = {}
    for label, filename, extra in (
        ("authored", f"{authored_stem}-text.nil", ()),
        ("authored-no-registration", authored_filename, ("--no-context-registration",)),
    ):
        edition = args.fixtures / filename
        rebuilt = args.output / f"{label}-rebuild" / filename
        receipt, _, stderr = base.run(
            [compiler, "--no-bundle", "-I", stdlib, *extra,
             "--output", rebuilt, args.fixtures / f"{authored_stem}.matrix"],
            rebuilt.parent, environment=base.clean_environment(),
        )
        require(receipt["exit_code"] == 0 and not receipt["timed_out"] and not stderr
                and rebuilt.read_bytes() == edition.read_bytes(), f"{label}: authored rebuild differs")
        sdk = sdk_result(args, edition, label, 116, b"22\n")
        receipts = invoke(args, edition, label, ceiling=console)
        expect_execution(receipts, edition, console, (), 116, b"22\n")
        denied = invoke(args, edition, f"{label}-no-console", ceiling=0)
        expect_denial(denied, edition, "manifest_ceiling")
        variants[label] = {"rebuilt": receipt, "sdk": sdk, **receipts, "zero_ceiling": denied}
    require(variants["authored"]["raw"] == variants["authored-no-registration"]["raw"],
            "retained registration changed execution")
    return variants


def replace_once(data, before, after):
    require(data.count(before) == 1, f"expected unique anchor {before!r}")
    return data.replace(before, after)


def dead_application_rows(data, rows):
    body = b"\n".join(b"    " + row for row in rows)
    return data + b"\n# declaration_line 1\nfunction unused_control -> void:\n    RET\n" + body + b"\nend function\n"


def negative_fixtures(text):
    yield "modified-catalogue-body", mutate_instruction(
        text, (b"STORE_LOCAL", b"message"), b"LOAD_LOCAL message",
    ), "manifest_edition"
    yield "modified-catalogue-type", replace_once(
        text, b"struct nil::std::core::AIContext\n", b"struct nil::std::core::ChangedContext\n",
    ), "manifest_edition"
    yield "dead-catalogue-call", dead_application_rows(
        text, (b"CALL nil__std__core__min_i32 2",),
    ), "manifest_unsupported"
    yield "dead-catalogue-address", dead_application_rows(
        text, (b"PUSH_FN_PTR nil__std__core__min_i32",),
    ), "manifest_unsupported"
    yield "dead-catalogue-string", dead_application_rows(
        text, (b"PUSH_CONST_STR S1",),
    ), "manifest_unsupported"
    yield "unknown-application-opcode", dead_application_rows(
        text, (b"UNKNOWN_APPLICATION_OPCODE",),
    ), "manifest_unsupported"
    yield "wrong-specialized-receiver", replace_once(
        text, b"(self: proof::bundled_contracts::Envelope) -> i64:",
        b"(self: proof::bundled_contracts::Meter) -> i64:",
    ), "manifest_unsupported"
    yield "over-edition-limit", text.ljust(224 * 1024 + 1, b" "), "manifest_edition"


def boundary_proof(args):
    text = (args.fixtures / authored_filename).read_bytes()
    receipts = {}
    for label, data, error in negative_fixtures(text):
        path = args.output / f"{label}.nil"
        path.write_bytes(data)
        observed = invoke(args, path, label, ceiling=console)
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
    corpus = corpus_proof(args, prior, inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "pinned input changed")
    base.write_json(args.output / "inputs.json", inputs)
    base.write_json(args.output / "boundary.json", {"authored": authored, "pre_execution": boundary})
    summary = {
        "status": "bounded_bundled_contracts_passed", "language_profile": 46, "corpus": corpus,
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
        print(f"Bundled contracts qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
