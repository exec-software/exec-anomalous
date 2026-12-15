#!/usr/bin/env python3
"""Compare exact Antimatter Next v3 editions with the pinned SDK parsers."""

import argparse
from collections import Counter, defaultdict
import csv
from itertools import zip_longest
import json
from pathlib import Path
import shutil
import sys
import unittest

import program_execution_proof as base

maximum_bytes = 3 * 1024 * 1024
archive_pins = {
    "libnilcompiler_core.a": "edf0059ec7a93bb6b6292021048891edfedc741448717eede678b4a8bb087c51",
    "libnil.a": "f36a65ff09ebaa43586782a95d567c1ad28352011d0fe736d6915fa1bf2683e3",
}
source_pins = {
    "nil_loader.cpp": "158b3a9fea96c0db0e4dfb249b3a4072d535c309c29aba23db6951f9e2410b69",
    "nil_loader.hpp": "9e2b33ca9417e62a56872eda1e9fda6cf73da16bdd9f36ebdf737faf5d988c3d",
    "codegen.hpp": "12dad0791a46441fe008dd8ee7d84c080efc478cbabea36d1f61615c19230561",
    "vm.hpp": "0238de4f2be537d5e9e5db2186f0e1b413b0690fbef017bd9ad9e669c15dda99",
}
edition_pins = {
    "desktop": (640949, 0, "57d6de76c0b4f6324aee8ed028e81ef98a9d58da39a8d53087567baef8d38175",
                "d987b469c72f4ce2c2043bb098618adddac112585d17ecf150c40aa05c5cca6c"),
    "server": (2944609, 2, "8970f2dfe1cf907dbce108fb310f79a3fe361c807867d1fbe6b7735045d7eb95",
               "dff5d99bbc63378ce5b9803f9aab7d1da9e6693124bc76ad641caf0daebd0418"),
}
schema_counts = {"desktop": (20, 65, 55, 136), "server": (66, 351, 127, 266)}
repeated_type_counts = {"desktop": (3, 9), "server": (10, 65)}


def pinned(path, digest):
    identity = base.record_tool(path)
    base.require(identity["sha256"] == digest, f"changed pinned input {path}")
    return identity


def successful(process, stdout, stderr, label):
    base.require(not process["timed_out"] and process["exit_code"] == 0 and not stderr,
                 f"{label} failed: {stderr.decode('utf-8', errors='replace')[:1000]}")
    return stdout


def compare_lines(actual, expected, label):
    for index, (observed, required) in enumerate(zip_longest(actual, expected), 1):
        base.require(observed == required, f"{label} differs at row {index}: {observed!r} vs {required!r}")


def compare_reports(candidate, reference, retained):
    for report in (candidate, reference, retained):
        base.require(report.startswith(b"artifact\t") and report.endswith(b"\n"), "invalid inventory framing")
    actual = candidate.split(b"\n")[:-1]
    sdk = reference.split(b"\n")[:-1]
    prior = retained.split(b"\n")[:-1]
    # Only the path may change when relocating an exact retained input.
    compare_lines(sdk[1:len(prior)], prior[1:], "retained SDK inventory")
    compare_lines(actual, sdk, "candidate and pinned SDK inventories")
    base.require(len(sdk) > len(prior), "missing schema inventory")
    return sdk


def summarize(name, rows):
    decoded = list(csv.reader((row.decode("utf-8") for row in rows), delimiter="\t",
                              escapechar="\\", doublequote=False, strict=True))
    counts = Counter(row[0] for row in decoded)
    names = ("struct_decl", "struct_field", "enum_decl", "enum_variant")
    base.require(tuple(counts[key] for key in names) == schema_counts[name], f"{name} schema count changed")
    annotations = [row[1:] for row in decoded if row[0] == "type_annotation"]
    expected = [["tuple<text,i64>", "@nil_tuple"]] if name == "server" else []
    base.require(annotations == expected, f"{name} type annotations changed")
    totals = {key: int(value) for key, value in (row for row in decoded if len(row) == 2)
              if key in {"functions", "encoded_instructions", "direct_interop_sites",
                         "unique_direct_interop_targets", "unique_direct_call_signatures", "function_annotations"}}
    base.require(totals["function_annotations"] == counts["function_annotation"], "function annotation count differs")
    sites = Counter()
    declarations = defaultdict(list)
    members = None
    for row in decoded:
        if row[0] == "interop":
            sites[row[2]] += int(row[1])
        elif row[0] in {"struct_decl", "enum_decl"}:
            members = []
            declarations[tuple(row)].append(members)
        elif row[0] in {"struct_field", "enum_variant", "type_annotation"}:
            base.require(members is not None, "orphan type member")
            members.append(row)
    base.require(sum(sites.values()) == totals["direct_interop_sites"], "interop count differs")
    repeated = [copies for copies in declarations.values() if len(copies) > 1]
    extra = sum(len(copies) - 1 for copies in repeated)
    base.require((len(repeated), extra) == repeated_type_counts[name], "repeated type count changed")
    base.require(all(all(copies[0] == copy for copy in copies[1:]) for copies in repeated),
                 "repeated type members disagree")
    return {
        **totals,
        "structs": counts["struct_decl"],
        "fields": counts["struct_field"],
        "enums": counts["enum_decl"],
        "variants": counts["enum_variant"],
        "repeated_type_names": len(repeated),
        "repeated_type_declarations": extra,
        "type_annotations": annotations,
        "interop_sites_by_namespace": dict(sites),
    }


