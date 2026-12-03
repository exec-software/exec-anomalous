#!/usr/bin/env python3
"""Qualify bounded class dispatch against the pinned NIL VM."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import sys
import unittest

import program_cross_book_proof as previous
from program_hygienic_locals_proof import verify_capture
from program_indexed_storage_proof import cli_paths

base = previous.base
require = previous.require
invoke = previous.invoke
compare_semantics = previous.compare_semantics
target = 19
target_hash = "5fd166bae018b0a57784d359ee368a451b86f69acd9eeac38bdcc4df85fa2594"
target_output = b"42\nsecondary\n84\nprimary\n40\n42\n42\n"
expected_matches = sorted([*previous.expected_matches, target])
previous_pins = {
    "summary.json": "91fa591cbe1b855ded909bee6d3a2e4fabfd6a758a27fd4bf0220010517d5980",
    "corpus.json": "5fbf372e0e7982ed1377253baf705b0561b3dd5b3979bc77fd3b515f5b23c842",
}


def alias_edition():
    return b"""# NIL Textual Module
module root

# Struct definitions
struct demo::base
    offset: i64
end struct
struct demo::derived
    bonus: i64
    offset: i64
end struct

class demo::base 0
    method sample demo::base::sample "demo::base" "i64" 1 0 1 "i64"
end class
class demo::derived 0
    base demo::base
    method sample demo::derived::sample "demo::derived" "i64" 1 0 1 "i64"
end class

# declaration_line 1
function demo::base::sample(self: demo::base, raw: i64) -> i64:
    STORE_LOCAL raw
    STORE_LOCAL self
    LOAD_LOCAL raw
    LOAD_LOCAL self
    GET_FIELD offset
    ADD i64
    RET
end function
# declaration_line 2
function demo::derived::sample(self: demo::derived, raw: i64) -> i64:
    STORE_LOCAL raw
    STORE_LOCAL self
    LOAD_LOCAL raw
    LOAD_LOCAL self
    GET_FIELD offset
    ADD i64
    LOAD_LOCAL self
    GET_FIELD bonus
    ADD i64
    RET
end function

@ai_context("Call a Ny-style override on the same object through its base view")
# declaration_line 3
function main -> i64:
    NEW_STRUCT demo::derived
    PUSH_CONST 2
    SET_FIELD offset
    PUSH_CONST 3
    SET_FIELD bonus
    STORE_LOCAL derived
    LOAD_LOCAL derived
    CLASS_UPCAST demo::base
    PUSH_CONST 6
    SET_FIELD offset
    STORE_LOCAL viewed
    LOAD_LOCAL derived
    GET_FIELD bonus
    CALL println 1
    LOAD_LOCAL derived
    GET_FIELD offset
    CALL println 1
    LOAD_LOCAL viewed
    PUSH_CONST 40
    CALL_METHOD demo::base sample 2
    CALL println 1
    NEW_STRUCT demo::base
    PUSH_CONST 1
    SET_FIELD offset
    PUSH_CONST 40
    CALL_METHOD demo::base sample 2
    CALL println 1
    PUSH_CONST 42
    RET
