#!/usr/bin/env python3
"""Compare bounded binary NIL v5 editions against the pinned NIL VM."""

import argparse
import json
from pathlib import Path
import sys
import unittest

import program_binary_v5_reference as adapter
import program_choice_records_proof as previous
from program_hygienic_locals_proof import verify_capture
from program_indexed_storage_proof import cli_paths

base = previous.base
require = previous.require
invoke = previous.invoke
compare_semantics = previous.compare_semantics
text_target = 4
binary_target = 5
target_identity = (None, 3158, "e0bbd8408193c3c4991ab7e3104db032de77e0b7de0157b7c38f114c72c19887")
expected_matches = sorted([*previous.expected_matches, binary_target])
previous_pins = {
    "summary.json": "c7a77cc7310abf3f77bb1de0c9ece7842923b60991a2a7f084cffacc9f3fbf4a",
    "corpus.json": "a93a51ea2d7c3787a56948be84878fcaf812325069de7246c67c2fa94fbdd579",
}
binary_header = b"NIL\0\x05\0\0\0\0\0\0\0\x07\0\0\0"


def require_empty_refusal(receipt, status, error):
    require(receipt["status"] == status and receipt["error"] == error
            and receipt["result"] is None and receipt["output_hex"] == ""
            and receipt["instructions"] == receipt["console_calls"] == receipt["output_bytes"] == 0,
            f"expected {status}/{error} before execution")


def boundary(args):
    binary, text = args.authored_binary, args.authored_text
    require(binary.read_bytes().startswith(binary_header), "fresh edition is not unannotated-schema binary v5")
    reference = invoke(args.reference, binary, args.output, "authored-binary-reference", reference=True)
    reference_text = invoke(args.reference, text, args.output, "authored-text-reference", reference=True)
    compare_semantics(reference, reference_text, "authored reference editions")
    raw = invoke(args.candidate, binary, args.output, "authored-binary-raw")
    production = invoke(args.production_candidate, binary, args.output, "authored-binary-production", production=True)
    text_production = invoke(args.production_candidate, text, args.output, "authored-text-production", production=True)
    compare_semantics(raw, reference, "authored binary")
    require(raw == production == text_production and production["result"] == 7
            and production["output_hex"] == b"meter\n21\n".hex() and production["console_calls"] == 2
            and len(production["source_debug"]) == 32
            and sum(len(row["bindings"]) for row in production["source_debug"]) == 42,
            "authored binary and text execution differ")
    denied = invoke(args.production_candidate, binary, args.output, "authored-denied", production=True, ceiling=0)
    require_empty_refusal(denied, "admission_refused", "manifest_ceiling")
    raw_denied = invoke(args.candidate, binary, args.output, "authored-raw-denied", ceiling=0)
    require_empty_refusal(raw_denied, "validation_refused", "manifest_ceiling")

    escaped_raw = invoke(args.candidate, args.escaped_binary, args.output, "escaped-binary-raw")
    escaped = invoke(args.production_candidate, args.escaped_binary, args.output, "escaped-binary-production",
                     production=True)
    escaped_text = invoke(args.production_candidate, args.escaped_text, args.output, "escaped-text-production",
                          production=True)
    escaped_reference = invoke(args.reference, args.escaped_binary, args.output, "escaped-binary-reference",
                               reference=True)
    compare_semantics(escaped, escaped_reference, "escaped binary")
    require(escaped_raw == escaped == escaped_text and escaped["result"] == 0
            and escaped["console_calls"] == 3
            and escaped["output_hex"] == b'a\tb\nc\na\\tb\\nc\n"abc"\n'.hex(),
            "escaped binary constants differ from text")

    data = binary.read_bytes()
    escaped_data = args.escaped_binary.read_bytes()
    decoded = b"a\tb\nc"
    require(escaped_data.count(decoded) == 1, "escaped binary constant is missing or ambiguous")
    negatives = []
    for name, changed, error in (
        ("truncated", data[:-1], "manifest_layout"),
        ("trailing-byte", data + b"\0", "manifest_layout"),
        ("unknown-flags", data[:8] + b"\x04" + data[9:], "manifest_encoding"),
        ("unsupported-version", data[:4] + b"\x04" + data[5:], "manifest_version"),
        ("unrepresentable-control", escaped_data.replace(decoded, b"a\x08b\nc"), "manifest_syntax"),
    ):
        path = args.output / f"{name}.nil"
        path.write_bytes(changed)
        rejected = invoke(args.production_candidate, path, args.output, name, production=True)
        raw_rejected = invoke(args.candidate, path, args.output, name + "-raw")
        require_empty_refusal(rejected, "admission_refused", error)
        require_empty_refusal(raw_rejected, "validation_refused", error)
        negatives.append({"name": name, "raw": raw_rejected, "production": rejected})
    base.write_json(args.output / "boundary.json", {
        "raw": raw, "production": production, "text_production": text_production, "reference": reference,
        "binary_denied": denied, "raw_denied": raw_denied, "negative": negatives,
        "escaped": {"raw": escaped_raw, "production": escaped, "text": escaped_text, "reference": escaped_reference},
    })


