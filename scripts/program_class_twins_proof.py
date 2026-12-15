#!/usr/bin/env python3
"""Compare the retained class twins and nested dispatch against the pinned NIL VM."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import sys
import unittest

import program_cross_language_proof as previous

base = previous.base
require = previous.require
invoke = previous.invoke
compare_semantics = previous.compare_semantics
targets = {
    12: ("classes-twin.ny", 8038, "49c1ddc628d6eb5b70449cb4823bc4dcf2c01e42987c5805f8b23d8d83aa9b33"),
    13: ("classes.matrix", 8051, "66c904ea80766d334558e7c0dd8bc00cf2c14635b6758d147b7985bd524857ad"),
}
target_output = b"41\n42\n82\n42\nreader\n42\n20\n42\n84\n42\n"
expected_matches = sorted([*previous.expected_matches, *targets])
previous_pins = {
    "summary.json": "688498ac225ca6f358504645cbba86dc95e7a950cc0e19dd7eb670b0189ab39f",
    "corpus.json": "4cd893a1e9f9228b0875c47f14fc1d3acfc39e5329ad53fb43fe9ea734e2288d",
}


def nested_edition():
    return b"""# NIL Textual Module
module root

# Struct definitions
struct demo::reader
    level: i64
end struct
struct demo::source
    level: i64
end struct
struct demo::offset_reader
    offset: i64
    level: i64
end struct

class demo::reader 1
    method read_value - "demo::reader" "i64" 1 1 0
    method relay demo::reader::relay "demo::reader" "i64" 0 0 0
end class
class demo::source 0
    base demo::reader
    method read_value demo::source::read_value "demo::source" "i64" 1 0 0
end class
class demo::offset_reader 0
    base demo::source
    method read_value demo::offset_reader::read_value "demo::offset_reader" "i64" 1 0 0
end class

# declaration_line 1
function demo::reader::relay(self: demo::reader) -> i64:
    STORE_LOCAL self
    LOAD_LOCAL self
    CALL_METHOD demo::reader read_value 1
    PUSH_CONST 1
    ADD i64
    RET
end function
# declaration_line 2
function demo::source::read_value(self: demo::source) -> i64:
    STORE_LOCAL self
    LOAD_LOCAL self
    GET_FIELD level
    RET
end function
# declaration_line 3
function demo::offset_reader::read_value(self: demo::offset_reader) -> i64:
    STORE_LOCAL self
    LOAD_LOCAL self
    GET_FIELD level
    LOAD_LOCAL self
    GET_FIELD offset
    ADD i64
    RET
end function

@ai_context("Keep the concrete reader through an inherited call and abstract slot")
# declaration_line 4
function main -> i64:
    NEW_STRUCT demo::offset_reader
    PUSH_CONST 7
    SET_FIELD level
    PUSH_CONST 3
    SET_FIELD offset
    STORE_LOCAL original
    LOAD_LOCAL original
    CALL_METHOD demo::offset_reader relay 1
    CALL println 1
    LOAD_LOCAL original
    CLASS_UPCAST demo::reader
    PUSH_CONST 40
    SET_FIELD level
    STORE_LOCAL ancestor
    LOAD_LOCAL original
    CALL_METHOD demo::offset_reader relay 1
    CALL println 1
    LOAD_LOCAL ancestor
    CALL_METHOD demo::reader read_value 1
    CALL println 1
    LOAD_LOCAL original
    GET_FIELD offset
    CALL println 1
    PUSH_CONST 42
    RET
