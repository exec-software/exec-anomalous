#!/usr/bin/env python3
"""Qualify scoped v3 monotonic clock reads against the pinned Antimatter interpreter."""

import argparse
import json
from pathlib import Path
import struct
import sys
import unittest

from program_binary_v3_execution_proof import v3_header
from program_binary_v3_integer_text_proof import binary_edition, function_row, refused, sdk_result, wire_string
from program_binary_v3_proof import pinned
from program_binary_v5_proof import base, invoke, require, require_empty_refusal

fixtures = {
    "clock-preflight.ny": "50a2fce78469a5477bcf8aa266740029fcbd216dd3b43c20291e940ddba51c42",
    "clock-preflight-v3.nil": "e8a4eed1b2c3e3b0782f78112981d46165823d196a1cc0fbe0e32f5a88dc7600",
    "clock-preflight-text.nil": "78ae4a37fe1c4a5b1ee0cb2cce01da0d884f1317f21dc544d0b1445cacb3ab98",
    "clock-preflight-verification.json": "8642d8b504a889587cf7983f87deec94ef64c3a18e13c2d988608155558beb08",
}
interpreter_pin = "ca3174e628b80e06df23e44a32872ae3e3aa37750b0ef2b8f8903414c4c09c05"
clock_sdk_introduction = "918c85494c20add6ae649c3949edac414e511c2d"
clock_read = 4
console_write = 1
mode_environment = "ANOMALOUS_PROBE_CLOCK_MODE"
intent = "Check scoped monotonic clock reads."
wrapper_name = "nil__std__datetime__monotonic_milliseconds"
wrapper_annotation = '@interop("std_time")'
read_clock = ("INTEROP_CALL", "std_time", "monotonic_milliseconds", "0", "i64")
ret = ("RET",)
success = (("PUSH_CONST", "106"), ret)
wrapper_body = (read_clock, ret)
section_header = struct.Struct("<IQQ")


def expected_values(read):
    return (
        read, ("PUSH_CONST", "-7"), ("CMP_EQ",), ("JMP_IF_NOT", "failed"),
        read, ("PUSH_CONST", "9"), ("CMP_EQ",), ("JMP_IF_NOT", "failed"),
        *success, ("LABEL", "failed"), ("PUSH_CONST", "1"), ret,
    )


def wrapper_edition(instructions, *, annotation=wrapper_annotation, name=wrapper_name, body=wrapper_body):
    edition = binary_edition(instructions, intent=intent, helpers=((name, "i64", body),))
    helper = function_row(name, "i64", body)
    annotated = function_row(name, "i64", body, annotations=(annotation,))
    # Reuse the bounded v3 generator and insert the helper annotation into its
    # function section, regenerating the following section offsets.
    sections = []
    for index in range(5):
        tag, offset, length = section_header.unpack_from(edition, len(v3_header) + index * section_header.size)
        section = edition[offset:offset + length]
        if tag == 2:
            require(section.endswith(helper), "expected the helper last in the function section")
            section = section[:-len(helper)] + annotated
        sections.append((tag, section))
    header = bytearray(v3_header)
    offset = len(v3_header) + len(sections) * section_header.size
    for tag, section in sections:
        header.extend(section_header.pack(tag, offset, len(section)))
        offset += len(section)
    return bytes(header) + b"".join(section for _, section in sections)


def invalid_fixtures():
    for label, operation in (
        ("wrong-provider", ("INTEROP_CALL", "runtime", *read_clock[2:])),
        ("wall-clock", (*read_clock[:2], "now", *read_clock[3:])),
        ("sleep", (*read_clock[:2], "sleep", *read_clock[3:])),
        ("wrong-arity", (*read_clock[:3], "1", "i64")),
        ("wrong-result", (*read_clock[:4], "i32")),
        ("extra-metadata", (*read_clock, "i64")),
    ):
        yield label, binary_edition((*success, operation, ("POP",), *success), intent=intent), "manifest_unsupported"
    yield "wrapper-provider", wrapper_edition(success, annotation='@interop("runtime")'), "manifest_unsupported"
    yield "wrapper-name", wrapper_edition(success, name="wrong_clock"), "manifest_unsupported"
    yield "wrapper-body", wrapper_edition(success, body=(*wrapper_body, ("NOP",))), "manifest_unsupported"
    yield "wrapper-target", wrapper_edition(
        success, body=((*read_clock[:2], "now", *read_clock[3:]), ret),
    ), "manifest_unsupported"


