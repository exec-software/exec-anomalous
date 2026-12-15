#!/usr/bin/env python3
"""Qualify ordered NIL maps and scoped time services against the pinned SDK."""

import argparse
import json
from pathlib import Path
import sys
import unittest

from program_binary_v5_proof import base, binary_header, require, require_empty_refusal
from program_typed_faults_proof import mutate_instruction, pinned, require_execution, sdk_result
from program_typed_scalars_proof import parse_probe

prior_pins = {
    "corpus.json": "305c280986cafe2c52dcda6a5020548cd873e0dfaab09fe591c9a132fe50b387",
    "summary.json": "341adf23456c67a646d98f5d69dad250b0cf409cdbdc4619920fa690b1a041c5",
}
edition_hash = "7ad6f08a95db52da285d1409bca8ad4d138533c8c1f7f3d200c3ff932f7c1d97"
fixture_pins = {
    "32.nil": edition_hash,
    "33.nil": edition_hash,
    "sdk-reference.json": "fedc0f6b3b5660f6a5eed69fe0186cc6a89e211acc4e5385a6302f7cf59f8f17",
    "authored-parallel-time.matrix": "bfa7bd8988eaf88dbf65052c8a5529d705e1e5f3b7ebbe428e8bcec872a5c56a",
    "authored-parallel-time-v5.nil": "99f86e3af4bb5611ad1d063e22cae92146324334d94ea20b938da88f412295e5",
    "authored-parallel-time-text.nil": "0a60daecc06ec91dd834c34506caf06d0995c1232b655b11e5e2be46d45d644a",
}
targets = {32: "parallel-and-time.matrix", 33: "parallel-time.matrix"}
corpus_stdout = b"257\n256\n255\n0\n0\n1\n"
authored_stdout = b"5\n0\n3\n1\n7\n0\n1\n"
console, wall, sleep = 1, 8, 16
ceiling_all = console | wall | sleep
full_order = (None, 10, None)


def invoke(args, edition, label, *, ceiling=ceiling_all, mode="forward", steps=65536, frames=16):
    env = base.clean_environment()
    env["ANOMALOUS_PROBE_TIME_MODE"] = mode
    receipts = {}
    for lane, tool in (("raw", args.candidate), ("production", args.production_candidate)):
        process, stdout, stderr = base.run(
            [tool, edition, ceiling, steps, frames], args.output / f"{label}-{lane}", environment=env,
        )
        require(not stderr, f"{label}/{lane}: unexpected stderr {stderr!r}")
        value = base.strict_json(stdout.decode())
        services = {key: value.pop(key) for key in ("required_services", "granted_services", "time_requests")}
        execution = parse_probe(process, json.dumps(value).encode(), production=lane == "production")
        receipts[lane] = {"execution": execution, "services": services}
    return receipts


def expect_services(receipt, edition, required, durations=()):
    digest = base.record_tool(edition)["sha256"]
    requests = []
    for sequence, duration in enumerate(durations, 1):
        request = {
            "kind": "wall_clock_read" if duration is None else "sleep",
            "sequence": sequence,
            "edition_sha256": digest,
        }
        if duration is not None:
            request["milliseconds"] = duration
        requests.append(request)
    require(receipt["services"] == {
        "required_services": required, "granted_services": required, "time_requests": requests,
    }, f"{edition.name}: unexpected grants or time requests {receipt['services']}")


def expect_denial(receipts, edition, error):
    for lane, status in (("raw", "validation_refused"), ("production", "admission_refused")):
        require_empty_refusal(receipts[lane]["execution"], status, error)
        expect_services(receipts[lane], edition, None)


def expect_execution(receipts, edition, required, durations, result, stdout, error=None):
    require(receipts["raw"] == receipts["production"], f"{edition.name}: admission paths differ")
    receipt = receipts["raw"]
    expect_services(receipt, edition, required, durations)
    require_execution(receipt["execution"], edition.name, result, stdout, error)