def qualification(args):
    environment = base.clean_environment()
    environment["LC_ALL"] = "C"
    compiler = shutil.which("c++")
    base.require(compiler is not None, "c++ compiler is unavailable")
    source = Path(__file__).resolve().with_name("program_binary_v3_reference.cpp")
    include = args.sdk_source / "nilcompiler/src"
    archives = [args.sdk_build / "lib" / name for name in archive_pins]
    inputs = [base.record_tool(path) for path in (args.candidate, Path(compiler), source, Path(__file__))]
    inputs.extend(pinned(path, pin) for path, pin in zip(archives, archive_pins.values(), strict=True))
    inputs.extend(pinned(include / name, pin) for name, pin in source_pins.items())
    app = {}
    for name, (size, flags, edition_pin, report_pin) in edition_pins.items():
        edition = args.bundle / f"{name}.nil"
        base.require(edition.stat().st_size == size, f"{name} edition size changed")
        edition_identity = pinned(edition, edition_pin)
        baseline = args.retained_reference / f"{name}-v3.tsv"
        inputs.extend([edition_identity, pinned(baseline, report_pin)])
        app[name] = edition, edition_identity, baseline, size, flags

    args.output.mkdir(parents=True)
    revision = successful(*base.run(["git", "-C", args.sdk_source, "rev-parse", "HEAD"],
                                    args.output / "revision", environment=environment), "SDK revision")
    base.require(revision.decode().strip() == base.revision, "unexpected SDK revision")
    oracle = args.output / "program_binary_v3_reference"
    successful(*base.run([compiler, "-std=c++17", "-O2", "-Wall", "-Wextra", "-Werror", "-Wno-comment",
                          "-pthread", "-isystem", include, "-isystem", args.sdk_build / "generated/nil-version",
                          source, *archives, "-ldl", "-o", oracle],
                         args.output / "build-reference", environment=environment), "SDK oracle build")
    inputs.append(base.record_tool(oracle))
    base.write_json(args.output / "inputs.json", inputs)

    measurements = {}
    for name, (edition, edition_identity, baseline, size, flags) in app.items():
        reference = successful(*base.run([oracle, edition], args.output / f"{name}-reference",
                                         environment=environment), f"{name} reference")
        candidate = successful(*base.run([args.candidate, "--max-bytes", maximum_bytes, edition],
                                         args.output / f"{name}-candidate", environment=environment), f"{name} candidate")
        rows = compare_reports(candidate, reference, baseline.read_bytes())
        denied, stdout, stderr = base.run([args.candidate, "--max-bytes", size - 1, edition],
                                         args.output / f"{name}-one-byte-short", environment=environment)
        base.require(not denied["timed_out"] and denied["exit_code"] > 0 and not stdout and b"manifest_limit" in stderr,
                     f"{name} did not refuse a byte limit below the exact artifact length")
        measurements[name] = {"edition": edition_identity, "flags": flags, **summarize(name, rows),
                              "candidate_report_sha256": base.digest(candidate),
                              "byte_limit_refusal_verified": True}
    base.require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    summary = {
        "status": "antimatter_binary_v3_inventory_matched",
        "sdk_revision": base.revision,
        "inspection_maximum_bytes": maximum_bytes,
        "executed": False,
        "artifacts": measurements,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_exact_parity_and_retained_path_relocation(self):
        retained = b'artifact\t"/old/path"\nfunctions\t1\n'
        observed = b'artifact\t"/new/path"\nfunctions\t1\nstruct_decl\t"tuple<text,i64>"\n'
        self.assertEqual(len(compare_reports(observed, observed, retained)), 3)
        with self.assertRaisesRegex(AssertionError, "row 3"):
            compare_reports(observed.replace(b"text", b"bool"), observed, retained)
        with self.assertRaisesRegex(AssertionError, "retained SDK inventory"):
            compare_reports(observed, observed, retained.replace(b"functions\t1", b"functions\t2"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    paths = ("candidate", "sdk-source", "sdk-build", "bundle", "retained-reference", "output")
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
    except (AssertionError, ValueError, OSError, csv.Error) as error:
        print(f"Binary NIL v3 inspection proof failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
