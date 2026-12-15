#!/usr/bin/env python3
"""Compare two-base dispatch against the pinned NIL VM."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import sys
import unittest

import program_class_twins_proof as previous
from program_hygienic_locals_proof import verify_capture
from program_indexed_storage_proof import cli_paths

base = previous.base
require = previous.require
invoke = previous.invoke
compare_semantics = previous.compare_semantics
target = 11
target_identity = ("class-dispatch.matrix", 6528, "f329e5ef7e25ab604bdfc0c6d76cb87464b0390e8bf9c2d7b25f5aaa9616ea12")
target_output = b"42\n99\n42\n7\nsensor\n"
expected_matches = sorted([*previous.expected_matches, target])
previous_pins = {
    "summary.json": "d83cdcfce1c0871bc1c5e11d23822bb472af680c184df582dbe63ef9f90fe70a",
    "corpus.json": "e4a0271a98396263810d7b5a5cccc6a8ab660966518a14a482a15bd5af252d1f",
}


def two_view_edition():
    return b"""# NIL Textual Module
module root

# String constants
const S0 = "old"
const S1 = "sensor"

# Struct definitions
struct demo::reader
    level: i64
end struct
struct demo::tagged
    tag: String
end struct
struct demo::tagged_reader
    tag: String
    level: i64
end struct

class demo::reader 0
    method read_value demo::reader::read_value "demo::reader" "i64" 1 0 0
end class
class demo::tagged 0
    method tag_of demo::tagged::tag_of "demo::tagged" "text" 0 0 0
end class
class demo::tagged_reader 0
    base demo::reader
    base demo::tagged
    method read_value demo::tagged_reader::read_value "demo::tagged_reader" "i64" 1 0 0
end class

# declaration_line 1
function demo::reader::read_value(self: demo::reader) -> i64:
    STORE_LOCAL self
    LOAD_LOCAL self
    GET_FIELD level
    RET
end function
# declaration_line 2
function demo::tagged::tag_of(self: demo::tagged) -> text:
    STORE_LOCAL self
    LOAD_LOCAL self
    GET_FIELD tag
    RET
end function
# declaration_line 3
function demo::tagged_reader::read_value(self: demo::tagged_reader) -> i64:
    STORE_LOCAL self
    LOAD_LOCAL self
    GET_FIELD level
    PUSH_CONST 10
    ADD i64
    RET
end function

@ai_context("Use two disjoint base views of the same tagged reader")
# declaration_line 4
function main -> i64:
    NEW_STRUCT demo::tagged_reader
    PUSH_CONST 6
    SET_FIELD level
    PUSH_CONST_STR S0
    SET_FIELD tag
    STORE_LOCAL original
    LOAD_LOCAL original
    CLASS_UPCAST demo::reader
    PUSH_CONST 40
    SET_FIELD level
    STORE_LOCAL reader_view
    LOAD_LOCAL original
    CLASS_UPCAST demo::tagged
    PUSH_CONST_STR S1
    SET_FIELD tag
    STORE_LOCAL tagged_view
    LOAD_LOCAL reader_view
    CALL_METHOD demo::reader read_value 1
    CALL println 1
    LOAD_LOCAL tagged_view
    CALL_METHOD demo::tagged tag_of 1
    CALL println 1
    LOAD_LOCAL original
    CALL_METHOD demo::tagged_reader tag_of 1
    CALL println 1
    LOAD_LOCAL original
    GET_FIELD level
    CALL println 1
    PUSH_CONST 42
    RET