end function
"""


def boundary(args):
    path = args.output / "nested-call.nil"
    path.write_bytes(nested_edition())
    raw = invoke(args.candidate, path, args.output, "nested-call-raw", frames=3)
    production = invoke(args.production_candidate, path, args.output, "nested-call-production",
                        production=True, frames=3)
    reference = invoke(args.reference, path, args.output, "nested-call-reference", reference=True)
    compare_semantics(raw, reference, "nested call")
    require(raw == production and raw["result"] == 42 and raw["output_hex"] == b"11\n44\n43\n3\n".hex()
            and raw["console_calls"] == 4, "nested call or alias behavior differs")
    shallow = invoke(args.production_candidate, path, args.output, "nested-call-frame-limit",
                     production=True, frames=2)
    require(shallow["status"] == "execution_refused" and shallow["error"] == "frame_limit"
            and shallow["console_calls"] == 0, "nested dispatch bypassed the normal frame limit")
    denied = invoke(args.production_candidate, path, args.output, "nested-call-denied",
                    production=True, ceiling=0)
    require(denied["status"] == "admission_refused" and denied["error"] == "manifest_ceiling"
            and denied["console_calls"] == 0, "abstract slots changed the console authority boundary")
    base.write_json(args.output / "boundary.json", {
        "raw": raw, "production": production, "reference": reference,
        "frame_limit": shallow, "ceiling_zero": denied,
    })


def replay(args, capture, previous_corpus):
    receipts = []
    for entry, old in zip(capture, previous_corpus, strict=True):
        index = entry["invocation"]
        path = args.capture / entry["retained_path"]
        identity = (entry["root_case"], entry["edition_bytes"], entry["edition_sha256"])
        require((old["root_case"], old["edition_bytes"], old["edition_sha256"]) == identity
                and (old["invocation"], old["category"]) == (index, entry["category"]),
                f"profile 17 replay identity changed at {index}")
        stem = f"corpus-{index:03}"
        old_raw = invoke(args.previous_conformance_candidate, path, args.output, stem + "-prior-raw")
        old_production = invoke(args.previous_candidate, path, args.output, stem + "-prior-production", production=True)
        require((old_raw, old_production) == (old["raw"], old["production"]), f"profile 17 regression at {index}")
        raw = invoke(args.candidate, path, args.output, stem + "-raw")
        production = invoke(args.production_candidate, path, args.output, stem + "-production", production=True)
        if index in targets:
            require(identity == targets[index], f"class twin identity changed at {index}")
            require(raw["result"] == 0 and raw["output_hex"] == target_output.hex()
                    and raw["console_calls"] == 10 and raw["output_bytes"] == len(target_output),
                    f"class twin result, output or console accounting differs at {index}")
            require(production["status"] == "admission_refused" and production["error"] == "manifest_intent",
                    f"unmodified class twin still needs authored main intent at {index}")
        else:
            require((raw, production) == (old_raw, old_production), f"unexpected profile 18 change at {index}")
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
    require(matched == expected_matches and roots == 19, "coverage differs from the qualified scope")
    require(all(row["production"]["status"] == "admission_refused" for row in receipts),
            "production corpus admitted an edition without qualified intent")
    return {"invocations": len(receipts), "raw_matches": len(matched), "roots": 38, "root_matches": roots,
            "production_refusals": len(receipts)}


def qualification(args):
    import program_class_twins_reference as adapter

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
        require(item["sha256"] == sha, f"profile 17 proof changed: {name}")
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
    summary = {"language_profile": 18, "status": "bounded_class_twins_checkpoint_passed",
               "corpus": corpus, "candidate_qualified": False, "native_execution": False,
               "production_admission_waived": False}
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_scope_and_exact_output(self):
        self.assertEqual(len(expected_matches), 25)
        self.assertEqual(set(expected_matches) - set(previous.expected_matches), {12, 13})
        self.assertEqual(len(target_output.splitlines()), 10)
        self.assertEqual(len(target_output), 34)

    def test_nested_fixture_covers_abstract_view_and_original_alias(self):
        source = nested_edition()
        self.assertIn(b'method read_value - "demo::reader" "i64" 1 1 0', source)
        self.assertIn(b"CALL_METHOD demo::offset_reader relay 1", source)
        self.assertIn(b"CLASS_UPCAST demo::reader\n    PUSH_CONST 40\n    SET_FIELD level", source)
        self.assertIn(b"LOAD_LOCAL original\n    GET_FIELD offset", source)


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
        print(f"Class twin qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
