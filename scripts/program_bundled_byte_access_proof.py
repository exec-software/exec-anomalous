#!/usr/bin/env python3
"""Qualify the bounded bundled byte and character access against the pinned SDK."""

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
    "corpus.json": "b0e25bc8e778959101b5dece223d50cb1ed567a7d97c793c227816cb3b21e56e",
    "summary.json": "3b913e83a80e028b89794eb1feebccf084b3201130dee39b1690038fb4369c66",
}
target = 10
edition_hash = "11214edd8d3d07232e3b3786898f44c48bea0a509403abe3bc94bd89ca88c0a2"
corpus_stdout = b"65\nA\n-1\n-1\n2\n195\n169\n2\n1\n1\n255\n0\n0\n"
authored_stem = "authored-bundled-byte-access"
authored_filename = f"{authored_stem}-text.nil"
authored_stdout = b"7\n195\n169\n240\n128\n-1\n-1\n0\n255\n0\n0\n4\n244\n191\n65\n65\n"
scalar_fault_stderr = b"NIL interpreter runtime error: convert.i32_to_char: value is not a Unicode scalar\n"
fixture_pins = {
    "10.nil": edition_hash,
    "stdout.bin": "ce72c4d1f22d46e2a63ba4e94d22d9dfb87740192f1d39ffe8e3e7c4295da918",
    "sdk-reference.json": "17b9002419ca017162bc2973ca2442b67cd7273bfbb383deba6b6e6af2aac117",
    f"{authored_stem}.matrix": "71edd1a5a06c9c18c65fff42717ee85aeed8a616698ad8dddd703bc0588ddf80",
    authored_filename: "53ab80222f0db997e5b338554370654817dbcafbc8e0f964014da51adc21bfda",
}
invalid_scalars = {
    "negative-one": ("0 minus 1", "2b120678a3ff6ef63ed074692e0c4d433929e160f3999746ae63d7bdf3f39752"),
    "surrogate-low": ("55296", "d4b85e38e6bd6fd15ac420aa77614d0ba53ea61e85f3926f6d6a62a72d00f8d2"),
    "surrogate-high": ("57343", "1de40fd8f36db6955871b536553cec68ee5295ec91c11b2ad0ec7dc189630fe8"),
    "u32-all-ones": ("4294967295", "ba13ecc2efc9aef946831ea9f1dfdd830507b656ac33448eeff568d39dae44f2"),
    "over-unicode": ("1114112", "79ee0f2cca7dcbc0f4521d0b30de85ae2eed44ff48d6be8a8964289da6e78502"),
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

        require(row["category"] == "root_execution" and row["root_case"] == "byte-access.matrix"
                and row["raw"]["status"] == "validation_refused" and row["reference"] is None,
                "byte-access root identity changed")
        require((args.fixtures / "10.nil").read_bytes() == edition.read_bytes(), "copy differs from unchanged edition")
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
    require((matches, root_matches, len(roots), refused) == (40, 33, 38, 45), "corpus totals changed")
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
    sdk = sdk_result(args, edition, "authored", 118, authored_stdout)
    receipts = invoke(args, edition, "authored", ceiling=console)
    expect_execution(receipts, edition, console, (), 118, authored_stdout)
    denied = invoke(args, edition, "authored-no-console", ceiling=0)
    expect_denial(denied, edition, "manifest_ceiling")
    return {"rebuilt": receipt, "sdk": sdk, **receipts, "zero_ceiling": denied}


def scalar_fault_proof(args, compiler, stdlib):
    original = (args.fixtures / f"{authored_stem}.matrix").read_bytes()
    partial_output = authored_stdout.removesuffix(b"65\n65\n")
    receipts = {}
    for name, (scalar, digest) in invalid_scalars.items():
        label = f"invalid-scalar-{name}"
        source = args.output / "invalid-scalar-sources" / f"{name}.matrix"
        source.parent.mkdir(exist_ok=True)
        source.write_bytes(replace_once(original, b"code being 4294967361", f"code being {scalar}".encode()))
        edition = args.output / f"{label}-rebuild" / f"{name}.nil"
        rebuilt = compile_edition(compiler, stdlib, source, edition)
        identity = pinned(edition, digest)
        sdk = sdk_result(args, edition, label, 1, partial_output, scalar_fault_stderr)
        observed = invoke(args, edition, label, ceiling=console)
        expect_execution(observed, edition, console, (), None, partial_output, "scalar_conversion")
        receipts[name] = {"edition": identity, "rebuilt": rebuilt, "sdk": sdk, **observed}
    return receipts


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
    for name, arity in ((b"text.byte_at", b"2"), (b"text.from_byte", b"1"), (b"convert.i32_to_char", b"1")):
        intrinsic = b"INTEROP_CALL intrinsic " + name + b" " + arity + b" i64"
        yield f"modified-wrapper-{name.decode()}", replace_once(
            text, intrinsic, intrinsic.removesuffix(b"i64") + b"text",
        ), "manifest_edition"
        yield f"dead-intrinsic-{name.decode()}", dead_application_rows(
            text, (intrinsic,),
        ), "manifest_unsupported"
    yield "dead-byte-length-instruction", dead_application_rows(
        text, (b"STRLEN",),
    ), "manifest_unsupported"
    yield "dead-text-catalogue-call", dead_application_rows(
        text, (b"CALL nil__std__text__trim_impl 1",),
    ), "manifest_unsupported"
    yield "dead-core-catalogue-address", dead_application_rows(
        text, (b"PUSH_FN_PTR nil__std__core__min_i32",),
    ), "manifest_unsupported"
    yield "dead-collections-catalogue-call", dead_application_rows(
        text, (b"CALL nil__std__collections__range 2",),
    ), "manifest_unsupported"
    yield "unknown-application-opcode", dead_application_rows(
        text, (b"UNKNOWN_APPLICATION_OPCODE",),
    ), "manifest_unsupported"
    yield "over-edition-limit", text.ljust(352 * 1024 + 1, b" "), "manifest_edition"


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
    scalar_faults = scalar_fault_proof(args, compiler, stdlib)
    corpus = corpus_proof(args, prior, inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "pinned input changed")
    base.write_json(args.output / "inputs.json", inputs)
    base.write_json(args.output / "boundary.json", {
        "authored": authored, "pre_execution": boundary, "scalar_faults": scalar_faults,
    })
    summary = {
        "status": "bounded_bundled_byte_access_passed", "language_profile": 48, "corpus": corpus,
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
        print(f"Bundled byte-access qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
