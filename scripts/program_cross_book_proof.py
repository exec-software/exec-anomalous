#!/usr/bin/env python3
"""Compare bounded cross-book editions against the pinned NIL VM."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import sys
import unittest

import program_boolean_control_proof as previous

base = previous.base
require = base.require
invoke = previous.invoke
target = 18
target_hash = "f53fd68b6699e66ab74ce8211db35c8624f363160ed34a288cb6cc742c3c2427"
target_output = b"40\n1\n0\ntitlebar at 2\n14\n49\n"
expected_matches = sorted([*previous.expected_matches, target])
previous_pins = {
    "summary.json": "9e916bf5de1a735ff4edd1ece8fe8955e6c8ffa0601725ef8fc167ac06321b56",
    "corpus-executions.json": "9f7fb0c2803fec70ec8b222f6ee4386f37f0926c601a6c1bc7bd1c231c56bd61",
    "production-corpus-executions.json": "f29186f8b299c52921a733892b4ea8a640299cd8725e9ff65df020441ba1dff3",
}
semantic_fields = ("status", "result", "error", "output_hex", "source_debug", "f64_literals")


def authored_edition(body, *, annotated=True, concrete=True):
    source = [
        "# NIL Textual Module",
        "module root",
        "",
        "# String constants",
        'const S0 = "title"',
        'const S1 = "bar"',
        "",
        "# Struct definitions",
        "struct demo::surface",
        "    label: String",
        "end struct",
        "",
    ]
    if concrete:
        source.extend(("class demo::surface 0", "end class", ""))
    if annotated:
        source.append('@ai_context("Exercise text record fields and boolean output")')
    source.extend(("# declaration_line 1", "function main -> i64:",
                   *(f"    {line}" for line in body), "end function", ""))
    return "\n".join(source).encode()


def compare_semantics(candidate, reference, label):
    for field in semantic_fields:
        require(candidate[field] == reference[field], f"{label}: {field} differs from the VM")


def check_target(row, candidate, production):
    require(
        (row["invocation"], row["root_case"], row["edition_bytes"], row["edition_sha256"])
        == (target, "cross-book-extension.matrix", 5180, target_hash),
        "complete cross-book target identity changed",
    )
    require(candidate["result"] == 0 and candidate["error"] is None
            and candidate["output_hex"] == target_output.hex()
            and candidate["console_calls"] == 6 and candidate["output_bytes"] == len(target_output)
            and candidate["source_debug"] == candidate["f64_literals"] == [],
            "cross-book target outcome or accounting differs")
    require(production["status"] == "admission_refused" and production["error"] == "manifest_intent",
            "the unchanged cross-book target must still require intent")


def replay(args, capture, raw_before, production_before):
    receipts = []
    for entry, prior_raw, prior_production in zip(capture, raw_before, production_before, strict=True):
        index = entry["invocation"]
        edition = args.capture / entry["retained_path"]
        identity = (entry["edition_bytes"], entry["edition_sha256"])
        for prior in (prior_raw, prior_production):
            require((prior["invocation"], prior["edition_bytes"], prior["edition_sha256"])
                    == (index, *identity), f"prior profile pinned different bytes at {index}")

        stem = f"corpus-{index:03}"
        old_raw = invoke(args.previous_conformance_candidate, edition, args.output, stem + "-prior-raw")
        old_production = invoke(args.previous_candidate, edition, args.output, stem + "-prior-production", production=True)
        require(old_raw == prior_raw["candidate"] and old_production == prior_production["candidate"],
                f"profile 15 regression at {index}")
        raw = invoke(args.candidate, edition, args.output, stem + "-raw")
        production = invoke(args.production_candidate, edition, args.output, stem + "-production", production=True)
        reference = None
        if index != target:
            require(raw == old_raw and production == old_production, f"unexpected profile 16 change at {index}")
        else:
            check_target(entry, raw, production)
        if index in expected_matches:
            reference = invoke(args.reference, edition, args.output, stem + "-reference", reference=True)
            compare_semantics(raw, reference, stem)
            require(reference["status"] == "returned" and reference["error"] is None
                    and reference["output_hex"] == entry["reference_stdout_hex"]
                    and (reference["result"] & 255) == entry["reference_exit_code"],
                    f"captured reference result changed at {index}")
        receipts.append({
            "invocation": index, "root_case": entry["root_case"], "category": entry["category"],
            "edition_bytes": identity[0], "edition_sha256": identity[1], "source": str(edition),
            "raw": raw, "production": production, "reference": reference,
        })
    base.write_json(args.output / "corpus.json", receipts)
    matched = [row["invocation"] for row in receipts if row["reference"] is not None]
    roots = sum(row["reference"] is not None and row["category"] == "root_execution" for row in receipts)
    require(matched == expected_matches and roots == 16, "coverage differs from the qualified scope")
    require(all(row["production"]["status"] == "admission_refused" for row in receipts),
            "production corpus admitted an edition without qualified intent")
    return {"invocations": len(receipts), "raw_matches": len(matched), "roots": 38, "root_matches": roots,
            "production_refusals": len(receipts)}


def boundary(args):
    body = [
        "NEW_STRUCT demo::surface", "PUSH_CONST_STR S0", "PUSH_CONST_STR S1", "STR_CONCAT",
        "SET_FIELD label", "GET_FIELD label", "CALL println 1",
        "PUSH_CONST 0", "CAST bool", "CALL println 1",
        "PUSH_CONST 1", "CAST bool", "CALL console__writeln 1", "PUSH_CONST 42", "RET",
    ]
    receipts = []
    for name, concrete in (("plain-record", False), ("concrete-class", True)):
        edition = args.output / f"{name}.nil"
        edition.write_bytes(authored_edition(body, concrete=concrete))
        raw = invoke(args.candidate, edition, args.output, name + "-raw")
        production = invoke(args.production_candidate, edition, args.output, name + "-production", production=True)
        reference = invoke(args.reference, edition, args.output, name + "-reference", reference=True)
        compare_semantics(raw, reference, name)
        require(raw == production and raw["result"] == 42 and raw["output_hex"] == b"titlebar\n0\n1\n".hex()
                and raw["console_calls"] == 3, f"{name} did not exercise admitted production effects")
        denial = invoke(args.production_candidate, edition, args.output, name + "-denied",
                        production=True, ceiling=0)
        require(denial["status"] == "admission_refused" and denial["error"] == "manifest_ceiling"
                and denial["console_calls"] == 0, f"{name} reached an effect outside its ceiling")
        receipts.append({"name": name, "raw": raw, "production": production, "reference": reference, "denial": denial})

    name = "unset-text-field"
    edition = args.output / f"{name}.nil"
    edition.write_bytes(authored_edition(
        ["NEW_STRUCT demo::surface", "GET_FIELD label", "CALL println 1", "PUSH_CONST 42", "RET"],
        concrete=False,
    ))
    raw = invoke(args.candidate, edition, args.output, name + "-raw")
    production = invoke(args.production_candidate, edition, args.output, name + "-production", production=True)
    reference = invoke(args.reference, edition, args.output, name + "-reference", reference=True)
    require(raw == production and raw["status"] == "execution_refused" and raw["error"] == "record_uninitialized"
            and raw["console_calls"] == 0 and raw["output_hex"] == "", "unset text reached the console")
    require(reference["status"] == "returned" and reference["result"] == 42 and reference["output_hex"] == b"0\n".hex(),
            "reference VM's unset-field behavior changed")
    receipts.append({"name": name, "raw": raw, "production": production, "reference": reference, "policy_contrast": True})
    base.write_json(args.output / "boundary.json", receipts)
    return len(receipts)


def qualification(args):
    import program_cross_book_reference as adapter

    require(not args.output.exists(), "output must be a new evidence directory")
    generated, provenance = adapter.generate()
    require(generated == args.reference_source.read_bytes(), "reference source differs from its pinned generator")
    reference_receipt = args.reference_source.with_suffix(".json")
    reference_info = base.strict_json(reference_receipt.read_text())
    require(reference_info["generated_source"] == base.record_tool(args.reference_source)
            and reference_info["adapter_source"] == base.record_tool(Path(adapter.__file__).resolve())
            and all(reference_info.get(key) == value for key, value in provenance.items()),
            "reference provenance differs from its pinned generator")
    capture, _, _, capture_tools, inputs = previous.prior.prior.verify_capture(args.capture)
    inputs.append(base.record_tool(reference_receipt))
    prior = {}
    for name, sha in previous_pins.items():
        path = args.previous_proof / name
        item = base.record_tool(path)
        require(item["sha256"] == sha, f"previous proof changed: {name}")
        inputs.append(item)
        prior[name] = base.strict_json(path.read_text())
    raw_before = prior["corpus-executions.json"]
    production_before = prior["production-corpus-executions.json"]
    require([row["invocation"] for row in raw_before if row["matched"]] == previous.expected_matches,
            "previous raw coverage changed")
    for item in capture_tools["reference_core_archives"] + capture_tools["primary_sources"]:
        require(base.record_tool(Path(item["path"])) == item, "pinned reference dependency changed")
        inputs.append(item)
    for name in ("candidate", "production_candidate", "previous_candidate", "previous_conformance_candidate",
                 "reference", "reference_source"):
        inputs.append(base.record_tool(getattr(args, name)))
    for script in [Path(__file__), Path(adapter.__file__), Path(previous.__file__)]:
        inputs.append(base.record_tool(script.resolve()))
    args.output.mkdir(parents=True)
    base.write_json(args.output / "inputs.json", inputs)
    scoped = boundary(args)
    corpus = replay(args, capture, raw_before, production_before)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs),
            "qualification input changed during execution")
    summary = {"language_profile": 16, "status": "bounded_cross_book_checkpoint_passed",
               "boundary_cases": scoped, "corpus": corpus, "candidate_qualified": False,
               "native_execution": False, "production_admission_waived": False}
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_profile_coverage_extends_only_cross_book(self):
        self.assertEqual(len(expected_matches), 22)
        self.assertEqual(set(expected_matches) - set(previous.expected_matches), {18})

    def test_authored_programs_keep_intent_and_nominal_layout_independent(self):
        body = ["PUSH_CONST 42", "RET"]
        self.assertIn(b"class demo::surface 0", authored_edition(body, annotated=False))
        self.assertNotIn(b"@ai_context", authored_edition(body, annotated=False))
        self.assertIn(b"label: String", authored_edition(body, concrete=False))
        self.assertNotIn(b"class demo::surface 0", authored_edition(body, concrete=False))

    def test_semantic_comparison_checks_console_and_full_return(self):
        result = dict.fromkeys(semantic_fields)
        compare_semantics(result, result, "unit")
        for field in semantic_fields:
            with self.assertRaises(AssertionError):
                compare_semantics(result, {**result, field: 1}, "unit")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    for name in previous.cli_paths:
        parser.add_argument("--" + name, type=lambda path: Path(path).resolve())
    args = parser.parse_args()
    if args.self_test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(proof_tests)
        return 0 if unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful() else 1
    for name in previous.cli_paths:
        if getattr(args, name.replace("-", "_")) is None:
            parser.error("--" + name + " is required")
    try:
        qualification(args)
    except (AssertionError, ValueError, OSError) as error:
        print(f"Cross-book qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