end function
"""


def boundary(args):
    path = args.output / "shared-object.nil"
    path.write_bytes(alias_edition())
    raw = invoke(args.candidate, path, args.output, "shared-object-raw")
    production = invoke(args.production_candidate, path, args.output, "shared-object-production", production=True)
    reference = invoke(args.reference, path, args.output, "shared-object-reference", reference=True)
    compare_semantics(raw, reference, "shared object")
    require(raw == production and raw["result"] == 42 and raw["output_hex"] == b"3\n6\n49\n41\n".hex()
            and raw["console_calls"] == 4, "the base and derived views did not share the correct fields or dispatch")
    denied = invoke(args.production_candidate, path, args.output, "shared-object-denied", production=True, ceiling=0)
    require(denied["status"] == "admission_refused" and denied["error"] == "manifest_ceiling"
            and denied["console_calls"] == 0, "dispatch changed the console authority boundary")
    base.write_json(args.output / "boundary.json", {
        "raw": raw, "production": production, "reference": reference, "ceiling_zero": denied,
    })


def replay(args, capture, previous_corpus):
    receipts = []
    for entry, old in zip(capture, previous_corpus, strict=True):
        index = entry["invocation"]
        path = args.capture / entry["retained_path"]
        identity = (entry["edition_bytes"], entry["edition_sha256"])
        require((old["invocation"], old["edition_bytes"], old["edition_sha256"]) == (index, *identity)
                and (old["root_case"], old["category"]) == (entry["root_case"], entry["category"]),
                f"profile 16 replay identity changed at {index}")
        stem = f"corpus-{index:03}"
        old_raw = invoke(args.previous_conformance_candidate, path, args.output, stem + "-prior-raw")
        old_production = invoke(args.previous_candidate, path, args.output, stem + "-prior-production", production=True)
        require((old_raw, old_production) == (old["raw"], old["production"]), f"profile 16 regression at {index}")
        raw = invoke(args.candidate, path, args.output, stem + "-raw")
        production = invoke(args.production_candidate, path, args.output, stem + "-production", production=True)
        if index == target:
            require(entry["root_case"] == "cross-language.matrix" and identity == (5980, target_hash),
                    "complete target identity changed")
            require(raw["result"] == 0 and raw["output_hex"] == target_output.hex()
                    and raw["console_calls"] == 7 and raw["output_bytes"] == len(target_output),
                    "complete target result, output or console accounting differs")
            require(production["status"] == "admission_refused" and production["error"] == "manifest_intent",
                    "the unchanged target must still require authored main intent")
        else:
            require((raw, production) == (old_raw, old_production), f"unexpected profile 17 change at {index}")
        reference = None
        if index in expected_matches:
            reference = invoke(args.reference, path, args.output, stem + "-reference", reference=True)
            compare_semantics(raw, reference, stem)
            require(reference["status"] == "returned" and reference["error"] is None
                    and reference["output_hex"] == entry["reference_stdout_hex"]
                    and (reference["result"] & 255) == entry["reference_exit_code"],
                    f"retained reference result changed at {index}")
        receipts.append({
            "invocation": index, "root_case": entry["root_case"], "category": entry["category"],
            "edition_bytes": identity[0], "edition_sha256": identity[1], "source": str(path),
            "raw": raw, "production": production, "reference": reference,
        })
    base.write_json(args.output / "corpus.json", receipts)
    matched = [row["invocation"] for row in receipts if row["reference"] is not None]
    roots = sum(row["reference"] is not None and row["category"] == "root_execution" for row in receipts)
    require(matched == expected_matches and roots == 17, "coverage differs from the qualified scope")
    require(all(row["production"]["status"] == "admission_refused" for row in receipts),
            "production corpus admitted an edition without qualified intent")
    return {"invocations": len(receipts), "raw_matches": len(matched), "roots": 38, "root_matches": roots,
            "production_refusals": len(receipts)}


def qualification(args):
    import program_cross_language_reference as adapter

    require(not args.output.exists(), "output must be a new evidence directory")
    generated, provenance = adapter.generate()
    require(generated == args.reference_source.read_bytes(), "reference source differs from its pinned generator")
    reference_receipt = args.reference_source.with_suffix(".json")
    info = base.strict_json(reference_receipt.read_text())
    require(info["generated_source"] == base.record_tool(args.reference_source)
            and info["adapter_source"] == base.record_tool(Path(adapter.__file__).resolve())
            and all(info.get(key) == value for key, value in provenance.items()), "reference provenance differs")
    capture, _, _, tools, inputs = verify_capture(args.capture)
    inputs.append(base.record_tool(reference_receipt))
    prior = {}
    for name, sha in previous_pins.items():
        path = args.previous_proof / name
        item = base.record_tool(path)
        require(item["sha256"] == sha, f"profile 16 proof changed: {name}")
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
    summary = {"language_profile": 17, "status": "bounded_cross_language_checkpoint_passed",
               "corpus": corpus, "candidate_qualified": False, "native_execution": False,
               "production_admission_waived": False}
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_scope_extends_only_cross_language(self):
        self.assertEqual(len(expected_matches), 23)
        self.assertEqual(set(expected_matches) - set(previous.expected_matches), {19})
        self.assertEqual(len(target_output), 33)

    def test_alias_fixture_uses_same_object_through_both_views(self):
        source = alias_edition()
        self.assertEqual(source.count(b"NEW_STRUCT demo::derived"), 1)
        self.assertIn(b"CLASS_UPCAST demo::base\n    PUSH_CONST 6\n    SET_FIELD offset", source)
        self.assertIn(b"LOAD_LOCAL derived\n    GET_FIELD offset", source)
        self.assertEqual(source.count(b"CALL_METHOD demo::base sample 2"), 2)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    for name in cli_paths:
        parser.add_argument("--" + name, type=lambda path: Path(path).resolve())
    args = parser.parse_args()
    if args.self_test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(proof_tests)
        return 0 if unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful() else 1
    for name in cli_paths:
        if getattr(args, name.replace("-", "_")) is None:
            parser.error("--" + name + " is required")
    try:
        qualification(args)
    except (AssertionError, ValueError, OSError) as error:
        print(f"Cross-language qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
