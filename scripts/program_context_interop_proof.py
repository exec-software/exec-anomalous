#!/usr/bin/env python3
"""Qualify bounded NIL declaration metadata and console interop against the SDK."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v5_proof import base, binary_header, require, require_empty_refusal
from program_parallel_time_proof import (
    console, expect_denial, expect_execution, expect_services, invoke,
)
from program_typed_faults_proof import mutate_instruction, pinned, require_execution, sdk_result

prior_pins = {
    "corpus.json": "d66471b4540edb01fc8252b79b8cd320c6f285ab18c3b3536933418cf6f02ea9",
    "summary.json": "9101002e5c5669385520b0e1b9e9a79b2a029e369b1d81abb3341b2cb190fb84",
}
edition_hash = "e9bf30c1308dfa3197f542c9eb211a78855b48a514bc5e817a253a1b589b436f"
stdout_hash = "b7b7deb4964b87402eac0d51c48fd9f7760fa7d6b773dad77d05aa3de91aeada"
targets = {14: "context-and-interop.matrix", 15: "context-interop.matrix"}
corpus_stdout = b"45\n42\nvia intrinsic\n"
fixture_pins = {
    "14.nil": edition_hash,
    "15.nil": edition_hash,
    "14.stdout": stdout_hash,
    "15.stdout": stdout_hash,
    "sdk-reference.json": "861d5f40cab0e6a3453e2472bbd0df845a2542616341bf3ff8ab3a544928f619",
    "authored-sdk-reference.json": "736e57d601667b8589070fa37df84201001fbafab99ce4e2bb964e03ea992a93",
    "authored-context-interop.matrix": "5172e5d39e18a28a91682f34c5d4c46a5c47898fa84273435dfed37039bcfa26",
    "authored-context-interop-text.nil": "96e1ebcec5b8833e22a1f6eca6787542cda56473473a96e1bad8eaa5e8bda971",
    "authored-context-interop-v5.nil": "e5c0c288ac813fb09faf93e830ed88e3f02c42582918f02b432e8751fc761ac8",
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
        if index not in targets:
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

        require(row["category"] == "root_execution" and row["root_case"] == targets[index]
                and row["raw"]["status"] == "validation_refused" and row["reference"] is None,
                f"{label}: target identity changed")
        require((args.fixtures / f"{index}.nil").read_bytes() == edition.read_bytes(),
                f"{label}: copy differs from unchanged edition")
        require((args.fixtures / f"{index}.stdout").read_bytes() == corpus_stdout,
                f"{label}: comparison output changed")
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
    require((matches, root_matches, len(roots), refused) == (37, 30, 38, 45), "corpus totals changed")
    base.write_json(args.output / "corpus.json", results)
    return {
        "invocations": len(results), "roots": len(roots), "raw_matches": matches,
        "root_matches": root_matches, "production_refusals": refused, "additional_matches": list(targets),
    }

def authored_proof(args, compiler):
    formats = {}
    stem = "authored-context-interop"
    stdout = b"31\n28\nvia console\n"
    for form, extra, header in (
        ("v5", ("--emit-binary-nil",), binary_header),
        ("text", (), b"# NIL Textual Module"),
    ):
        label = f"{stem}-{form}"
        edition = args.fixtures / f"{label}.nil"
        rebuilt = args.output / f"{label}-rebuild" / edition.name
        receipt, _, stderr = base.run(
            [compiler, "--no-stdlib", "--no-bundle", "--debug-info", *extra,
             "--output", rebuilt, args.fixtures / f"{stem}.matrix"],
            rebuilt.parent, environment=base.clean_environment(),
        )
        require(receipt["exit_code"] == 0 and not receipt["timed_out"] and not stderr
                and rebuilt.read_bytes() == edition.read_bytes(), f"{label}: authored rebuild differs")
        require(edition.read_bytes().startswith(header), f"{label}: edition format changed")
        sdk = sdk_result(args, edition, label, 115, stdout)
        receipts = invoke(args, edition, label, ceiling=console)
        expect_execution(receipts, edition, console, (), 115, stdout)
        source = receipts["raw"]["execution"]["source_debug"]
        require(source and all("__nilaix_register_ai_context_" not in row["function"]
                               and "__swap_bytes" not in row["function"] for row in source),
                f"{label}: unexpected executable declaration metadata")
        denied = invoke(args, edition, f"{label}-no-console", ceiling=0)
        expect_denial(denied, edition, "manifest_ceiling")
        formats[form] = {"rebuilt": receipt, "sdk": sdk, **receipts, "zero_ceiling": denied}
    require(formats["v5"]["raw"]["execution"] == formats["text"]["raw"]["execution"],
            "authored text and v5 execution differ")
    return formats


def add_dead_reference(edition, instruction):
    return (edition + b"\n# declaration_line 1\nfunction unused_reference -> void:\n"
            + b"    RET\n    " + instruction + b"\nend function\n")


def replace_once(data, before, after):
    require(data.count(before) == 1, f"expected unique anchor {before!r}")
    return data.replace(before, after)


def negative_editions(text, binary):
    native = b"proof__context_interop__swap_bytes"
    registration = b"__nilaix_register_ai_context_13956925610769389971"
    yield "dead-call-registration", add_dead_reference(text, b"CALL " + registration + b" 0")
    yield "dead-address-native", add_dead_reference(text, b"PUSH_FN_PTR " + native)
    yield "dead-call-native", add_dead_reference(text, b"CALL " + native + b" 1")
    yield "dead-map-native", add_dead_reference(text, b"PARALLEL_MAP " + native + b" i64 i64")
    yield "registration-line", mutate_instruction(
        text, (b"INTEROP_CALL", b"nilaix"), b"INTEROP_CALL nilaix register_ai_context_internal 4 void",
    )
    yield "registration-target", replace_once(text, b' = "dispatch_window"\n', b' = "main"\n')
    yield "changed-native-row", mutate_instruction(
        text, (b"INLINE_ASM", b"x86_64"), b"INLINE_ASM x86_64 S5 2 1",
    )
    yield "changed-console-wrapper", mutate_instruction(
        text, (b"INTEROP_CALL", b"intrinsic", b"console.writeln"), b"INTEROP_CALL intrinsic console.write 1 void",
    )
    target = b"register_ai_context_internal"
    alternative = b"register_ai_context_unknownx"
    require(len(target) == len(alternative) and binary.count(target) == 2, "invalid v5 mutation anchor")
    yield "altered-binary-registration", binary.replace(target, alternative, 1)


def boundary_proof(args):
    text = (args.fixtures / "authored-context-interop-text.nil").read_bytes()
    binary = (args.fixtures / "authored-context-interop-v5.nil").read_bytes()
    cases = [(*case, "manifest_unsupported") for case in negative_editions(text, binary)]
    cases.extend((
        ("truncated-v5", binary[:-1], "manifest_layout"),
        ("unknown-v5-flags", binary[:8] + b"\x04" + binary[9:], "manifest_encoding"),
    ))
    receipts = {}
    for label, data, error in cases:
        path = args.output / f"{label}.nil"
        path.write_bytes(data)
        observed = invoke(args, path, label, ceiling=console)
        expect_denial(observed, path, error)
        receipts[label] = {"edition": base.record_tool(path), **observed}
    return receipts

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
    base.write_json(args.output / "boundary.json", {"authored": authored, "pre_execution": boundary})
    summary = {
        "status": "bounded_context_interop_passed", "language_profile": 45, "corpus": corpus,
        "candidate_qualified": False, "production_admission_waived": False, "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_dead_reference_follows_the_return(self):
        ed = add_dead_reference(b"# NIL Textual Module\n", b"CALL target 0")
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
        print(f"Context interop qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