def lanes(args, edition, label, *, ceiling=clock_read, mode="increasing", steps=65536):
    environment = base.clean_environment()
    environment[mode_environment] = mode
    receipts = {}
    for lane, tool in (("raw", args.candidate), ("production", args.production_candidate)):
        process, stdout, stderr = base.run(
            [tool, edition, ceiling, steps], args.output / f"{label}-{lane}", environment=environment,
        )
        require(process["exit_code"] == 0 and not process["timed_out"] and not stderr,
                f"{label}/{lane}: probe failed: {stderr!r}")
        receipt = base.strict_json(stdout.decode())
        require(set(receipt) == {
            "status", "result", "error", "output_hex", "instructions", "console_calls", "output_bytes",
            "source_debug", "f64_literals", "required_services", "granted_services", "clock_requests",
        }, f"{label}/{lane}: unexpected receipt fields")
        require(receipt["console_calls"] == receipt["output_bytes"] == 0 and receipt["output_hex"] == "",
                f"{label}/{lane}: unexpected console effect")
        receipts[lane] = receipt
    return receipts


def expect_execution(
    args, edition, label, *, required=clock_read, result=106, reads=2,
    error=None, mode="increasing", ceiling=clock_read, steps=65536, instructions=None,
):
    receipts = lanes(args, edition, label, ceiling=ceiling, mode=mode, steps=steps)
    raw = receipts["raw"]
    require(raw == receipts["production"], f"{label}: runtime receipts differ")
    expected_status = "returned" if error is None else "execution_refused"
    require((raw["status"], raw["error"], raw["result"]) == (expected_status, error, result),
            f"{label}: unexpected outcome {raw}")
    require(raw["required_services"] == raw["granted_services"] == required,
            f"{label}: derived or granted authority changed")
    digest = base.record_tool(edition)["sha256"]
    require(raw["clock_requests"] == [
        {"edition_sha256": digest, "sequence": sequence} for sequence in range(1, reads + 1)
    ], f"{label}: provider requests changed or retried")
    if instructions is not None:
        require(raw["instructions"] == instructions, f"{label}: runtime instruction count changed")
    return receipts


def reject(args, edition, label, error, *, ceiling=clock_read):
    receipts = lanes(args, edition, label, ceiling=ceiling)
    for lane, expected in (("raw", "validation_refused"), ("production", "admission_refused")):
        receipt = receipts[lane]
        require_empty_refusal(receipt, expected, error)
        require(receipt["clock_requests"] == [] and receipt["required_services"] is None
                and receipt["granted_services"] is None, f"{label}/{lane}: refusal issued a grant or request")
    return receipts


