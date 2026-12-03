#!/usr/bin/env python3
"""Qualify bounded authored binary NIL v3 against the pinned SDK VM."""

import argparse
import json
from pathlib import Path
import shutil
import sys
import unittest

import program_binary_v3_execution_reference as adapter
from program_binary_v3_proof import archive_pins, edition_pins, pinned, source_pins, successful
from program_binary_v5_proof import base, compare_semantics, invoke, require, require_empty_refusal

v3_header = b"NIL\0\x03\0\0\0\0\0\0\0\x05\0\0\0"
fixtures = {
    "authored-meter": (
        1409, "2ca3bcdf98cc749557fe96be9e59aeb6f992b7bc08bed07419b756e088036d06",
        7, b"meter\n21\n", 2, True,
    ),
    "escaped-literals": (
        577, "01f624ebff30709120cd2a7e229ec3276cfc523214a03afa83ba968e768ecacb",
        0, b'a\tb\nc\na\\tb\\nc\n"abc"\n', 3, True,
    ),
    "unannotated-meter": (
        1325, "70b5502b8179fe3a05aeab838c984209c11941e488af110c613aae1e0bd75b51",
        7, b"meter\n21\n", 2, False,
    ),
}
text_pins = {
    "authored-meter": "3af0ceb650e54a4c4b886dc8e27dcb5bce467344a0b04d5c507dcd0155aa7d92",
    "escaped-literals": "bb80712a9d3a4b415eb628f484172b50efbb5166f38c0a531b7e4584059c4f09",
    "unannotated-meter": "1731987b39a2277b142bc2e5798a48d6533be41ed606274d37125cee919df129",
}
v5_pin = "881d0156649f96326d351a33f023d91727a3106a0552781346582b6ebdb6e34a"


def compare_fixture(args, name, binary, text, reference_tool):
    _, _, result, output, calls, authored = fixtures[name]
    reference = invoke(reference_tool, binary, args.output, name + "-v3-reference", reference=True)
    text_reference = invoke(reference_tool, text, args.output, name + "-text-reference", reference=True)
    compare_semantics(reference, text_reference, name + " reference editions")
    raw = invoke(args.candidate, binary, args.output, name + "-v3-raw")
    production = invoke(args.production_candidate, binary, args.output, name + "-v3-production", production=True)
    text_candidate = invoke(args.v5_candidate, text, args.output, name + "-text-raw")
    compare_semantics(raw, reference, name + " binary execution")
    require(raw == text_candidate and raw["status"] == "returned" and raw["result"] == result
            and raw["output_hex"] == output.hex()
            and raw["console_calls"] == calls and raw["output_bytes"] == len(output)
            and raw["source_debug"] == [], f"{name} binary and text receipts differ")
    if authored:
        require(production == raw, f"{name} production differs from raw execution")
        production_denied = invoke(args.production_candidate, binary, args.output, name + "-production-denied",
                                   production=True, ceiling=0)
        require_empty_refusal(production_denied, "admission_refused", "manifest_ceiling")
    else:
        require_empty_refusal(production, "admission_refused", "manifest_intent")
        production_denied = None
    raw_denied = invoke(args.candidate, binary, args.output, name + "-raw-denied", ceiling=0)
    require_empty_refusal(raw_denied, "validation_refused", "manifest_ceiling")
    return {
        "raw": raw, "production": production, "text": text_candidate, "reference": reference,
        "raw_denied": raw_denied, "production_denied": production_denied,
    }


def refusal(args, path, name, error, *, prior=False):
    raw_tool = args.v5_candidate if prior else args.candidate
    production_tool = args.v5_production_candidate if prior else args.production_candidate
    raw = invoke(raw_tool, path, args.output, name + "-raw")
    production = invoke(production_tool, path, args.output, name + "-production", production=True)
    require_empty_refusal(raw, "validation_refused", error)
    require_empty_refusal(production, "admission_refused", error)
    return {"name": name, "raw": raw, "production": production}


