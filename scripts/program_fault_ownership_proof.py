#!/usr/bin/env python3
"""Qualify bounded NIL ownership and typed fault unwinding against the SDK."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v5_proof import base, binary_header, require, require_empty_refusal
from program_parallel_time_proof import (
    ceiling_all, console, expect_denial, expect_execution, expect_services, invoke,
)
from program_typed_faults_proof import mutate_instruction, pinned, require_execution, sdk_result

prior_pins = {
    "corpus.json": "b71f408e0189b520f5af2e0041745eba6cbddb1238b72162e9cd8dca4e5fbe36",
    "summary.json": "3c91bebae44629408de8dbd705f09cb87eacad0c8c89fa1fe17f0b71eb342514",
}
target = 23
edition_hash = "7cad9e5df0f964c573e576d20b31cc87ffddd865cf6973754a31c8077c6677cc"
corpus_stdout = (
    b"cleanup\n42\ninput is unavailable\ncleanup\n0\nrelay observed a fault\n"
    b"input is unavailable\n-1\n42\n42\n42\n43\n257\n256\n255\n3\n1\n"
)
fixture_pins = {
    "23.nil": edition_hash,
    "sdk-reference.json": "17e42b4cced9da306ccd69cae1c674ac7332d6a229e2493a0cbe76ae9285052e",
    "authored-fault-ownership.matrix": "1b6e33340443011dfb36dde798ee004a4b193f193b8b35e70657bed72c96809d",
    "authored-fault-ownership-v5.nil": "de09d1231c89a9de285c97036019e817814d3febf0743ea69210f237445c5deb",
    "authored-fault-ownership-text.nil": "7f38614aa28199e0c58819538431ca2dab2257b5a42272e9881f3f5820d71ae8",
}
authored_stdout = b"1\nsame-frame\n0\n255\n3\nrelayed\ncross-frame\n72\n72\n91\n"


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

        require(row["category"] == "root_execution" and row["root_case"] == "faults-and-ownership.matrix"
                and row["raw"]["status"] == "validation_refused" and row["reference"] is None,
                "mixed root identity changed")
        require((args.fixtures / "23.nil").read_bytes() == edition.read_bytes(),
                "copy differs from unchanged mixed edition")
        sdk = sdk_result(args, edition, label, 0, corpus_stdout)
        require_execution(executions["raw"], label, 0, corpus_stdout)
        expect_services(current["raw"], edition, ceiling_all, (None, 5, None))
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
    require((matches, root_matches, len(roots), refused) == (35, 28, 38, 45), "corpus totals changed")
    base.write_json(args.output / "corpus.json", results)
    return {
        "invocations": len(results), "roots": len(roots), "raw_matches": matches,
        "root_matches": root_matches, "production_refusals": refused, "additional_matches": [target],
    }

def authored_proof(args, compiler):
    formats = {}
    stem = "authored-fault-ownership"
    for form, extra, header in (
        ("v5", ("--emit-binary-nil",), binary_header),
        ("text", (), b"# NIL Textual Module"),
    ):
        label = f"{stem}-{form}"
        edition = args.fixtures / f"{label}.nil"
        rebuilt = args.output / f"{label}-rebuild" / edition.name
        receipt, _, stderr = base.run(
            [compiler, "--no-stdlib", "--no-bundle", "--no-context-registration", "--debug-info",
             *extra, "--output", rebuilt, args.fixtures / f"{stem}.matrix"],
            rebuilt.parent, environment=base.clean_environment(),
        )
        require(receipt["exit_code"] == 0 and not receipt["timed_out"] and not stderr
                and rebuilt.read_bytes() == edition.read_bytes(), f"{label}: authored rebuild differs")
        require(edition.read_bytes().startswith(header), f"{label}: edition format changed")
        sdk = sdk_result(args, edition, label, 114, authored_stdout)
        receipts = invoke(args, edition, label, ceiling=console)
        expect_execution(receipts, edition, console, (), 114, authored_stdout)
        require(receipts["raw"]["execution"]["source_debug"], f"{label}: expected source metadata")
        denied = invoke(args, edition, f"{label}-no-console", ceiling=0)
        expect_denial(denied, edition, "manifest_ceiling")
        formats[form] = {"rebuilt": receipt, "sdk": sdk, **receipts, "zero_ceiling": denied}
    require(formats["v5"]["raw"]["execution"] == formats["text"]["raw"]["execution"],
            "authored text and v5 differ")
    return formats


def owned_setup():
    return ("OWN_ENTER", "PUSH_CONST 2", "OWN_ALLOC u8", "STORE_LOCAL bytes", "OWN_BIND bytes")


def edition_for(rows, *, types=b""):
    return (
        b"# NIL Textual Module\nmodule root\n\n" + types
        + b'@ai_context("Verify owned storage during typed fault handling.")\n'
        + b"# declaration_line 1\nfunction main -> i64:\n"
        + "".join(f"    {row}\n" for row in rows).encode()
        + b"end function\n"
    )


def fault_raise():
    return ("NEW_STRUCT proof::ownership::Failed", "PUSH_CONST 7", "SET_FIELD code",
            "FAULT_RAISE proof::ownership::Failed")

def negative_editions(text, binary):
    yield "wrong-owned-kind", mutate_instruction(
        text, (b"OWN_ALLOC", b"u8"), b"OWN_ALLOC bool",
    ), "manifest_unsupported"
    yield "active-checkpoint-leave", edition_for((
        *owned_setup(), "FAULT_ENTER retained landing", "OWN_LEAVE", "FAULT_LEAVE retained",
        "PUSH_CONST 7", "RET", "LABEL landing", "FAULT_SAVE saved", "FAULT_DROP saved",
        "PUSH_CONST 0", "OWN_LEAVE", "RET",
    )), "manifest_syntax"
    record = b"struct proof::ownership::Failed\n    code: i64\nend struct\n\n"
    yield "retired-alias", edition_for((
        "FAULT_ENTER body landing", *owned_setup(), "LOAD_LOCAL bytes", "STORE_LOCAL alias",
        *fault_raise(), "LABEL landing", "FAULT_SAVE saved", "FAULT_DROP saved",
        "LOAD_LOCAL alias", "READ_PTR", "RET",
    ), types=record), "manifest_syntax"
    yield "wrong-byte-write", edition_for((
        *owned_setup(), "LOAD_LOCAL bytes", "PUSH_CONST 7", "WRITE_PTR",
        "OWN_LEAVE", "PUSH_CONST 0", "RET",
    )), "manifest_syntax"
    yield "raw-storage-mixed", text + b"""