def qualification(args):
    inputs = [pinned(args.sdk, interpreter_pin)]
    inputs.extend(base.record_tool(path) for path in (
        args.candidate, args.production_candidate, args.previous_candidate, args.previous_production_candidate,
        Path(__file__).resolve(),
    ))
    inputs.extend(pinned(args.fixtures / name, digest) for name, digest in fixtures.items())
    args.output.mkdir(parents=True, exist_ok=True)

    def write(name, data):
        path = args.output / f"{name}.nil"
        path.write_bytes(data)
        inputs.append(base.record_tool(path))
        return path

    authored = args.fixtures / "clock-preflight-v3.nil"
    control = write("clockless", binary_edition(success, intent=intent))
    direct = write("clock-direct", binary_edition(expected_values(read_clock), intent=intent))
    wrapped = write("clock-wrapper", wrapper_edition(expected_values(("CALL", wrapper_name, "0"))))
    unused = write("clock-unused-wrapper", wrapper_edition(success))
    matched = {
        "sdk_v3": sdk_result(args, authored, "sdk-v3", 106),
        "sdk_text": sdk_result(args, args.fixtures / "clock-preflight-text.nil", "sdk-text", 106),
        "authored": expect_execution(args, authored, "authored", ceiling=clock_read | console_write),
        "direct": expect_execution(args, direct, "direct"),
        "wrapper": expect_execution(args, wrapped, "wrapper"),
        "equal_negative": expect_execution(args, authored, "equal-negative", mode="equal"),
        "clockless": expect_execution(args, control, "clockless", required=0, reads=0, mode="absent"),
        "unused_clock": expect_execution(args, unused, "unused-clock", reads=0, mode="absent"),
    }
    refusals = {
        "missing_grant": reject(args, authored, "missing-grant", "manifest_ceiling", ceiling=0),
        "console_only": reject(args, direct, "console-only", "manifest_ceiling", ceiling=console_write),
        "unused_clock_requires_grant": reject(args, unused, "unused-clock-denied", "manifest_ceiling", ceiling=0),
        "previous_profile_authored": refused(args, authored, "previous-authored", "manifest_unsupported", previous=True),
        "previous_profile_direct": refused(args, direct, "previous-direct", "manifest_unsupported", previous=True),
        "previous_profile_clock_ceiling": refused(
            args, control, "previous-clock-ceiling", "manifest_ceiling", previous=True, ceiling=clock_read,
        ),
    }
    for label, data, error in invalid_fixtures():
        refusals[label] = reject(args, write(label, data), label, error)
    for tool, production in ((args.previous_candidate, False), (args.previous_production_candidate, True)):
        lane = "production" if production else "raw"
        receipt = invoke(tool, control, args.output, f"previous-clockless-{lane}", production=production, ceiling=0)
        expected = dict(matched["clockless"][lane])
        for key in ("required_services", "granted_services", "clock_requests"):
            del expected[key]
        require(receipt == expected, f"profile 40 changed clockless execution in the {lane} lane")
    faults = {}
    for mode, reads, instructions in (("absent", 0, 1), ("refuse-first", 1, 1),
                                       ("refuse-second", 2, 4), ("backwards", 2, 4)):
        faults[mode] = expect_execution(args, authored, mode, mode=mode, result=None, reads=reads,
                                        error="service", instructions=instructions)
    faults["fuel_before_second_read"] = expect_execution(
        args, authored, "fuel-before-second-read", steps=3, result=None, reads=1, error="instruction_limit",
        instructions=3,
    )
    require(all(base.record_tool(Path(item["path"])) == item for item in inputs), "proof input changed")
    base.write_json(args.output / "inputs.json", inputs)
    base.write_json(args.output / "receipts.json", {"matched": matched, "refusals": refusals, "faults": faults})
    summary = {
        "status": "bounded_v3_monotonic_clock_passed", "language_profile": 40,
        "sdk_clock_introduction": clock_sdk_introduction, "clock_authority": clock_read,
        "retained_return": matched["authored"]["raw"]["result"],
        "retained_clock_requests": len(matched["authored"]["raw"]["clock_requests"]),
        "pre_execution_boundary_refusals": len(refusals), "runtime_boundary_refusals": len(faults),
        "native_execution": False,
    }
    base.write_json(args.output / "summary.json", summary)
    print(json.dumps(summary, sort_keys=True))


class proof_tests(unittest.TestCase):
    def test_direct_and_wrapper_clock_shapes(self):
        direct = binary_edition(expected_values(read_clock), intent=intent)
        wrapped = wrapper_edition(expected_values(("CALL", wrapper_name, "0")))
        self.assertTrue(direct.startswith(v3_header) and wrapped.startswith(v3_header))
        self.assertEqual(direct.count(wire_string("monotonic_milliseconds")), 2)
        self.assertEqual(wrapped.count(wire_string("monotonic_milliseconds")), 1)
        self.assertEqual(wrapped.count(wire_string(wrapper_annotation)), 1)
        self.assertEqual(wrapped.count(wire_string(wrapper_name)), 3)
        for index in range(5):
            tag, offset, length = section_header.unpack_from(wrapped, len(v3_header) + index * section_header.size)
            self.assertEqual(tag, index + 1)
            self.assertLessEqual(offset + length, len(wrapped))
        self.assertEqual(offset + length, len(wrapped))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    paths = ("candidate", "production-candidate", "previous-candidate", "previous-production-candidate",
             "fixtures", "sdk", "output")
    for name in paths:
        parser.add_argument(f"--{name}", type=lambda path: Path(path).resolve())
    args = parser.parse_args()
    if args.self_test:
        result = unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(proof_tests))
        return 0 if result.wasSuccessful() else 1
    for name in paths:
        if getattr(args, name.replace("-", "_")) is None:
            parser.error(f"--{name} is required")
    try:
        qualification(args)
    except (AssertionError, ValueError, OSError) as error:
        print(f"Binary NIL v3 monotonic clock qualification failed. {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
