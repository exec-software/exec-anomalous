#!/usr/bin/env python3
"""Qualify the bounded NIL telemetry relay against the pinned SDK."""

import argparse
import json
from pathlib import Path
import sys
import time
import unittest

from program_binary_v5_proof import base, require, require_empty_refusal
from program_parallel_time_proof import (
    ceiling_all, console, expect_denial, expect_execution, expect_services, invoke,
)
from program_typed_faults_proof import mutate_instruction, pinned, require_execution, sdk_result

prior_pins = {
    "corpus.json": "bf44823beb09a1ab2ecfe43efee3bc27ffe7cabc6bd2a2f30f28a5b8d72e2804",
    "summary.json": "732acd6d9bdc0eebe414ddc1d9bbb2dd1f0ac24757a699c82c0a8220493efbeb",
}
target = 41
edition_hash = "c32ef31173cd6ce48d2ab1569552237b473d93ade521243b7b72f58052275f27"
authored_stem = "authored-bundled-telemetry-relay"
authored_filename = f"{authored_stem}-text.nil"
authored_stdout = b"2147483647\n-2147483648\n-1\n1234567890123\n-1\n49\n25\n2\n5\n-1\n4\n5\nedge\nsink\n"
fixture_pins = {
    "41.nil": edition_hash,
    "sdk-reference.json": "62d5609bd9c1482f594e2d1f571364ba1d987ab521c8212555526b3ea474b7c7",
    "stable-telemetry.stdout": "59da4ba5ae059e96474a8e9650d35f094f2eb4694cab4715fc6fc30445caa0a8",
    f"{authored_stem}.matrix": "cf477548402816bb7e0454b089d987d9541f4d1daea658db705006cf2edcc5f7",
    authored_filename: "dc41f95b61e55f78a3d1f81154bc35d0d78e06422abf868cccf5bf3e5e8a690f",
}
weighted_score_line = 52
weighted_score_offset = 1864356450
forward_clock_start = 1_700_000_000_000


def original_sdk_proof(args, edition, stable_stdout):
    started = time.time_ns() // 1_000_000
    process, stdout, stderr = base.run(
        [args.sdk, "--no-ai", edition], args.output / "original-sdk", environment=base.clean_environment(),
    )
    ended = time.time_ns() // 1_000_000
    require(process["exit_code"] == 0 and not process["timed_out"] and not stderr,
            "unchanged SDK execution failed")
    lines = stdout.splitlines(keepends=True)
    require(len(lines) == len(stable_stdout.splitlines()), "unchanged SDK output shape differs")
    score = int(lines[weighted_score_line])
    inferred = score - weighted_score_offset
    require(started <= inferred <= ended, "SDK weighted score disagrees with process wall time")
    lines[weighted_score_line] = b"<weighted-score>\n"
    require(b"".join(lines) == stable_stdout, "unchanged SDK stable output differs")
    return {**process, "weighted_score": score, "inferred_start_ms": inferred,
            "wall_bounds_ms": [started, ended]}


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

        require(row["category"] == "root_execution" and row["root_case"] == "telemetry-relay.matrix"
                and row["raw"]["status"] == "validation_refused" and row["reference"] is None,
                "telemetry root identity changed")
        require((args.fixtures / "41.nil").read_bytes() == edition.read_bytes(), "copy differs from unchanged edition")
        stable_stdout = (args.fixtures / "stable-telemetry.stdout").read_bytes()
        sdk = original_sdk_proof(args, edition, stable_stdout)
        expected = replace_once(stable_stdout, b"<weighted-score>",
                                str(forward_clock_start + weighted_score_offset).encode())
        require_execution(executions["raw"], label, 0, expected)
        expect_services(current["raw"], edition, ceiling_all, (None, 5, None))
        require_empty_refusal(executions["production"], "admission_refused", "manifest_intent")
        expect_services(current["production"], edition, None)
        reference = {
            "schema": 1, "status": "returned", "result": 0, "error": None,
            "output_hex": expected.hex(), "source_debug": [],
        }
        results.append({**row, **executions, "reference": reference, "reference_process": sdk,
                        "time_services": current["raw"]["services"]})

    roots = [row for row in results if row["category"] == "root_execution"]
    matches = sum(row["reference"] is not None for row in results)
    root_matches = sum(row["reference"] is not None for row in roots)
    refused = sum(row["production"]["status"] == "admission_refused" for row in results)
    require((matches, root_matches, len(roots), refused) == (43, 36, 38, 45), "corpus totals changed")
    base.write_json(args.output / "corpus.json", results)
    return {
        "invocations": len(results), "roots": len(roots), "raw_matches": matches,
        "root_matches": root_matches, "production_refusals": refused, "additional_matches": [target],
    }