def qualification(args):
    compiler = shutil.which("c++")
    require(compiler is not None, "c++ unavailable")
    include_path = args.sdk_source / "nilcompiler/src"
    archives = [args.sdk_build / "lib" / name for name in archive_pins]
    inputs = [base.record_tool(path) for path in (
        args.candidate, args.production_candidate, args.v5_candidate, args.v5_production_candidate,
        Path(compiler), Path(__file__).resolve(), Path(adapter.__file__).resolve(),
    )]
    inputs.extend(pinned(path, digest) for path, digest in zip(archives, archive_pins.values(), strict=True))
    inputs.extend(pinned(include_path / name, digest) for name, digest in source_pins.items())
    pairs = {}
    for name, (size, digest, *_) in fixtures.items():
        binary = args.fixtures / f"{name}-v3.nil"
        text = args.fixtures / f"{name}-text.nil"
        require(binary.stat().st_size == size and binary.read_bytes().startswith(v3_header),
                f"{name} edition does not have the expected v3 size and header")
        inputs.extend([pinned(binary, digest), pinned(text, text_pins[name])])
        pairs[name] = binary, text
    v5 = args.fixtures / "authored-meter-v5.nil"
    inputs.append(pinned(v5, v5_pin))
    applications = {}
    for name, (size, _, digest, _) in edition_pins.items():
        path = args.bundle / f"{name}.nil"
        require(path.stat().st_size == size, f"changed Antimatter {name} size")
        inputs.append(pinned(path, digest))
        applications[name] = path

    args.output.mkdir(parents=True)
    environment = base.clean_environment()
    environment["LC_ALL"] = "C"
    revision = successful(*base.run(["git", "-C", args.sdk_source, "rev-parse", "HEAD"],
                                    args.output / "revision", environment=environment), "SDK revision")
    require(revision.decode().strip() == base.revision, "unexpected SDK revision")
    reference_tool = args.output / "v3-execution-reference"
    source = reference_tool.with_suffix(".cpp")
    generated, provenance = adapter.generate()
    source.write_bytes(generated)
    base.write_json(reference_tool.with_suffix(".json"), {
        **provenance, "adapter_sha256": base.digest(Path(adapter.__file__).read_bytes()),
    })
    successful(*base.run([
        compiler, "-std=c++17", "-O2", "-Wall", "-Wextra", "-Werror", "-Wno-comment",
        "-pthread", "-isystem", include_path, "-isystem", args.sdk_build / "generated/nil-version",
        source, *archives, "-ldl", "-o", reference_tool,
    ], args.output / "build-reference", environment=environment), "SDK oracle build")
    inputs.extend([base.record_tool(source), base.record_tool(reference_tool)])
    base.write_json(args.output / "inputs.json", inputs)

    results = {
        name: compare_fixture(args, name, binary, text, reference_tool)
        for name, (binary, text) in pairs.items()
    }
    binary, text = pairs["authored-meter"]
    payload = binary.read_bytes()
    refused = [
        refusal(args, text, "text-to-v3", "manifest_edition"),
        refusal(args, v5, "v5-to-v3", "manifest_version"),
        refusal(args, binary, "v3-to-v5", "manifest_version", prior=True),
    ]
    for name, data, reason in (
        ("truncated", payload[:-1], "manifest_layout"),
        ("trailing-data", payload + b"\0", "manifest_layout"),
        ("unsupported-type-annotations", payload[:8] + b"\x02" + payload[9:], "manifest_unsupported"),
    ):
        path = args.output / f"{name}.nil"
        path.write_bytes(data)
        refused.append(refusal(args, path, name, reason))
    for name, path in applications.items():
        refused.append(refusal(args, path, "antimatter-" + name, "manifest_limit"))
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "receipts.json", {"fixtures": results, "refusals": refused})
    summary = {
        "status": "bounded_binary_v3_execution_passed", "language_profile": 22,
        "sdk_revision": base.revision, "binary_text_vm_matches": len(results),
        "authored_production_runs": 2, "native_execution": False,
        "unchanged_antimatter_execution_limit_refusals": len(applications),
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_scope_and_output(self):
        self.assertEqual(len(v3_header), 16)
        self.assertEqual(v3_header[-4:], b"\x05\0\0\0")
        self.assertEqual(sum(fields[-1] for fields in fixtures.values()), 2)
        self.assertEqual(len(fixtures["escaped-literals"][3]), 20)

    def test_reference_routes_the_original_binary_bytes(self):
        source, _ = adapter.generate()
        self.assertIn(b"ny::parseBinaryProgram(input, constants)", source)
        self.assertIn(b"ny::parseBinaryNilModule(declaration_input)", source)
        self.assertIn(b"\\x03\\0\\0\\0", source)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    paths = ("candidate", "production-candidate", "v5-candidate", "v5-production-candidate",
             "fixtures", "sdk-source", "sdk-build", "bundle", "output")
    for name in paths:
        parser.add_argument("--" + name, type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    if args.self_test:
        result = unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(proof_tests))
        return 0 if result.wasSuccessful() else 1
    for name in paths:
        if getattr(args, name.replace("-", "_")) is None:
            parser.error("--" + name + " is required")
    try:
        qualification(args)
    except (AssertionError, ValueError, OSError) as error:
        print(f"Binary NIL v3 execution qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
