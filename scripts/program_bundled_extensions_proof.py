#!/usr/bin/env python3
"""Qualify the bounded bundled NIL extensions against the pinned SDK."""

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
    "corpus.json": "99ade3661e7a1dd971f83fbb707f00f981d4205bf1ace51d784752d29a6e5170",
    "summary.json": "db2d575c8fde382a6ac41e650977e017e68d746e65e622a2b08798f4be742beb",
}
target = 21
edition_hash = "60e3382051896eb2b100c9fb0a27a21ae2b7954c6f1df832886c9424ab00ae9a"
corpus_stdout = b"1\nprimary: 480\n0\nhello!\nhellohellohello\n42\n10\n1\n0\n"
authored_stem = "authored-bundled-extensions"
authored_filename = f"{authored_stem}-text.nil"
authored_stdout = b"1\nlimit: 100000\n0\ngo!\n\ngogo\n-6\n0\n10\n10\n1\n0\n"
fixture_pins = {
    "21.nil": edition_hash,
    "stdout.bin": "f76cd44717974b533fd9e586f9c710ed0a00301ad3cba72efde6a782413f97a2",
    "sdk-reference.json": "1cfba535da39d418fffcb81d6dc0ad2d0706c2c03052570f906fea55f8e4f892",
    f"{authored_stem}.matrix": "b86007932f4989245f61741bfa0a17adf759da10596944bd0f8524b24b33c3b9",
    authored_filename: "479953b32d716ab5e4e711f9465f2f41a382dee3763737d98ebfd492c1ad48fb",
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

        require(row["category"] == "root_execution" and row["root_case"] == "extensions.matrix"
                and row["raw"]["status"] == "validation_refused" and row["reference"] is None,
                "extension root identity changed")
        require((args.fixtures / "21.nil").read_bytes() == edition.read_bytes(), "copy differs from unchanged edition")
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
    require((matches, root_matches, len(roots), refused) == (41, 34, 38, 45), "corpus totals changed")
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
    sdk = sdk_result(args, edition, "authored", 119, authored_stdout)
    receipts = invoke(args, edition, "authored", ceiling=console)
    expect_execution(receipts, edition, console, (), 119, authored_stdout)
    denied = invoke(args, edition, "authored-no-console", ceiling=0)
    expect_denial(denied, edition, "manifest_ceiling")
    return {"rebuilt": receipt, "sdk": sdk, **receipts, "zero_ceiling": denied}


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
    for name in (b"new_f32", b"range_step"):
        prefix = b"function nil__std__collections__" + name
        yield f"modified-collections-{name.decode()}", replace_once(
            text, prefix + b"(", prefix + b"_altered(",
        ), "manifest_edition"
    yield "modified-inert-text-catalogue", replace_once(
        text, b"function nil__std__text__trim_impl(", b"function nil__std__text__trim_changed(",
    ), "manifest_edition"
    yield "modified-shared-empty-string", replace_once(
        text, b'const S1 = ""\n', b'const S1 = "altered"\n',
    ), "manifest_edition"
    yield "modified-inert-pattern-message", replace_once(
        text, b'const S34 = "pattern is invalid or unsupported"\n',
        b'const S34 = "pattern is invalid"\n',
    ), "manifest_edition"
    alias = b"enum proof::bundled_extensions::Option_nil__std__text__PatternMatch_\n"
    payload = b"    Some: nil::std::text::PatternMatch\n"
    require(text.count(alias + payload) == 7, "expected exact repeated SDK pattern aliases")
    yield "altered-pattern-option-payload", text.replace(
        alias + payload, alias + b"    Some: i64\n", 1,
    ), "manifest_edition"
    yield "altered-pattern-option-namespace", text.replace(
        alias + payload, alias.replace(b"bundled_extensions", b"other_book") + payload, 1,
    ), "manifest_edition"
    yield "modified-inert-choice-tail", replace_once(
        text, b"function Option__unwrap__i64(", b"function Option__altered__i64(",
    ), "manifest_edition"
    yield "modified-inert-vector-layout", replace_once(
        text, b"    length_cell: array<i32>\n", b"    length_cell: array<i64>\n",
    ), "manifest_edition"
    for label, row in (
        ("text-catalogue-call", b"CALL nil__std__text__trim_impl 1"),
        ("core-catalogue-address", b"PUSH_FN_PTR nil__std__core__min_i32"),
        ("collections-catalogue-call", b"CALL nil__std__collections__range 2"),
        ("choice-catalogue-address", b"PUSH_FN_PTR Option__unwrap__i64"),
        ("vector-catalogue-call", b"CALL vec__new__text 0"),
        ("pattern-alias-reference", b"NEW_STRUCT proof::bundled_extensions::Option_nil__std__text__PatternMatch_"),
        ("raw-byte-intrinsic", b"INTEROP_CALL intrinsic text.byte_at 2 i64"),
        ("catalogue-constant", b"PUSH_CONST_STR S2"),
        ("unknown-application-opcode", b"UNKNOWN_APPLICATION_OPCODE"),
    ):
        yield f"dead-{label}", dead_application_rows(text, (row,)), "manifest_unsupported"
    receiver = b"proof::bundled_extensions::envelope<i64>"
    substitute = b"proof::bundled_extensions::envelope<i32>"
    record = b"struct " + receiver + b"\n    item: i64\nend struct\n"
    mismatched = replace_once(text, record, record + b"\n" + record.replace(receiver, substitute))
    yield "same-layout-wrong-receiver", replace_once(
        mismatched, b"(self: " + receiver + b") -> bool:",
        b"(self: " + substitute + b") -> bool:",
    ), "manifest_syntax"
    yield "over-edition-limit", text.ljust(416 * 1024 + 1, b" "), "manifest_edition"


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
    base.write_json(args.output / "boundary.json", {
        "authored": authored, "pre_execution": boundary,
    })
    summary = {
        "status": "bounded_bundled_extensions_passed", "language_profile": 49, "corpus": corpus,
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
        print(f"Bundled extensions qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
