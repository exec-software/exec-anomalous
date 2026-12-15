#!/usr/bin/env python3
"""Compare typed choice records against the pinned NIL VM."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import sys
import unittest

import program_disjoint_classes_proof as previous

base = previous.base
require = previous.require
invoke = previous.invoke
compare_semantics = previous.compare_semantics
target = 39
target_identity = ("stdlib-choice-in-record.matrix", 8024,
                   "76453d91db920c6fbf339e992b5bdb425abf7c1ebde1a501c88bf88a047dc28f")
target_output = b"WIDGET x12\nunknown sku: GHOST\nWIDGET x12\n7\nunknown sku: GHOST\nabsent\n"
expected_matches = sorted([*previous.expected_matches, target])
previous_pins = {
    "summary.json": "ed4a0a2333ab639aa7ad6d18b81064070eb1378a751fe641a08a29ce133da209",
    "corpus.json": "58b28639dcfd37f296811ca7141507523e41e17885592271095d3f9488bc87db",
}
result_layout = "nil::std::core::Result<demo::item,text>"
option_layout = "nil::std::core::Option<i64>"


def choice_edition(body):
    header = br"""# NIL Textual Module
module root

# String constants
const S0 = "bad\t"
const S1 = "sku"
const S2 = "bad\tsku"

# Struct definitions
struct demo::item
    quantity: i64
end struct
struct demo::slot
    outcome: Result<demo::item, String>
    amount: Option<i64>
end struct

# Enum definitions
enum nil::std::core::Result<demo::item,text>
    Ok: demo::item
    Error: text
end enum
enum nil::std::core::Option<i64>
    Some: i64
    None
end enum

