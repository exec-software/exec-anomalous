#!/usr/bin/env python3
"""Qualify bounded NIL memory against the pinned SDK and unchanged corpus."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v5_proof import base, binary_header, require, require_empty_refusal
from program_typed_faults_proof import (
    expect_denial, invoke, mutate_instruction, pinned, require_execution, sdk_result,
)

prior_pins = {
    "corpus.json": "12276cc78136c03f6e2165c4ffc8ea0a95b4edd74e863ab2def9ce8fd4a6a39f",
    "summary.json": "da6b56c21df14efcf0972bd45fe69110801a569a30533f22420339c9e7a25469",
}
fixture_pins = {
    "29.nil": "9d73e6037f4ffd103bef554fe18be0141de6b2db7cd4535a4e3a53d403ea2c8f",
    "29.stdout": "046677595603d9f3c077f3c984a232b110dd836c7d9671030ecc79d193397702",
    "sdk-reference.json": "5424c6a4bad17c311f068c9a6f2df95f3c3105247a6d4dae5feb993f612c3443",
    "authored-owned-memory.matrix": "b50723a87d611aec4a2d0f69523a6fe73bd442eebf5fcf5e0bf7419ae8fd3f21",
    "authored-owned-memory-v5.nil": "089140e38d900b5b00210d7b536dbc7b24130425d5803715c3acfa401eed5ad3",
    "authored-owned-memory-text.nil": "d473b11075287a32444e7876abfebc157fe0735e0ab0b72b4713514dcbdabf74",
}
target = 29
corpus_output = b"42\n42\n42\n43\n255\n0\n42\n"
authored_output = b"0\n42\n42\n43\n0\n1\n255\n42\n43\n60\n"


def corpus_proof(args, prior, inputs):
    require(len(prior) == 45, "retained corpus count changed")
    results = []
    for index, before in enumerate(prior):
        require(before["invocation"] == index, "retained corpus order changed")
        edition = Path(before["source"])
        identity = pinned(edition, before["edition_sha256"])
        require(identity["bytes"] == before["edition_bytes"], f"corpus {index}: length changed")
        inputs.append(identity)
        label = f"corpus-{index:03}"
        current = invoke(args, edition, label)
        if index != target:
            for lane in current:
                require(current[lane] == before[lane], f"corpus {index}: prior {lane} receipt changed")
            results.append({**before, **current})
            continue

        require(before["root_case"] == "memory.matrix" and before["category"] == "root_execution",
                "owned-memory root identity changed")
        require(before["raw"]["status"] == "validation_refused" and before["reference"] is None,
                "owned-memory root was already a match")
        require((args.fixtures / "29.nil").read_bytes() == edition.read_bytes(),
                "owned-memory fixture differs from the preserved corpus bytes")
        require((args.fixtures / "29.stdout").read_bytes() == corpus_output, "retained SDK output changed")
        sdk = sdk_result(args, edition, label, 0, corpus_output)
        require_execution(current["raw"], label, 0, corpus_output)
        require(current["raw"]["source_debug"] == current["raw"]["f64_literals"] == [],
                "owned-memory root unexpectedly gained source metadata")
        require_empty_refusal(current["production"], "admission_refused", "manifest_intent")
        reference = {
            "schema": 1, "status": "returned", "result": 0, "error": None,
            "output_hex": corpus_output.hex(), "source_debug": [],
        }
        results.append({**before, **current, "reference": reference, "reference_process": sdk})

    roots = [row for row in results if row["category"] == "root_execution"]
    raw_matches = sum(row["reference"] is not None for row in results)
    root_matches = sum(row["reference"] is not None for row in roots)
    refusals = sum(row["production"]["status"] == "admission_refused" for row in results)
    require((raw_matches, root_matches, len(roots), refusals) == (32, 25, 38, 45), "corpus totals changed")
    base.write_json(args.output / "corpus.json", results)
    return {
        "invocations": len(results), "roots": len(roots), "raw_matches": raw_matches,
        "root_matches": root_matches, "production_refusals": refusals, "additional_matches": [target],
    }

def authored_proof(args, compiler):
    formats = {}
    for form, extra, header in (
        ("v5", ("--emit-binary-nil",), binary_header),
        ("text", (), b"# NIL Textual Module"),
    ):
        label = f"authored-owned-memory-{form}"
        edition = args.fixtures / f"{label}.nil"
        rebuilt = args.output / f"{label}-rebuild" / edition.name
        receipt, _, stderr = base.run(
            [compiler, "--no-stdlib", "--no-bundle", "--no-context-registration", "--debug-info",
             *extra, "--output", rebuilt, args.fixtures / "authored-owned-memory.matrix"],
            rebuilt.parent, environment=base.clean_environment(),
        )
        require(receipt["exit_code"] == 0 and not receipt["timed_out"] and not stderr
                and rebuilt.read_bytes() == edition.read_bytes(), f"{label}: authored rebuild differs")
        require(edition.read_bytes().startswith(header), f"{label}: changed edition format")
        sdk = sdk_result(args, edition, label, 112, authored_output)
        receipts = invoke(args, edition, label)
        require(receipts["raw"] == receipts["production"], f"{label}: raw and packaged paths differ")
        require_execution(receipts["raw"], label, 112, authored_output)
        require(receipts["raw"]["source_debug"] and not receipts["raw"]["f64_literals"],
                f"{label}: expected source metadata")
        denied = invoke(args, edition, f"{label}-no-console", ceiling=0)
        expect_denial(denied, "manifest_ceiling")
        formats[form] = {"rebuilt": receipt, "sdk": sdk, **receipts, "zero_ceiling": denied}
    require(formats["v5"]["raw"] == formats["text"]["raw"], "authored text and v5 receipts differ")
    return formats


def owned_fixture(rows):
    return (
        '# NIL Textual Module\nmodule root\n\n@ai_context("Verify owned memory bounds.")\n'
        "# declaration_line 1\nfunction main -> i64:\n"
        + "".join(f"    {row}\n" for row in rows)
        + "end function\n"
    ).encode()


def allocation(count):
    return ("OWN_ENTER", f"PUSH_CONST {count}", "OWN_ALLOC i64", "STORE_LOCAL owner", "OWN_BIND owner")


def negative_cases(text, binary):
    yield "wrong-owned-type", mutate_instruction(text, (b"OWN_ALLOC", b"i64"), b"OWN_ALLOC u8"), "manifest_unsupported"
    yield "wrong-bind-local", mutate_instruction(text, (b"OWN_BIND", b"samples"), b"OWN_BIND missing"), "manifest_syntax"
    yield "unclosed-scope", owned_fixture((*allocation(1), "PUSH_CONST 7", "RET")), "manifest_syntax"
    yield "moved-owner-read", owned_fixture((
        *allocation(1), "OWN_MOVE owner", "STORE_LOCAL successor", "OWN_BIND successor",
        "LOAD_LOCAL owner", "READ_PTR", "OWN_LEAVE", "RET",
    )), "manifest_syntax"
    yield "read-after-leave", owned_fixture((
        *allocation(1), "LOAD_LOCAL owner", "STORE_LOCAL alias", "OWN_LEAVE",
        "LOAD_LOCAL alias", "READ_PTR", "RET",
    )), "manifest_syntax"
    yield "record-ref-from-owned-storage", owned_fixture((
        *allocation(1), "REF_LOCAL owner", "POP", "OWN_LEAVE", "PUSH_CONST 7", "RET",
    )), "manifest_syntax"
    yield "truncated-v5", binary[:-1], "manifest_layout"
    yield "unknown-v5-flags", binary[:8] + b"\x04" + binary[9:], "manifest_encoding"


def boundary_proof(args):
    text = (args.fixtures / "authored-owned-memory-text.nil").read_bytes()
    binary = (args.fixtures / "authored-owned-memory-v5.nil").read_bytes()
    negatives = {}
    for label, edition, error in negative_cases(text, binary):
        path = args.output / f"{label}.nil"
        path.write_bytes(edition)
        receipts = invoke(args, path, label)
        expect_denial(receipts, error)
        negatives[label] = {"edition": base.record_tool(path), "error": error, **receipts}

    runtime = {}
    for label, cells, index, error in (
        ("negative-offset", 4, -1, "array_bounds"),
        ("one-past-load", 4, 4, "array_bounds"),
        ("oversized-allocation", 1073741824, 0, "array_limit"),
    ):
        path = args.output / f"{label}.nil"
        path.write_bytes(owned_fixture((
            *allocation(cells), "LOAD_LOCAL owner", f"PUSH_CONST {index}", "PTR_ADD",
            "READ_PTR", "OWN_LEAVE", "RET",
        )))
        receipts = invoke(args, path, label, ceiling=0)
        require(receipts["raw"] == receipts["production"], f"{label}: error differs by admission")
        require_execution(receipts["raw"], label, None, b"", error)
        runtime[label] = {"edition": base.record_tool(path), "error": error, **receipts}
    return {"before_execution": negatives, "during_execution": runtime}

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
        "status": "bounded_owned_memory_passed", "language_profile": 42, "corpus": corpus,
        "candidate_qualified": False, "production_admission_waived": False, "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_boundary_mutations_make_distinct_editions(self):
        text = owned_fixture(("OWN_ALLOC i64", "OWN_BIND samples", "RET"))
        cases = list(negative_cases(text, binary_header))
        self.assertEqual(len({label for label, _, _ in cases}), len(cases))
        self.assertEqual(len({edition for _, edition, _ in cases}), len(cases))
        self.assertNotIn(text, [edition for _, edition, _ in cases])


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
        print(f"Owned memory qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