def replay(args, capture, previous_corpus):
    receipts = []
    for entry, old in zip(capture, previous_corpus, strict=True):
        index = entry["invocation"]
        path = args.capture / entry["retained_path"]
        identity = (entry["root_case"], entry["edition_bytes"], entry["edition_sha256"])
        require((old["root_case"], old["edition_bytes"], old["edition_sha256"]) == identity
                and (old["invocation"], old["category"]) == (index, entry["category"]),
                f"profile 20 replay identity changed at {index}")
        stem = f"corpus-{index:03}"
        old_raw = invoke(args.previous_conformance_candidate, path, args.output, stem + "-prior-raw")
        old_production = invoke(args.previous_candidate, path, args.output, stem + "-prior-production", production=True)
        require((old_raw, old_production) == (old["raw"], old["production"]), f"profile 20 regression at {index}")
        raw = invoke(args.candidate, path, args.output, stem + "-raw")
        production = invoke(args.production_candidate, path, args.output, stem + "-production", production=True)
        if index == binary_target:
            require(identity == target_identity and entry["category"] == "auxiliary_execution",
                    "retained binary v5 identity changed")
            require(raw == receipts[text_target]["raw"] and raw["result"] == 0
                    and raw["output_hex"] == b"14\n".hex() and raw["console_calls"] == 1
                    and raw["instructions"] == 28 and len(raw["source_debug"]) == 23
                    and sum(len(row["bindings"]) for row in raw["source_debug"]) == 17,
                    "retained binary and text execution differ")
            require_empty_refusal(production, "admission_refused", "manifest_intent")
        else:
            require((raw, production) == (old_raw, old_production), f"unexpected profile 21 change at {index}")
        reference = None
        if index in expected_matches:
            reference = invoke(args.reference, path, args.output, stem + "-reference", reference=True)
            compare_semantics(raw, reference, stem)
            require(reference["status"] == "returned" and reference["output_hex"] == entry["reference_stdout_hex"]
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
    generated, provenance = adapter.generate()
    require(generated == args.reference_source.read_bytes(), "reference source differs from its pinned generator")
    reference_receipt = args.reference_source.with_suffix(".json")
    receipt = base.strict_json(reference_receipt.read_text())
    adapter_path = Path(adapter.__file__).resolve()
    require(receipt == {**provenance, "adapter_sha256": base.record_tool(adapter_path)["sha256"]},
            "reference provenance differs")
    capture, _, _, tools, inputs = verify_capture(args.capture)
    prior = {}
    for name, sha in previous_pins.items():
        path = args.previous_proof / name
        item = base.record_tool(path)
        require(item["sha256"] == sha, f"profile 20 proof changed for {name}")
        inputs.append(item)
        prior[name] = base.strict_json(path.read_text())
    for item in tools["reference_core_archives"] + tools["primary_sources"]:
        require(base.record_tool(Path(item["path"])) == item, "pinned reference dependency changed")
        inputs.append(item)
    for name in ("candidate", "production_candidate", "previous_candidate", "previous_conformance_candidate",
                 "reference", "reference_source", "authored_binary", "authored_text", "escaped_binary",
                 "escaped_text"):
        inputs.append(base.record_tool(getattr(args, name)))
    for path in (Path(__file__), adapter_path, Path(previous.__file__), reference_receipt):
        inputs.append(base.record_tool(path.resolve()))
    args.output.mkdir(parents=True)
    base.write_json(args.output / "inputs.json", inputs)
    boundary(args)
    corpus = replay(args, capture, prior["corpus.json"])
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "qualification input changed")
    summary = {"language_profile": 21, "status": "bounded_binary_v5_checkpoint_passed",
               "corpus": corpus, "candidate_qualified": False, "native_execution": False,
               "production_admission_waived": False}
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_scope_changes_only_binary_auxiliary_invocation(self):
        self.assertEqual(len(expected_matches), 28)
        self.assertEqual(set(expected_matches) - set(previous.expected_matches), {5})
        self.assertIn(4, previous.expected_matches)
        self.assertEqual(len(binary_header), 16)

    def test_reference_reads_both_encodings(self):
        source, provenance = adapter.generate()
        self.assertIn(b"ny::parseBinaryProgram(input, constants)", source)
        self.assertIn(b"ny::parseProgram(input, constants)", source)
        self.assertFalse(provenance["edition_bytes_rewritten"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    paths = (*cli_paths, "authored-binary", "authored-text", "escaped-binary", "escaped-text")
    for name in paths:
        parser.add_argument("--" + name, type=lambda path: Path(path).resolve())
    args = parser.parse_args()
    if args.self_test:
        suite = unittest.defaultTestLoader.loadTestsFromTestCase(proof_tests)
        return 0 if unittest.TextTestRunner(verbosity=2).run(suite).wasSuccessful() else 1
    for name in paths:
        if getattr(args, name.replace("-", "_")) is None:
            parser.error("--" + name + " is required")
    try:
        qualification(args)
    except (AssertionError, ValueError, OSError) as error:
        print(f"Binary NIL v5 qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
