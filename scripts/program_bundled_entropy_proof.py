#!/usr/bin/env python3
"""Qualify bounded bundled NIL entropy against the pinned SDK."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v5_proof import base, require, require_empty_refusal
from program_parallel_time_proof import ceiling_all, console, expect_denial, expect_execution, expect_services
from program_typed_faults_proof import mutate_instruction, pinned, require_execution, sdk_result
from program_typed_scalars_proof import parse_probe

prior_pins = {
    "corpus.json": "3bfc5905486c6234345ad067d1fda97c6f2ba90473aaacc3b06b30ac5e5bc08c",
    "summary.json": "2068c68398e1e6d233313caee7635ec1d0ea89375025d7ea6bb31a1ec992f9a2",
}
target = 20
entropy = 1 << 5
edition_hash = "30f8cbd58b2d195f6c9d9d46403589448d4b9cea2b76f81875a39758d60c3e2d"
authored_stem = "authored-bundled-entropy"
authored_filename = f"{authored_stem}-text.nil"
fixture_pins = {
    "20.nil": edition_hash,
    "sdk-reference.json": "d773ea53c2719f2a8026de5322ea5b856ca46c20644ce657d248c4cd9ca949b2",
    "archive-sdk.stdout": "451a6d26471a81b2c06797cd6d994453f4d19bc43dd4e1ea00d5fa8ed0096412",
    "authored.expected": "8341e1761eb65f87deb9ce35e1ce1f7df287d214c6cf0fdd71aff7a5f4586682",
    f"{authored_stem}.matrix": "f418de9bcd821ab07b4996cff84ba98fc0b834e8df57f64ff3e1c143da5576fd",
    authored_filename: "7fa9dfdf3ef372b93bbe3712b3748ebe36e00005cfbf9575e62ad0cc6ac42694",
}


def invoke(args, edition, label, *, ceiling=ceiling_all | entropy, mode="forward"):
    environment = base.clean_environment()
    environment["ANOMALOUS_PROBE_TIME_MODE"] = "forward"
    environment["ANOMALOUS_PROBE_ENTROPY_MODE"] = mode
    receipts = {}
    for lane, tool in (("raw", args.candidate), ("production", args.production_candidate)):
        process, stdout, stderr = base.run(
            [tool, edition, ceiling, 65536, 16], args.output / f"{label}-{lane}",
            environment=environment,
        )
        require(not stderr, f"{label}/{lane}: unexpected stderr {stderr!r}")
        value = base.strict_json(stdout.decode())
        services = {key: value.pop(key) for key in ("required_services", "granted_services", "time_requests")}
        requests = value.pop("entropy_requests", [])
        execution = parse_probe(process, json.dumps(value).encode(), production=lane == "production")
        receipts[lane] = {"execution": execution, "services": services, "entropy_requests": requests}
    return receipts


def expect_entropy(receipt, edition, widths):
    digest = base.record_tool(edition)["sha256"]
    expected = [
        {"sequence": sequence, "byte_count": width, "edition_sha256": digest}
        for sequence, width in enumerate(widths, 1)
    ]
    require(receipt["entropy_requests"] == expected, f"{edition.name}: entropy request order differs")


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
                expect_entropy(receipt, edition, ())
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

        require(row["category"] == "root_execution" and row["root_case"] == "entropy.matrix"
                and row["raw"]["status"] == "validation_refused" and row["reference"] is None,
                "entropy root identity changed")
        require((args.fixtures / "20.nil").read_bytes() == edition.read_bytes(), "copy differs from unchanged edition")
        expected = (args.fixtures / "archive-sdk.stdout").read_bytes()
        sdk = sdk_result(args, edition, label, 0, expected)
        require_execution(executions["raw"], label, 0, expected)
        expect_services(current["raw"], edition, console | entropy)
        expect_entropy(current["raw"], edition, (16, 32, 16, 16, 16) + (8,) * 52)
        require_empty_refusal(executions["production"], "admission_refused", "manifest_intent")
        expect_services(current["production"], edition, None)
        expect_entropy(current["production"], edition, ())
        reference = {
            "schema": 1, "status": "returned", "result": 0, "error": None,
            "output_hex": expected.hex(), "source_debug": [],
        }
        results.append({**row, **executions, "reference": reference, "reference_process": sdk,
                        "entropy_services": current["raw"]["services"], "entropy_requests": current["raw"]["entropy_requests"]})

    roots = [row for row in results if row["category"] == "root_execution"]
    matches = sum(row["reference"] is not None for row in results)
    root_matches = sum(row["reference"] is not None for row in roots)
    refused = sum(row["production"]["status"] == "admission_refused" for row in results)
    require((matches, root_matches, len(roots), refused) == (44, 37, 38, 45), "corpus totals changed")
    base.write_json(args.output / "corpus.json", results)
    return {
        "invocations": len(results), "roots": len(roots), "raw_matches": matches,
        "root_matches": root_matches, "production_refusals": refused, "additional_matches": [target],
    }


def authored_proof(args, compiler, stdlib):
    edition = args.fixtures / authored_filename
    source = args.fixtures / f"{authored_stem}.matrix"
    rebuilt = args.output / "authored-rebuild" / authored_filename
    process, _, stderr = base.run(
        [compiler, "--no-bundle", "-I", stdlib, "--no-context-registration", "--output", rebuilt, source],
        rebuilt.parent, environment=base.clean_environment(),
    )
    require(process["exit_code"] == 0 and not process["timed_out"] and not stderr
            and rebuilt.read_bytes() == edition.read_bytes(), "authored SDK rebuild differs")
    stdout = (args.fixtures / "authored.expected").read_bytes()
    sdk = sdk_result(args, edition, "authored", 122, stdout)
    cases = (
        ("forward", 122, stdout, (3, 4, 8, 8), None),
        ("singleton-retry", 122, stdout, (3, 4, 8, 8, 8), None),
        ("singleton-exhausted", 5, b"".join(stdout.splitlines(keepends=True)[:7]), (3, 4) + (8,) * 32, None),
        ("absent", 1, b"", (), None),
        ("refused", 1, b"", (3,), None),
        ("short", 1, b"", (3,), None),
        ("overlong", None, b"", (3,), "service"),
    )
    controls = {}
    for mode, result, output, widths, error in cases:
        receipts = invoke(args, edition, f"authored-{mode}", ceiling=console | entropy, mode=mode)
        expect_execution(receipts, edition, console | entropy, (), result, output, error)
        expect_entropy(receipts["raw"], edition, widths)
        controls[mode] = receipts
    denials = {}
    for name, ceiling in (("no-entropy", console), ("no-console", entropy)):
        receipts = invoke(args, edition, f"authored-{name}", ceiling=ceiling)
        expect_denial(receipts, edition, "manifest_ceiling")
        for receipt in receipts.values():
            expect_entropy(receipt, edition, ())
        denials[name] = receipts
    return {"rebuild": process, "sdk": sdk, "modes": controls, "ceilings": denials}


def replace_once(data, before, after):
    require(data.count(before) == 1, f"expected unique anchor {before!r}")
    return data.replace(before, after)


def dead_application_row(data, row):
    return data + b"\n# declaration_line 1\nfunction unused_control -> void:\n    RET\n    " + row + b"\nend function\n"


def boundary_proof(args):
    original = (args.fixtures / authored_filename).read_bytes()
    cases = {}
    for name, data, error in (
        ("changed-random-wrapper", replace_once(
            original, b"INTEROP_CALL intrinsic random.hex 1 nil::std::core::Result<text,text>",
            b"INTEROP_CALL intrinsic random.hex 1 nil::std::core::Result<i64,text>",
        ), "manifest_edition"),
        ("changed-dormant-catalogue", mutate_instruction(
            original, (b"STORE_LOCAL", b"message"), b"LOAD_LOCAL message",
        ), "manifest_edition"),
        ("changed-shared-literal", replace_once(
            original, b'const S1 = ""\n', b'const S1 = "altered"\n',
        ), "manifest_edition"),
        ("dead-intrinsic", dead_application_row(
            original, b"INTEROP_CALL intrinsic random.hex 1 nil::std::core::Result<text,text>",
        ), "manifest_unsupported"),
        ("dead-catalogue-symbol", dead_application_row(
            original, b"CALL nil__std__text__trim_impl 1",
        ), "manifest_unsupported"),
        ("over-profile-limit", original.ljust(376 * 1024 + 1, b" "), "manifest_edition"),
    ):
        edition = args.output / f"{name}.nil"
        edition.write_bytes(data)
        receipts = invoke(args, edition, name)
        expect_denial(receipts, edition, error)
        for receipt in receipts.values():
            expect_entropy(receipt, edition, ())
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
    authored = authored_proof(args, compiler, stdlib)
    boundary = boundary_proof(args)
    corpus = corpus_proof(args, prior, inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "pinned input changed")
    base.write_json(args.output / "inputs.json", inputs)
    base.write_json(args.output / "boundary.json", {"authored": authored, "pre_execution": boundary})
    summary = {
        "status": "bounded_bundled_entropy_passed", "language_profile": 52, "corpus": corpus,
        "candidate_qualified": False, "production_admission_waived": False, "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_appended_negative_remains_in_a_dead_body(self):
        text = dead_application_row(b"# NIL Textual Module\n", b"CALL omitted 0")
        self.assertTrue(text.endswith(b"    RET\n    CALL omitted 0\nend function\n"))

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
        print(f"Bundled entropy qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