def corpus_proof(args, prior, inputs):
    require(len(prior) == 45, "prior corpus invocation count changed")
    results = []
    for index, row in enumerate(prior):
        require(row["invocation"] == index, "prior corpus order changed")
        edition = Path(row["source"])
        identity = pinned(edition, row["edition_sha256"])
        require(identity["bytes"] == row["edition_bytes"], f"corpus {index}: length changed")
        inputs.append(identity)
        label = f"corpus-{index:03}"
        current = invoke(args, edition, label)
        executions = {lane: receipt["execution"] for lane, receipt in current.items()}
        if index not in targets:
            for lane, receipt in current.items():
                require(executions[lane] == row[lane], f"{label}/{lane}: earlier execution changed")
                required = (console if executions[lane]["console_calls"] else 0)
                if executions[lane]["status"] in ("validation_refused", "admission_refused"):
                    expect_services(receipt, edition, None)
                else:
                    require(not receipt["services"]["time_requests"]
                            and receipt["services"]["required_services"] in (required, console)
                            and receipt["services"]["granted_services"] == receipt["services"]["required_services"],
                            f"{label}/{lane}: unexpected time activity or authority")
            results.append({**row, **executions})
            continue

        require(row["category"] == "root_execution" and row["root_case"] == targets[index]
                and row["raw"]["status"] == "validation_refused" and row["reference"] is None,
                f"{label}: earlier target identity changed")
        require((args.fixtures / f"{index}.nil").read_bytes() == edition.read_bytes(),
                f"{label}: edition copy differs from unchanged source")
        sdk = sdk_result(args, edition, label, 0, corpus_stdout)
        require_execution(executions["raw"], label, 0, corpus_stdout)
        expect_services(current["raw"], edition, ceiling_all, full_order)
        require_empty_refusal(executions["production"], "admission_refused", "manifest_intent")
        expect_services(current["production"], edition, None)
        reference = {
            "schema": 1, "status": "returned", "result": 0, "error": None,
            "output_hex": corpus_stdout.hex(), "source_debug": [],
        }
        results.append({**row, **executions, "reference": reference, "reference_process": sdk,
                        "time_services": current["raw"]["services"]})

    roots = [row for row in results if row["category"] == "root_execution"]
    matches = sum(row["reference"] is not None for row in results)
    root_matches = sum(row["reference"] is not None for row in roots)
    refused = sum(row["production"]["status"] == "admission_refused" for row in results)
    require((matches, root_matches, len(roots), refused) == (34, 27, 38, 45), "corpus totals changed")
    base.write_json(args.output / "corpus.json", results)
    return {
        "invocations": len(results), "roots": len(roots), "raw_matches": matches,
        "root_matches": root_matches, "production_refusals": refused, "additional_matches": list(targets),
    }

def authored_proof(args, compiler):
    formats = {}
    for form, extra, header in (
        ("v5", ("--emit-binary-nil",), binary_header),
        ("text", (), b"# NIL Textual Module"),
    ):
        label = f"authored-parallel-time-{form}"
        edition = args.fixtures / f"{label}.nil"
        rebuilt = args.output / f"{label}-rebuild" / edition.name
        build, _, stderr = base.run(
            [compiler, "--no-stdlib", "--no-bundle", "--no-context-registration", "--debug-info",
             *extra, "--output", rebuilt, args.fixtures / "authored-parallel-time.matrix"],
            rebuilt.parent, environment=base.clean_environment(),
        )
        require(build["exit_code"] == 0 and not build["timed_out"] and not stderr
                and rebuilt.read_bytes() == edition.read_bytes(), f"{label}: authored rebuild differs")
        require(edition.read_bytes().startswith(header), f"{label}: edition format changed")
        sdk = sdk_result(args, edition, label, 113, authored_stdout)
        receipts = invoke(args, edition, label)
        expect_execution(receipts, edition, ceiling_all, full_order, 113, authored_stdout)
        require(receipts["raw"]["execution"]["source_debug"], f"{label}: lost source metadata")
        denied = {}
        for name, ceiling in (("console", wall | sleep), ("epoch", console | sleep),
                              ("sleep", console | wall), ("monotonic", ceiling_all | 4)):
            denial = invoke(args, edition, f"{label}-denied-{name}", ceiling=ceiling)
            expect_denial(denial, edition, "manifest_ceiling")
            denied[name] = denial
        formats[form] = {"build": build, "sdk": sdk, **receipts, "denied": denied}
    require(formats["v5"]["raw"]["execution"] == formats["text"]["raw"]["execution"],
            "authored text and v5 execution differ")
    return formats


def edition_for(rows, *, extra=b""):
    return (
        b'# NIL Textual Module\nmodule root\n\n@ai_context("Check bounded time and map semantics.")\n'
        b"# declaration_line 1\nfunction main -> i64:\n"
        + "".join(f"    {row}\n" for row in rows).encode()
        + b"end function\n"
        + extra
    )