@ai_context("Round-trip typed choices through nominal record fields")
# declaration_line 1
function main -> i64:
"""
    return header + "".join(f"    {line}\n" for line in body).encode() + b"end function\n"


def alias_edition():
    return choice_edition([
        "NEW_STRUCT demo::item", "PUSH_CONST 6", "SET_FIELD quantity", "STORE_LOCAL original",
        "NEW_STRUCT demo::slot", "LOAD_LOCAL original",
        f"NEW_VARIANT Result::Ok 1 {result_layout} demo::item", "SET_FIELD outcome",
        f"NEW_VARIANT Option::None 0 {option_layout} void", "SET_FIELD amount", "STORE_LOCAL slot",
        "LOAD_LOCAL slot", "GET_FIELD outcome", "STORE_LOCAL old_success",
        "LOAD_LOCAL slot", "GET_FIELD amount", "STORE_LOCAL old_absence",
        "LOAD_LOCAL original", "PUSH_CONST 42", "SET_FIELD quantity", "STORE_LOCAL original",
        "LOAD_LOCAL slot", "PUSH_CONST_STR S0", "PUSH_CONST_STR S1", "STR_CONCAT",
        f"NEW_VARIANT Result::Error 1 {result_layout} text", "SET_FIELD outcome",
        "PUSH_CONST 7", f"NEW_VARIANT Option::Some 1 {option_layout} i64",
        "SET_FIELD amount", "STORE_LOCAL slot",
        "LOAD_LOCAL old_success", f"UNWRAP_VARIANT 1 {result_layout} demo::item",
        "GET_FIELD quantity", "CALL println 1",
        "LOAD_LOCAL slot", "GET_FIELD outcome", f"UNWRAP_VARIANT 1 {result_layout} text",
        "PUSH_CONST_STR S2", "CMP_EQ", "CALL println 1",
        "LOAD_LOCAL slot", "GET_FIELD outcome", f"UNWRAP_VARIANT 1 {result_layout} text",
        "PUSH_CONST_STR S0", "CMP_EQ", "CALL println 1",
        "LOAD_LOCAL slot", "GET_FIELD amount", f"UNWRAP_VARIANT 1 {option_layout} i64",
        "CALL println 1", "LOAD_LOCAL old_absence", f"IS_VARIANT Option::None {option_layout} void",
        "CALL println 1", "PUSH_CONST 42", "RET",
    ])


def boundary(args):
    path = args.output / "choice-alias.nil"
    path.write_bytes(alias_edition())
    raw = invoke(args.candidate, path, args.output, "choice-alias-raw")
    production = invoke(args.production_candidate, path, args.output, "choice-alias-production", production=True)
    reference = invoke(args.reference, path, args.output, "choice-alias-reference", reference=True)
    compare_semantics(raw, reference, "choice alias")
    require(raw == production and raw["result"] == 42 and raw["output_hex"] == b"42\n1\n0\n7\n1\n".hex()
            and raw["console_calls"] == 5, "stored choices, aliases or decoded text differ")
    denied = invoke(args.production_candidate, path, args.output, "choice-alias-denied",
                    production=True, ceiling=0)
    require(denied["status"] == "admission_refused" and denied["error"] == "manifest_ceiling"
            and denied["console_calls"] == 0, "typed choices changed the console authority boundary")

    negatives = []
    cases = (
        ("absent-payload", [f"NEW_VARIANT Option::None 0 {option_layout} void",
                            f"UNWRAP_VARIANT 1 {option_layout} i64", "RET"], "enum_shape"),
        ("uninitialized-field", ["NEW_STRUCT demo::slot", "GET_FIELD amount", "POP", "PUSH_CONST 42", "RET"],
         "record_uninitialized"),
    )
    for name, body, error in cases:
        fixture = args.output / f"{name}.nil"
        fixture.write_bytes(choice_edition(body))
        receipt = invoke(args.production_candidate, fixture, args.output, name, production=True, ceiling=0)
        require(receipt["status"] == "execution_refused" and receipt["error"] == error
                and receipt["console_calls"] == 0, f"{name} did not enforce the exact bounded shape")
        negatives.append({"name": name, "receipt": receipt})
    base.write_json(args.output / "boundary.json", {
        "raw": raw, "production": production, "reference": reference,
        "ceiling_zero": denied, "negative": negatives,
    })


def replay(args, capture, previous_corpus):
    receipts = []
    for entry, old in zip(capture, previous_corpus, strict=True):
        index = entry["invocation"]
        path = args.capture / entry["retained_path"]
        identity = (entry["root_case"], entry["edition_bytes"], entry["edition_sha256"])
        require((old["root_case"], old["edition_bytes"], old["edition_sha256"]) == identity
                and (old["invocation"], old["category"]) == (index, entry["category"]),
                f"profile 19 replay identity changed at {index}")
        stem = f"corpus-{index:03}"
        old_raw = invoke(args.previous_conformance_candidate, path, args.output, stem + "-prior-raw")
        old_production = invoke(args.previous_candidate, path, args.output, stem + "-prior-production", production=True)
        require((old_raw, old_production) == (old["raw"], old["production"]), f"profile 19 regression at {index}")
        raw = invoke(args.candidate, path, args.output, stem + "-raw")
        production = invoke(args.production_candidate, path, args.output, stem + "-production", production=True)
        if index == target:
            require(identity == target_identity, "complete choice-record target identity changed")
            require(raw["result"] == 0 and raw["output_hex"] == target_output.hex()
                    and raw["console_calls"] == 6 and raw["output_bytes"] == len(target_output),
                    "complete choice-record target result or console accounting differs")
            require(production["status"] == "admission_refused" and production["error"] == "manifest_intent",
                    "the unchanged target needs authored main intent")
        else:
            require((raw, production) == (old_raw, old_production), f"unexpected profile 20 change at {index}")
        reference = None
        if index in expected_matches:
            reference = invoke(args.reference, path, args.output, stem + "-reference", reference=True)
            compare_semantics(raw, reference, stem)
            require(reference["status"] == "returned" and reference["error"] is None
                    and reference["output_hex"] == entry["reference_stdout_hex"]
                    and (reference["result"] & 255) == entry["reference_exit_code"],
                    f"retained reference result changed at {index}")
        receipts.append({
            "invocation": index, "root_case": identity[0], "category": entry["category"],
            "edition_bytes": identity[1], "edition_sha256": identity[2], "source": str(path),
            "raw": raw, "production": production, "reference": reference,
        })
    base.write_json(args.output / "corpus.json", receipts)
    matched = [row["invocation"] for row in receipts if row["reference"] is not None]
    roots = sum(row["reference"] is not None and row["category"] == "root_execution" for row in receipts)
    require(matched == expected_matches and roots == 21, "coverage differs from the qualified scope")
    require(all(row["production"]["status"] == "admission_refused" for row in receipts),
            "production corpus admitted an edition without qualified intent")
    return {"invocations": len(receipts), "raw_matches": len(matched), "roots": 38, "root_matches": roots,
            "production_refusals": len(receipts)}


def qualification(args):
    import program_choice_records_reference as adapter

    require(not args.output.exists(), "output must be a new evidence directory")
    generated, provenance = adapter.generate()
    require(generated == args.reference_source.read_bytes(), "reference source differs from its pinned generator")
    reference_receipt = args.reference_source.with_suffix(".json")
    info = base.strict_json(reference_receipt.read_text())
    require(info["generated_source"] == base.record_tool(args.reference_source)
            and info["adapter_source"] == base.record_tool(Path(adapter.__file__).resolve())
            and all(info.get(key) == value for key, value in provenance.items()), "reference provenance differs")
    capture, _, _, tools, inputs = previous.verify_capture(args.capture)
    inputs.append(base.record_tool(reference_receipt))
    prior = {}
    for name, sha in previous_pins.items():
        path = args.previous_proof / name
        item = base.record_tool(path)
        require(item["sha256"] == sha, f"profile 19 proof changed: {name}")
        inputs.append(item)
        prior[name] = base.strict_json(path.read_text())
    for item in tools["reference_core_archives"] + tools["primary_sources"]:
        require(base.record_tool(Path(item["path"])) == item, "pinned reference dependency changed")
        inputs.append(item)
    for name in ("candidate", "production_candidate", "previous_candidate", "previous_conformance_candidate",
                 "reference", "reference_source"):
        inputs.append(base.record_tool(getattr(args, name)))
    for script in [Path(__file__), Path(adapter.__file__), Path(previous.__file__)]:
        inputs.append(base.record_tool(script.resolve()))
    args.output.mkdir(parents=True)
    base.write_json(args.output / "inputs.json", inputs)
    boundary(args)
    corpus = replay(args, capture, prior["corpus.json"])
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "qualification input changed")
    summary = {"language_profile": 20, "status": "bounded_choice_records_checkpoint_passed",
               "corpus": corpus, "candidate_qualified": False, "native_execution": False,
               "production_admission_waived": False}
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_scope_and_exact_output(self):
        self.assertEqual(len(expected_matches), 27)
        self.assertEqual(set(expected_matches) - set(previous.expected_matches), {39})
        self.assertEqual(len(target_output), 69)

    def test_fixture_preserves_choice_aliases_and_decodes_text(self):
        source = alias_edition()
        self.assertEqual(source.count(b"NEW_STRUCT demo::item"), 1)
        self.assertIn(b"STORE_LOCAL old_success", source)
        self.assertIn(b"STORE_LOCAL old_absence", source)
        self.assertIn(br'const S2 = "bad\tsku"', source)
        self.assertEqual(source.count(b"CMP_EQ"), 2)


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
        print(f"Choice-record qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