def authored_proof(args, compiler):
    edition = args.fixtures / authored_filename
    source = args.fixtures / f"{authored_stem}.matrix"
    rebuilt = args.output / "authored-rebuild" / authored_filename
    receipt, _, stderr = base.run(
        [compiler, "--no-stdlib", "--no-bundle", "--output", rebuilt, source],
        rebuilt.parent, environment=base.clean_environment(),
    )
    require(receipt["exit_code"] == 0 and not receipt["timed_out"] and not stderr
            and rebuilt.read_bytes() == edition.read_bytes(), "authored SDK rebuild differs")
    sdk = sdk_result(args, edition, "authored", 121, authored_stdout)
    receipts = invoke(args, edition, "authored", ceiling=console)
    expect_execution(receipts, edition, console, (), 121, authored_stdout)
    denied = invoke(args, edition, "authored-no-console", ceiling=0)
    expect_denial(denied, edition, "manifest_ceiling")
    return {"rebuilt": receipt, "sdk": sdk, **receipts, "zero_ceiling": denied}


def time_proof(args):
    edition = args.fixtures / "41.nil"
    stable_stdout = (args.fixtures / "stable-telemetry.stdout").read_bytes()
    stable_lines = stable_stdout.splitlines(keepends=True)
    controls = {}
    for mode, start, guard in (("negative", -10, b"1\n"),
                               ("backwards", forward_clock_start + 10, b"0\n")):
        lines = stable_lines.copy()
        lines[weighted_score_line] = f"{start + weighted_score_offset}\n".encode()
        lines[82] = guard
        receipt = invoke(args, edition, f"time-{mode}", mode=mode)
        require_execution(receipt["raw"]["execution"], mode, 0, b"".join(lines))
        expect_services(receipt["raw"], edition, ceiling_all, (None, 5, None))
        require_empty_refusal(receipt["production"]["execution"], "admission_refused", "manifest_intent")
        expect_services(receipt["production"], edition, None)
        controls[mode] = receipt
    return controls


def replace_once(data, before, after):
    require(data.count(before) == 1, f"expected unique anchor {before!r}")
    return data.replace(before, after)


def dead_application_rows(data, rows):
    body = b"\n".join(b"    " + row for row in rows)
    return data + b"\n# declaration_line 1\nfunction unused_control -> void:\n    RET\n" + body + b"\nend function\n"


def negative_fixtures(authored, original):
    yield "mixed-global-width", mutate_instruction(
        authored, (b"STORE_GLOBAL", b"proof::telemetry::frames_seen", b"i32"),
        b"STORE_GLOBAL proof::telemetry::frames_seen i64",
    ), "manifest_syntax"
    yield "wrong-envelope-layout", replace_once(
        authored, b"    item: proof::telemetry::measurement\n",
        b"    item: proof::telemetry::frame_header\n",
    ), "manifest_unsupported"
    inherit = b"struct proof::telemetry::counting_sink\n    name: String\n    delivered: i32\n"
    yield "changed-inherited-width", replace_once(
        authored, inherit, inherit.replace(b"delivered: i32", b"delivered: i64"),
    ), "manifest_syntax"
    label = b"proof::telemetry::sink::relay__L_if_end_0"
    yield "foreign-method-label", mutate_instruction(
        authored, (b"JMP_IF_NOT", label),
        b"JMP_IF_NOT proof::telemetry::tagged::relay__L_if_end_0",
    ), "manifest_syntax"
    yield "changed-registration-context", replace_once(
        authored, b'const S_JSON_7297034957649493749 = "Verify signed telemetry counters, aggregate aliases and inherited dispatch."',
        b'const S_JSON_7297034957649493749 = "Unbound context."',
    ), "manifest_unsupported"
    yield "dead-registrar-call", dead_application_rows(
        authored, (b"CALL __nilaix_register_ai_context_7297034957649493749 0",),
    ), "manifest_unsupported"
    yield "dead-native-call", dead_application_rows(
        original, (b"CALL relay__telemetry__to_network_order 1",),
    ), "manifest_unsupported"
    yield "changed-inert-native-body", mutate_instruction(
        original, (b"INLINE_ASM", b"x86_64", b"S13", b"1", b"1"),
        b"INLINE_ASM x86_64 S13 0 1",
    ), "manifest_unsupported"
    yield "malformed-console-intrinsic", dead_application_rows(
        original, (b"INTEROP_CALL intrinsic console.writeln 2 void",),
    ), "manifest_unsupported"
    portable = b"function relay__telemetry__to_network_order_portable(word: i64) -> i64:\n"
    require(original.count(portable) == 1, "portable helper changed")
    end = original.index(b"end function\n", original.index(portable))
    yield "fault-in-raw-owner-call-closure", (
        original[:end] + b"    FAULT_RAISE relay::telemetry::malformed_frame\n" + original[end:]
    ), "manifest_unsupported"
    yield "over-telemetry-edition-limit", original.ljust(128 * 1024 + 1, b" "), "manifest_edition"
    yield "over-public-edition-limit", original.ljust(416 * 1024 + 1, b" "), "manifest_edition"