def negative_editions(text, binary):
    worker = b"proof__parallel_time__normalise"
    anchor = (b"PARALLEL_MAP", worker, b"i64", b"i64")
    yield "map-kind", mutate_instruction(text, anchor, b"PARALLEL_MAP " + worker + b" i64 u8"), "manifest_unsupported"
    yield "map-short", mutate_instruction(text, anchor, b"PARALLEL_MAP " + worker + b" i64"), "manifest_syntax"
    yield "map-unknown", mutate_instruction(text, anchor, b"PARALLEL_MAP unknown i64 i64"), "manifest_unsupported"
    yield "time-extra-operand", mutate_instruction(text, (b"TIME_NOW",), b"TIME_NOW 0"), "manifest_syntax"
    yield "call-wrapper", mutate_instruction(
        text, (b"TIME_NOW",), b"CALL proof__parallel_time__matrix_now_milliseconds 0",
    ), "manifest_unsupported"
    yield "altered-wrapper", mutate_instruction(
        text, (b"INTEROP_CALL", b"intrinsic", b"time.now"), b"INTEROP_CALL intrinsic time.now 1 i64",
    ), "manifest_unsupported"
    impure = b"""
# declaration_line 1
function worker(n: i64) -> i64:
    STORE_LOCAL n
    LOAD_LOCAL n
    RET
    TIME_NOW
    RET
end function
"""
    yield "dead-worker-effect", edition_for((
        "PUSH_CONST 1", "NEW_ARRAY_LITERAL 1 i64", "PARALLEL_MAP worker i64 i64",
        "LEN", "RET",
    ), extra=impure), "manifest_unsupported"
    yield "truncated-v5", binary[:-1], "manifest_layout"
    yield "unknown-v5-flags", binary[:8] + b"\x04" + binary[9:], "manifest_encoding"

def boundary_proof(args):
    edition = args.fixtures / "authored-parallel-time-text.nil"
    binary = args.fixtures / "authored-parallel-time-v5.nil"
    negatives = {}
    for label, data, error in negative_editions(edition.read_bytes(), binary.read_bytes()):
        path = args.output / f"{label}.nil"
        path.write_bytes(data)
        receipts = invoke(args, path, label)
        expect_denial(receipts, path, error)
        negatives[label] = {"edition": base.record_tool(path), **receipts}

    provider = {}
    for mode, order in (("absent", ()), ("refuse-first", full_order[:1]),
                        ("refuse-second", full_order[:2]), ("refuse-third", full_order)):
        receipts = invoke(args, edition, mode, mode=mode)
        expect_execution(receipts, edition, ceiling_all, order, None, authored_stdout[:-2], "service")
        provider[mode] = receipts
    for mode, status, stdout in (("backwards", 1, authored_stdout[:-2] + b"0\n"),
                                 ("negative", 113, authored_stdout)):
        receipts = invoke(args, edition, mode, mode=mode)
        expect_execution(receipts, edition, ceiling_all, full_order, status, stdout)
        provider[mode] = receipts

    sleeps = {}
    for label, durations, requests, result, error in (
        ("nonpositive", (-1, 0), (), 7, None),
        ("exact-limit", (500, 500), (500, 500), 7, None),
        ("cumulative-over-limit", (600, 401), (600,), None, "sleep_limit"),
        ("single-over-limit", (1001,), (), None, "sleep_limit"),
    ):
        rows = [row for duration in durations for row in (f"PUSH_CONST {duration}", "TIME_SLEEP")]
        path = args.output / f"{label}.nil"
        path.write_bytes(edition_for((*rows, "PUSH_CONST 7", "RET")))
        receipts = invoke(args, path, label, ceiling=sleep)
        expect_execution(receipts, path, sleep, requests, result, b"", error)
        sleeps[label] = {"edition": base.record_tool(path), **receipts}
    return {"before_execution": negatives, "provider": provider, "sleep_budget": sleeps}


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
        "status": "bounded_parallel_time_passed", "language_profile": 43, "corpus": corpus,
        "candidate_qualified": False, "production_admission_waived": False, "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_mutations_construct_distinct_refusals(self):
        text = edition_for((
            "PARALLEL_MAP proof__parallel_time__normalise i64 i64",
            "TIME_NOW", "INTEROP_CALL intrinsic time.now 0 i64", "RET",
        ))
        cases = list(negative_editions(text, binary_header))
        editions = {data for _, data, _ in cases}
        self.assertEqual(len(editions), len(cases))
        self.assertNotIn(text, editions)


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
        print(f"Parallel-time qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
