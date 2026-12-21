#!/usr/bin/env python3
"""Compare conversation self-test records without comparing emulator speed.

By default require the same native task, storage and display observations.
With one file, verify the native reference against its pinned workload.
Use --application-only to compare another execution path's application
observations without requiring native storage, task or display evidence.
"""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

# Keep the v1 contract independent of later preview modes or sample edits.
schema = "anomalous.antimatter.conversations.v1"
replay_schema = "anomalous.antimatter.conversations.v2"
# Independently pinned from the two engines. Never derive the expected result
# from the launcher, a user-supplied reference, or the candidate being tested.
replay_application = "976ed20dd4d5eb4e98c6a5e3aa59bdd375372daad30fb88594dcfcc045934172"
replay_native = "e20241c620a0ceecb26644a5b61a4de12a7bf519aaae69e7eec37adea11a71ff"
packages = {
    "conversations.re": "981b150b3d9a3f59fd77ef611c4413a146403fb56bab579f75f74dfacf591f89",
    "save.re": "6aad5a4bfc0ebd9e7253b95e199e55e360fc0c54221b0c27d6aea394e604e723",
}
initial = "355bdbb010c3fb5399925128e91ea7e118c43f8eb8d8a235e080b79cece5111d"
frames = {
    "initial": initial, "up": initial, "pgup": initial, "reopen": initial,
    "down": "c014e0ae14ec8f8d4c963ebbab7227edea6fc3ae1679869f1d4cb8d6a46331fa",
    "pgdn": "812e4ade75634ece0374a45e7bef506e2724a2362345b8feb4fb1688bd93a943",
}
logical_disk = "fa1bc2235ce50e926583aec92686e26db1be0b4ea0f6eae1b21b8f8f7dea9b8f"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def unique_fields(pairs):
    fields = dict(pairs)
    require(len(fields) == len(pairs), "Duplicate field in receipt.")
    return fields


def check_header(data):
    require(isinstance(data, dict) and data.get("schema") in (schema, replay_schema), "Unknown receipt format.")
    require(isinstance(data.get("target"), str) and data["target"].strip(), "Missing target.")


def read(path):
    data = json.loads(path.read_bytes(), object_pairs_hook=unique_fields)
    check_header(data)
    return data


def exact_fields(fields, expected):
    # The exchanges and boot summaries are flat JSON objects. In Python
    # equality alone would also accept true for 1 or 0.0 for 0.
    return fields == expected and all(type(fields[k]) is type(v) for k, v in expected.items())


def check_exchanges(record):
    exchanges = record.get("exchanges")
    require(isinstance(exchanges, list) and len(exchanges) == 4, "Expected four exchanges.")
    empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    proposal = "daa3792f9f05d70b002553e636771268ba4da5700fa28812778f117f087a6fc2"
    absent = "f4c3403e97bfc331b0227f7ca01d0f163c6c5a6969ca6a48e7bbd7163b692201"
    saved = "0dcb493a7097b0c4285d9bf851ec306f97e5fd4336ed88bfb9f11f886bb3b556"
    for index, stage in enumerate(("initial load", "save", "reload", "cold reopen")):
        expected = {
            "method": "conversations:save" if index == 1 else "conversations:load",
            "request_bytes": 1256 if index == 1 else 0,
            "request_sha256": proposal if index == 1 else empty,
            "reply_bytes": 1303 if index else 106, "reply_sha256": saved if index else absent,
        }
        require(exact_fields(exchanges[index], expected), f"{stage} differs from the pinned workload.")


def check_native_identity(record):
    require(record.get("accelerator") in ("kvm", "tcg"), "Unknown native accelerator.")
    image = record.get("boot_sha256")
    require(isinstance(image, str) and re.fullmatch("[0-9a-f]{64}", image), "Invalid native image digest.")
    require(record.get("packages") == packages, "Unexpected Matrix packages.")