def boundary_proof(args, original):
    authored = (args.fixtures / authored_filename).read_bytes()
    receipts = {}
    for label, data, error in negative_fixtures(authored, original):
        path = args.output / f"{label}.nil"
        path.write_bytes(data)
        observed = invoke(args, path, label)
        expect_denial(observed, path, error)
        receipts[label] = {"edition": base.record_tool(path), **observed}
    return receipts


def package_proof(args):
    original = (args.fixtures / "41.nil").read_bytes()
    main = b"# declaration_line 816\nfunction main -> i32:\n"
    text = replace_once(original, main, b'@ai_context("Check combined telemetry execution.")\n' + main)
    edition = args.output / "telemetry-with-intent.nil"
    edition.write_bytes(text)
    stable = (args.fixtures / "stable-telemetry.stdout").read_bytes()
    expected = replace_once(stable, b"<weighted-score>",
                            str(forward_clock_start + weighted_score_offset).encode())
    receipts = invoke(args, edition, "telemetry-with-intent")
    expect_execution(receipts, edition, ceiling_all, (None, 5, None), 0, expected)
    denied = invoke(args, edition, "telemetry-with-intent-no-time", ceiling=console)
    expect_denial(denied, edition, "manifest_ceiling")

    authored = (args.fixtures / authored_filename).read_bytes()
    incorrect = args.output / "incorrect-enum-payload-width.nil"
    incorrect.write_bytes(replace_once(authored, b"UNWRAP_VARIANT 1 proof::telemetry::frame_kind i32",
                                      b"UNWRAP_VARIANT 1 proof::telemetry::frame_kind i64"))
    width = invoke(args, incorrect, "incorrect-enum-payload-width", ceiling=console)
    prefix = b"".join(authored_stdout.splitlines(keepends=True)[:9])
    expect_execution(width, incorrect, console, (), None, prefix, "enum_shape")
    return text, {"edition": base.record_tool(edition), **receipts,
                  "console_only": denied, "incorrect_enum_width": width}


def global_range_proof(args):
    original = (args.fixtures / authored_filename).read_bytes()
    source = b"    PUSH_CONST   2147483647  ; line 3\n    CAST         i32  ; line 3\n"
    edition = args.output / "out-of-range-i32-global.nil"
    edition.write_bytes(replace_once(original, source, b"    PUSH_CONST   2147483648  ; line 3\n"))
    sdk = sdk_result(
        args, edition, "out-of-range-i32-global", 1, b"",
        b"NIL interpreter runtime error: Global 'proof::telemetry::frames_seen' value does not match storage type 'i32'\n",
    )
    observed = invoke(args, edition, "out-of-range-i32-global", ceiling=console)
    expect_execution(observed, edition, console, (), None, b"", "scalar_conversion")
    return {"edition": base.record_tool(edition), "sdk": sdk, **observed}


def qualification(args):
    compiler = args.sdk.with_name("nilcompiler")
    inputs = [pinned(args.sdk, base.interpreter_hash), pinned(compiler, base.compiler_hash)]
    inputs.extend(base.record_tool(path) for path in (args.candidate, args.production_candidate, Path(__file__)))
    inputs.extend(pinned(args.fixtures / name, digest) for name, digest in fixture_pins.items())
    inputs.extend(pinned(args.previous_proof / name, digest) for name, digest in prior_pins.items())
    prior = base.strict_json((args.previous_proof / "corpus.json").read_text())
    args.output.mkdir(parents=True)
    authored = authored_proof(args, compiler)
    original_with_intent, packaged = package_proof(args)
    boundary = boundary_proof(args, original_with_intent)
    time = time_proof(args)
    global_range = global_range_proof(args)
    corpus = corpus_proof(args, prior, inputs)
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "pinned input changed")
    base.write_json(args.output / "inputs.json", inputs)
    base.write_json(args.output / "boundary.json", {
        "authored": authored, "packaged_telemetry": packaged, "pre_execution": boundary, "time": time, "global_range": global_range,
    })
    summary = {
        "status": "bounded_telemetry_relay_passed", "language_profile": 51, "corpus": corpus,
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
        print(f"Telemetry relay qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
