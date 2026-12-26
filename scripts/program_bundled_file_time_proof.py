#!/usr/bin/env python3
"""Qualify bounded bundled NIL file time against the pinned SDK."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v5_proof import base, require, require_empty_refusal
from program_bundled_entropy_proof import dead_application_row, replace_once
from program_parallel_time_proof import ceiling_all, console, expect_denial, expect_execution, expect_services
from program_typed_faults_proof import pinned, require_execution, sdk_result
from program_typed_scalars_proof import parse_probe

prior_pins = {
    "corpus.json": "bb99b9ef1a48ad6870f267e662224e3d184f8b42c0820dc67fcf7475376bd522",
    "summary.json": "a89b1c59833aa79b187ea8903d4b0b35af2027089ed9660d2fa6397047a89cef",
}
target = 26
file_time = 1 << 6
file_services = console | file_time
all_services = ceiling_all | (1 << 5) | file_time
fixture_leaf = "matrix-file-time-fixture.txt"
authored_stem = "authored-bundled-file-time"
authored_filename = f"{authored_stem}-text.nil"
fixture_pins = {
    "26.nil": "3e39c62d46876313284b0f9ff9f4e5a307638afaf75cb0978c8057db9d1fc730",
    "file-time.matrix": "15c943d69b1bb300c1a5f05fce3e8025cc7cec752900f38682232f7f29d849d9",
    "file-time.expected": "ebe643e41e9b0d739dbb530ae7738e4b03632f98f91d61ba9198e2e01e005283",
    "authored.expected": "885a600ac70b4d3c32d886e96216e52e99144c5ff2a0ae7830df223e9ffa1548",
    f"{authored_stem}.matrix": "fd96a63d1ce0ef224a86699bde0b6382b05e692ba6b6636f5cc36f9b3f8c450d",
    authored_filename: "7bcdb7ef1dd802786d8dbe728c1b9c8395ef5b2555b4aed249c3c8d2907672ff",
    "sdk-reference.json": "a06e875eb74caf368a008bfaae9683ff60a9e1b1390c286bbbb06f57a932d209",
}
first_write = ("write_text", b"first")
second_write = ("write_text", b"second and longer")
archive_order = (first_write, "modified_at", second_write, "modified_at", "size", "delete", "modified_at")
authored_order = ("size", "modified_at", first_write, "size", "modified_at", second_write,
                  "size", "modified_at", "delete", "size", "modified_at", "delete")


def require_directory(directory):
    require({path.name for path in directory.iterdir()} == {"stdout.bin", "stderr.bin", "process.json"},
            f"{directory.name}: unexpected files")


def invoke(args, edition, label, *, ceiling=all_services, mode="forward"):
    environment = base.clean_environment()
    environment["ANOMALOUS_PROBE_TIME_MODE"] = "forward"
    environment["ANOMALOUS_PROBE_ENTROPY_MODE"] = "forward"
    environment["ANOMALOUS_PROBE_FILE_MODE"] = mode
    receipts = {}
    for lane, tool in (("raw", args.candidate), ("production", args.production_candidate)):
        directory = args.output / f"{label}-{lane}"
        process, stdout, stderr = base.run([tool, edition, ceiling, 65536, 16], directory, environment=environment)
        require(not stderr, f"{label}/{lane}: unexpected stderr {stderr!r}")
        require_directory(directory)
        value = base.strict_json(stdout.decode())
        services = {key: value.pop(key) for key in ("required_services", "granted_services", "time_requests")}
        entropy_requests = value.pop("entropy_requests", [])
        file_requests = value.pop("file_requests", [])
        file_present = value.pop("file_present", None)
        execution = parse_probe(process, json.dumps(value).encode(), production=lane == "production")
        receipts[lane] = {
            "execution": execution, "services": services, "entropy_requests": entropy_requests,
            "file_requests": file_requests, "file_present": file_present,
        }
    return receipts


def expect_file(receipt, edition, operations=(), *, present=None):
    digest = base.record_tool(edition)["sha256"]
    expected = []
    for sequence, operation in enumerate(operations, 1):
        name, content = (operation, b"") if isinstance(operation, str) else operation
        expected.append({
            "sequence": sequence, "operation": name, "leaf": fixture_leaf,
            "edition_sha256": digest, "content_hex": content.hex(),
        })
    require(receipt["file_requests"] == expected and receipt["file_present"] is present,
            f"{edition.name}: file request ledger differs: {receipt}")
    if present is not None:
        require(not receipt["entropy_requests"], f"{edition.name}: file lane requested entropy")


def compare_earlier(row, receipts, edition, label):
    for lane, receipt in receipts.items():
        expect_file(receipt, edition)
        require(receipt["execution"] == row[lane], f"{label}/{lane}: prior execution changed")
        require(receipt["entropy_requests"] == (row.get("entropy_requests", []) if lane == "raw" else []),
                f"{label}/{lane}: entropy request order changed")
        prior_services = row.get("time_services", row.get("entropy_services"))
        if receipt["execution"]["status"] in ("validation_refused", "admission_refused"):
            expect_services(receipt, edition, None)
        elif prior_services is not None:
            require(receipt["services"] == prior_services, f"{label}/{lane}: provider receipts changed")
        else:
            required = receipt["services"]["required_services"]
            require(required in (0, console), f"{label}/{lane}: new authority")
            expect_services(receipt, edition, required)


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
        if index != target:
            compare_earlier(row, current, edition, label)
            results.append(row)
            continue
        require(row["category"] == "root_execution" and row["root_case"] == "file-time.matrix"
                and row["raw"]["status"] == "validation_refused" and row["reference"] is None,
                "file time root identity changed")
        require((args.fixtures / "26.nil").read_bytes() == edition.read_bytes(), "unchanged edition copy differs")
        expected = (args.fixtures / "file-time.expected").read_bytes()
        sdk = sdk_result(args, edition, label, 0, expected)
        require_directory(args.output / f"{label}-sdk")
        require_execution(current["raw"]["execution"], label, 0, expected)
        expect_services(current["raw"], edition, file_services)
        expect_file(current["raw"], edition, archive_order, present=False)
        require_empty_refusal(current["production"]["execution"], "admission_refused", "manifest_intent")
        expect_services(current["production"], edition, None)
        expect_file(current["production"], edition)
        reference = {
            "schema": 1, "status": "returned", "result": 0, "error": None,
            "output_hex": expected.hex(), "source_debug": [],
        }
        results.append({
            **row, **{lane: value["execution"] for lane, value in current.items()},
            "reference": reference, "reference_process": sdk, "file_services": current["raw"]["services"],
            "file_requests": current["raw"]["file_requests"], "file_present": current["raw"]["file_present"],
        })
    roots = [row for row in results if row["category"] == "root_execution"]
    matches = sum(row["reference"] is not None for row in results)
    root_matches = sum(row["reference"] is not None for row in roots)
    refused = sum(row["production"]["status"] == "admission_refused" for row in results)
    require((matches, root_matches, len(roots), refused) == (45, 38, 38, 45), "corpus totals changed")
    base.write_json(args.output / "corpus.json", results)
    return {
        "invocations": len(results), "roots": len(roots), "raw_matches": matches,
        "root_matches": root_matches, "production_refusals": refused, "additional_matches": [target],
    }


def rebuild(args, compiler, stdlib, source, edition, label):
    rebuilt = args.output / f"{label}-rebuild" / edition.name
    command = [compiler, "--no-bundle", "-I", stdlib, "--no-context-registration", "--output", rebuilt, source]
    process, _, stderr = base.run(command, rebuilt.parent, environment=base.clean_environment())
    require(process["exit_code"] == 0 and not process["timed_out"] and not stderr
            and rebuilt.read_bytes() == edition.read_bytes(), f"{label}: SDK rebuild differs")
    return process


def authored_proof(args, compiler, stdlib):
    edition = args.fixtures / authored_filename
    source = args.fixtures / f"{authored_stem}.matrix"
    process = rebuild(args, compiler, stdlib, source, edition, "authored")
    stdout = (args.fixtures / "authored.expected").read_bytes()
    sdk = sdk_result(args, edition, "authored", 123, stdout)
    require_directory(args.output / "authored-sdk")
    cases = (
        ("forward", 123, stdout, authored_order),
        ("absent", 1, b"-1\n-1\n", ()),
        ("other-leaf", 1, b"-1\n-1\n", ()),
        ("refused", 1, b"-1\n-1\n", authored_order[:3]),
    )
    controls = {}
    for mode, result, output, operations in cases:
        receipts = invoke(args, edition, f"authored-{mode}", ceiling=file_services, mode=mode)
        expect_execution(receipts, edition, file_services, (), result, output)
        expect_file(receipts["raw"], edition, operations, present=False)
        controls[mode] = receipts
    denials = {}
    for name, ceiling in (("no-file", console), ("no-console", file_time)):
        receipts = invoke(args, edition, f"authored-{name}", ceiling=ceiling)
        expect_denial(receipts, edition, "manifest_ceiling")
        for receipt in receipts.values():
            expect_file(receipt, edition)
        denials[name] = receipts
    return {"rebuild": process, "sdk": sdk, "modes": controls, "ceilings": denials}


def boundary_proof(args):
    original = (args.fixtures / authored_filename).read_bytes()
    wrappers = (
        b"file.write_text 2 nil::std::core::Result<bool,text>",
        b"file.modified_at 1 nil::std::core::Result<i64,text>",
        b"file.size 1 nil::std::core::Result<i64,text>",
        b"file.delete 1 nil::std::core::Result<bool,text>",
    )
    intrinsics = tuple(b"INTEROP_CALL intrinsic " + row for row in wrappers)
    cases = {}
    negatives = [
        ("changed-write-wrapper", replace_once(
            original, intrinsics[0], intrinsics[0].replace(b"Result<bool,text>", b"Result<i64,text>"),
        ), "manifest_edition"),
        ("changed-shared-literal", replace_once(original, b'const S1 = ""\n', b'const S1 = "altered"\n'),
         "manifest_edition"),
        ("dead-unapproved-wrapper", dead_application_row(original, b"CALL nil__std__io__read_text 1"),
         "manifest_unsupported"),
    ]
    negatives.extend(
        (f"dead-intrinsic-{index}", dead_application_row(original, row), "manifest_unsupported")
        for index, row in enumerate(intrinsics)
    )
    for name, data, error in negatives:
        edition = args.output / f"{name}.nil"
        edition.write_bytes(data)
        receipts = invoke(args, edition, name)
        expect_denial(receipts, edition, error)
        for receipt in receipts.values():
            expect_file(receipt, edition)
        cases[name] = {"edition": base.record_tool(edition), **receipts}
    for name, path in (("absolute", b"/matrix-file-time-fixture.txt"),
                       ("traversal", b"../matrix-file-time-fixture.txt"),
                       ("directory", b"dir/matrix-file-time-fixture.txt")):
        edition = args.output / f"{name}.nil"
        edition.write_bytes(replace_once(original, fixture_leaf.encode(), path))
        receipts = invoke(args, edition, name, ceiling=file_services)
        expect_execution(receipts, edition, file_services, (), 1, b"-1\n-1\n")
        expect_file(receipts["raw"], edition, present=False)
        cases[name] = {"edition": base.record_tool(edition), **receipts}
    return cases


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
    archived_rebuild = rebuild(args, compiler, stdlib, args.fixtures / "file-time.matrix",
                               args.fixtures / "26.nil", "archive")
    authored = authored_proof(args, compiler, stdlib)
    boundary = boundary_proof(args)
    corpus = corpus_proof(args, prior, inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "pinned input changed")
    base.write_json(args.output / "inputs.json", inputs)
    base.write_json(args.output / "boundary.json", {
        "authored": authored, "mutations": boundary, "archive_rebuild": archived_rebuild,
    })
    summary = {
        "status": "bounded_bundled_file_time_passed", "language_profile": 53, "corpus": corpus,
        "raw_corpus_execution_matched": True, "native_execution": False,
        "production_admission_waived": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_rejects_unrequested_provider_calls(self):
        with self.assertRaises(AssertionError):
            expect_file({"file_requests": ["unexpected"], "file_present": None}, Path(__file__))

    def test_rejects_leaked_file(self):
        with self.assertRaises(AssertionError):
            expect_file({"file_requests": [], "file_present": True}, Path(__file__), present=False)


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
        print(f"Bundled file time qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