def check_native(record):
    check_native_identity(record)
    times = record.get("round_trip_ns")
    require(isinstance(times, list) and len(times) == 4 and all(type(t) is int and t > 0 for t in times),
            "Invalid native exchange times.")
    require(record.get("frames_rgb24_sha256") == frames, "Unexpected native navigation frames.")
    native = record.get("native")
    require(isinstance(native, dict) and native.keys() == {"boots", "logical_disk_sha256"}
            and native["logical_disk_sha256"] == logical_disk, "Unexpected native logical disk.")
    boots = native["boots"]
    require(isinstance(boots, list) and len(boots) == 2, "Expected a save boot and a read-only boot.")
    for boot, tasks, changes in zip(boots, (8, 2), (1, 0)):
        expected = {
            "program_tasks": tasks, "termination": "closed", "commits": changes,
            "sector_flushes": 2 * changes, "sector_writes": 129 * changes,
            "authority_revoked": True, "resources_restored": True,
        }
        require(exact_fields(boot, expected), "Unexpected native shutdown accounting.")


def fingerprint(data):
    encoded = json.dumps(data, sort_keys=True, separators=(",", ":"), allow_nan=False)
    return sha256(encoded.encode()).hexdigest()


def check_reference(reference):
    check_header(reference)
    require(reference["target"] == "native", "The reference must come from the native self-test.")
    if reference["schema"] == schema:
        check_native(reference)
        check_exchanges(reference)
    else:
        check_native_identity(reference)
        require(fingerprint(reference.get("application")) == replay_application,
                "Reference differs from the pinned three-page workload.")
        require(fingerprint(reference.get("native")) == replay_native,
                "Unexpected reference frames, disk or shutdown evidence.")


def compare_replay(reference, candidate, application_only):
    # Use the already validated reference to identify the failing step.
    actual = candidate.get("application")
    expected = reference["application"]
    require(isinstance(actual, dict) and actual.keys() == expected.keys(), "Invalid application evidence.")
    for key in ("fixture_source", "provider", "turns"):
        require(actual[key] == expected[key], f"Replay differs in {key}.")
    exchanges = actual["exchanges"]
    require(isinstance(exchanges, list) and len(exchanges) == len(expected["exchanges"]),
            "Expected 27 replay exchanges.")
    for index, (left, right) in enumerate(zip(expected["exchanges"], exchanges), 1):
        require(exact_fields(right, left),
                f"Replay differs at exchange {index} ({left['action']}, page {left['page']}).")
    if not application_only:
        check_native_identity(candidate)
        require(fingerprint(candidate.get("native")) == replay_native,
                "Replay differs in native frames, disk or shutdown evidence.")


def compare(reference, candidate, application_only):
    check_reference(reference)
    check_header(candidate)
    require(reference["schema"] == candidate["schema"], "Mismatched comparison workloads.")
    if not application_only:
        require(candidate["target"] == "native", "A cross-target run requires --application-only.")
    if reference["schema"] == replay_schema:
        compare_replay(reference, candidate, application_only)
    else:
        check_exchanges(candidate)
        if not application_only:
            check_native(candidate)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("candidate", type=Path, nargs="?")
    parser.add_argument("--application-only", action="store_true",
                        help="check the full native reference and only the candidate application exchanges")
    args = parser.parse_args()
    if args.application_only and not args.candidate:
        parser.error("--application-only requires a candidate")
    reference = read(args.reference)
    if not args.candidate:
        check_reference(reference)
        print(f"Verified native reference {reference['schema']}.")
        return
    compare(reference, read(args.candidate), args.application_only)
    if reference["schema"] == replay_schema:
        print("Matched 27 application exchanges and two fixed turns." if args.application_only else
              "Matched 27 exchanges, two fixed turns, three pages, frames, disk and shutdown accounting.")
    else:
        print("Matched the four application exchanges." if args.application_only else
              "Matched native exchanges, navigation frames, disk and shutdown accounting.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError, IndexError) as error:
        sys.exit(f"Comparison failed: {error}")