# declaration_line 1
function unused_raw -> void:
    PUSH_CONST 2
    ALLOC u8
    FREE
    RET
end function
""", "manifest_unsupported"
    yield "truncated-v5", binary[:-1], "manifest_layout"
    yield "unknown-v5-flags", binary[:8] + b"\x04" + binary[9:], "manifest_encoding"


def boundary_proof(args):
    text = (args.fixtures / "authored-fault-ownership-text.nil").read_bytes()
    binary = (args.fixtures / "authored-fault-ownership-v5.nil").read_bytes()
    negatives = {}
    for label, data, error in negative_editions(text, binary):
        path = args.output / f"{label}.nil"
        path.write_bytes(data)
        receipts = invoke(args, path, label)
        expect_denial(receipts, path, error)
        negatives[label] = {"edition": base.record_tool(path), **receipts}

    bounds = {}
    for label, index in (("negative-byte-offset", -1), ("one-past-byte-read", 2)):
        path = args.output / f"{label}.nil"
        path.write_bytes(edition_for((
            *owned_setup(), "LOAD_LOCAL bytes", f"PUSH_CONST {index}", "PTR_ADD",
            "READ_PTR", "OWN_LEAVE", "RET",
        )))
        receipts = invoke(args, path, label, ceiling=0)
        expect_execution(receipts, path, 0, (), None, b"", "array_bounds")
        bounds[label] = {"edition": base.record_tool(path), **receipts}
    return {"before_execution": negatives, "during_execution": bounds}

def qualification(args):
    compiler = args.sdk.with_name("nilcompiler")
    inputs = [pinned(args.sdk, base.interpreter_hash), pinned(compiler, base.compiler_hash)]
    inputs.extend(base.record_tool(path) for path in (args.candidate, args.production_candidate, Path(__file__)))
    inputs.extend(pinned(args.fixtures / name, digest) for name, digest in fixture_pins.items())
    inputs.extend(pinned(args.previous_proof / name, digest) for name, digest in prior_pins.items())
    prior = base.strict_json((args.previous_proof / "corpus.json").read_text())
    args.output.mkdir(parents=True)
    authored = authored_proof(args, compiler)
    boundary = boundary_proof(args)
    corpus = corpus_proof(args, prior, inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "pinned input changed")
    base.write_json(args.output / "inputs.json", inputs)
    base.write_json(args.output / "boundary.json", {"authored": authored, **boundary})
    summary = {
        "status": "bounded_fault_ownership_passed", "language_profile": 44, "corpus": corpus,
        "candidate_qualified": False, "production_admission_waived": False, "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_refusal_editions_are_distinct(self):
        text = edition_for((*owned_setup(), "OWN_LEAVE", "PUSH_CONST 7", "RET"))
        cases = list(negative_editions(text, binary_header))
        editions = {edition for _, edition, _ in cases}
        self.assertEqual(len(editions), len(cases))
        self.assertNotIn(text, editions)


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
        print(f"Fault ownership qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
