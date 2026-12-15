#!/usr/bin/env python3
"""Qualify the bounded bundled standard-library map edition against the pinned SDK."""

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
    "corpus.json": "98aef923828247b2eb5b27a95bc6707f108d451e8f99754f085a7175d8c04d98",
    "summary.json": "4ca07016a6961707acac3a8a2070c31d5b251caa5ad293f1e7b0dfd50bd6e95d",
}
target = 40
edition_hash = "04311bb46620101e8ea3b962a742ef61cf992a2f4d5475f740d7a1b09f879822"
corpus_stdout = b"2\nGEAR x4\nabsent\n"
authored_stem = "authored-bundled-stdlib-map"
authored_filename = f"{authored_stem}-text.nil"
authored_stdout = b"added\n1\n11\nORIGINAL\n15\n1\n30\n32\nabsent\n"
fixture_pins = {
    "40.nil": edition_hash,
    "stdout.bin": "ac5f952064a371803dfbe2db80d5903a6233104675504ba4ac353eec569b6259",
    "sdk-reference.json": "edf1e0618b58316ded69e8a1b731857d9e3e3c52392085f3a921d71b860af403",
    f"{authored_stem}.matrix": "72b9a0955f6afa21f68e0afdc520436b803b451ca0c2e99839cd9bc4f720f669",
    authored_filename: "5226282116b9683f69e5e464152c6506e220f87ba377d11fd7cccd739f25087e",
    f"{authored_stem}-with-registration-text.nil":
        "bb6b89bcc94c2c65620b0615f3d07f1e697c4caaa45407650c3aa7e45c962b9b",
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

        require(row["category"] == "root_execution" and row["root_case"] == "stdlib-map-construction.matrix"
                and row["raw"]["status"] == "validation_refused" and row["reference"] is None,
                "map root identity changed")
        require((args.fixtures / "40.nil").read_bytes() == edition.read_bytes(), "copy differs from unchanged edition")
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
    require((matches, root_matches, len(roots), refused) == (39, 32, 38, 45), "corpus totals changed")
    base.write_json(args.output / "corpus.json", results)
    return {
        "invocations": len(results), "roots": len(roots), "raw_matches": matches,
        "root_matches": root_matches, "production_refusals": refused, "additional_matches": [target],
    }

def authored_proof(args, compiler, stdlib):
    variants = {}
    for label, filename, extra in (
        ("authored", authored_filename, ("--no-context-registration",)),
        ("authored-with-registration", f"{authored_stem}-with-registration-text.nil", ()),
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
        sdk = sdk_result(args, edition, label, 117, authored_stdout)
        receipts = invoke(args, edition, label, ceiling=console)
        expect_execution(receipts, edition, console, (), 117, authored_stdout)
        denied = invoke(args, edition, f"{label}-no-console", ceiling=0)
        expect_denial(denied, edition, "manifest_ceiling")
        variants[label] = {"rebuilt": receipt, "sdk": sdk, **receipts, "zero_ceiling": denied}
    require(variants["authored"]["raw"] == variants["authored-with-registration"]["raw"],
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
    yield "modified-collections-catalogue", replace_once(
        text, b"function nil__std__collections__new_f32(", b"function nil__std__collections__new_f64(",
    ), "manifest_edition"
    yield "dead-catalogue-call", dead_application_rows(
        text, (b"CALL nil__std__core__min_i32 2",),
    ), "manifest_unsupported"
    yield "dead-catalogue-address", dead_application_rows(
        text, (b"PUSH_FN_PTR nil__std__core__min_i32",),
    ), "manifest_unsupported"
    yield "dead-collections-call", dead_application_rows(
        text, (b"CALL nil__std__collections__range 2",),
    ), "manifest_unsupported"
    yield "unknown-application-opcode", dead_application_rows(
        text, (b"UNKNOWN_APPLICATION_OPCODE",),
    ), "manifest_unsupported"
    yield "wrong-entry-value-field", replace_once(
        text, b"    value: proof::bundled_stdlib_map::Item\n", b"    value: i64\n",
    ), "manifest_unsupported"
    alias = b"enum proof::bundled_stdlib_map::Option_proof__bundled_stdlib_map__Item_\n"
    yield "wrong-option-alias", replace_once(
        text, alias + b"    Some: proof::bundled_stdlib_map::Item\n", alias + b"    Some: i64\n",
    ), "manifest_edition"
    setter = b"    CALL         array__set 3  ; line 75\n"
    yield "wrong-record-array-write", replace_once(
        text, b"    LOAD_LOCAL   value  ; line 75\n" + setter,
        b"    NEW_STRUCT   proof::bundled_stdlib_map::Item  ; line 75\n" + setter,
    ), "manifest_syntax"
    yield "wrong-length-cell-width", replace_once(
        text, b"    NEW_ARRAY_LITERAL 1 i32  ; line 23\n",
        b"    NEW_ARRAY_LITERAL 1 i64  ; line 23\n",
    ), "manifest_syntax"
    yield "over-edition-limit", text.ljust(248 * 1024 + 1, b" "), "manifest_edition"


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


def length_cell_proof(args):
    text = (args.fixtures / authored_filename).read_bytes()
    anchor = b"function main -> i32:\n"
    rows = (
        "PUSH_CONST 0", "NEW_ARRAY_LITERAL 1 i32", "STORE_LOCAL width_cell",
        "LOAD_LOCAL width_cell", "PUSH_CONST 0", "GET_INDEX", "CALL println 1",
        "LOAD_LOCAL width_cell", "STORE_LOCAL width_alias", "LOAD_LOCAL width_alias",
        "PUSH_CONST 0", "PUSH_CONST 2147483648", "SET_INDEX", "LOAD_LOCAL width_cell",
        "PUSH_CONST 0", "GET_INDEX", "CALL println 1",
    )
    body = b"".join(f"    {row}\n".encode() for row in rows)
    edition = args.output / "i32-length-cell.nil"
    edition.write_bytes(replace_once(text, anchor, anchor + body))
    stdout = b"0\n-2147483648\n" + authored_stdout
    sdk = sdk_result(args, edition, "i32-length-cell", 117, stdout)
    receipts = invoke(args, edition, "i32-length-cell", ceiling=console)
    expect_execution(receipts, edition, console, (), 117, stdout)
    return {"edition": base.record_tool(edition), "sdk": sdk, **receipts}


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
    length_cell = length_cell_proof(args)
    corpus = corpus_proof(args, prior, inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "pinned input changed")
    base.write_json(args.output / "inputs.json", inputs)
    base.write_json(args.output / "boundary.json", {
        "authored": authored, "pre_execution": boundary, "length_cell": length_cell,
    })
    summary = {
        "status": "bounded_bundled_stdlib_map_passed", "language_profile": 47, "corpus": corpus,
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
        print(f"Bundled standard-library map qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