end function
"""


def boundary(args):
    edition = two_view_edition()
    path = args.output / "two-views.nil"
    path.write_bytes(edition)
    raw = invoke(args.candidate, path, args.output, "two-views-raw")
    production = invoke(args.production_candidate, path, args.output, "two-views-production", production=True)
    reference = invoke(args.reference, path, args.output, "two-views-reference", reference=True)
    compare_semantics(raw, reference, "two views")
    require(raw == production and raw["result"] == 42 and raw["output_hex"] == b"50\nsensor\nsensor\n40\n".hex()
            and raw["console_calls"] == 4, "disjoint base views did not share the correct state")
    denied = invoke(args.production_candidate, path, args.output, "two-views-denied",
                    production=True, ceiling=0)
    require(denied["status"] == "admission_refused" and denied["error"] == "manifest_ceiling"
            and denied["console_calls"] == 0, "two-base dispatch changed the authority boundary")

    hidden = args.output / "hidden-field.nil"
    hidden.write_bytes(edition.replace(b"LOAD_LOCAL original\n    GET_FIELD level",
                                       b"LOAD_LOCAL tagged_view\n    GET_FIELD level"))
    refused = invoke(args.candidate, hidden, args.output, "hidden-field-raw")
    require(refused["status"] == "validation_refused" and refused["console_calls"] == 0,
            "the second base view exposed the first base's field")
    base.write_json(args.output / "boundary.json", {
        "raw": raw, "production": production, "reference": reference,
        "ceiling_zero": denied, "hidden_field": refused,
    })


def replay(args, capture, previous_corpus):
    receipts = []
    for entry, old in zip(capture, previous_corpus, strict=True):
        index = entry["invocation"]
        path = args.capture / entry["retained_path"]
        identity = (entry["root_case"], entry["edition_bytes"], entry["edition_sha256"])
        require((old["root_case"], old["edition_bytes"], old["edition_sha256"]) == identity
                and (old["invocation"], old["category"]) == (index, entry["category"]),
                f"profile 18 replay identity changed at {index}")
        stem = f"corpus-{index:03}"
        old_raw = invoke(args.previous_conformance_candidate, path, args.output, stem + "-prior-raw")
        old_production = invoke(args.previous_candidate, path, args.output, stem + "-prior-production", production=True)
        require((old_raw, old_production) == (old["raw"], old["production"]), f"profile 18 regression at {index}")
        raw = invoke(args.candidate, path, args.output, stem + "-raw")
        production = invoke(args.production_candidate, path, args.output, stem + "-production", production=True)
        if index == target:
            require(identity == target_identity, "complete two-base target identity changed")
            require(raw["result"] == 0 and raw["output_hex"] == target_output.hex()
                    and raw["console_calls"] == 5 and raw["output_bytes"] == len(target_output),
                    "complete two-base target result or console accounting differs")
            require(production["status"] == "admission_refused" and production["error"] == "manifest_intent",
                    "the unchanged target needs authored main intent")
        else:
            require((raw, production) == (old_raw, old_production), f"unexpected profile 19 change at {index}")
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
    require(matched == expected_matches and roots == 20, "coverage differs from the qualified scope")
    require(all(row["production"]["status"] == "admission_refused" for row in receipts),
            "production corpus admitted an edition without qualified intent")
    return {"invocations": len(receipts), "raw_matches": len(matched), "roots": 38, "root_matches": roots,
            "production_refusals": len(receipts)}


def qualification(args):
    import program_disjoint_classes_reference as adapter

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
        require(item["sha256"] == sha, f"profile 18 proof changed: {name}")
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
    summary = {"language_profile": 19, "status": "bounded_disjoint_classes_checkpoint_passed",
               "corpus": corpus, "candidate_qualified": False, "native_execution": False,
               "production_admission_waived": False}
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_scope_and_exact_output(self):
        self.assertEqual(len(expected_matches), 26)
        self.assertEqual(set(expected_matches) - set(previous.expected_matches), {11})
        self.assertEqual(len(target_output), 18)

    def test_fixture_uses_two_views_of_one_allocation(self):
        source = two_view_edition()
        self.assertEqual(source.count(b"NEW_STRUCT demo::tagged_reader"), 1)
        self.assertIn(b"CLASS_UPCAST demo::reader\n    PUSH_CONST 40\n    SET_FIELD level", source)
        self.assertIn(b"CLASS_UPCAST demo::tagged\n    PUSH_CONST_STR S1\n    SET_FIELD tag", source)
        self.assertIn(b"CALL_METHOD demo::tagged_reader tag_of 1", source)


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
        print(f"Two-base qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
