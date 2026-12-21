#!/usr/bin/env python3
"""Compare conversation self-test records without comparing emulator speed.

By default require the same native task, storage and display observations.
Use --application-only to check just the four ordered application exchanges
against the native reference when testing another execution path.
"""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

from preview_native_antimatter import packages, require, sample


def read(path):
    data = json.loads(path.read_bytes())
    require(isinstance(data, dict) and data.get("schema") == "anomalous.antimatter.conversations.v1",
            f"{path} has an unknown receipt format.")
    require(isinstance(data.get("target"), str) and data["target"], f"{path} has no target.")
    return data


def compare(reference, candidate, application_only):
    require(reference["target"] == "native", "The reference must come from the native self-test.")
    require(reference["packages"] == {name: digest for name, (_, _, digest) in packages.items()},
            "The reference uses different Matrix packages.")
    proposal = json.dumps(sample(), separators=(",", ":")).encode()
    absent = "f4c3403e97bfc331b0227f7ca01d0f163c6c5a6969ca6a48e7bbd7163b692201"
    saved = "0dcb493a7097b0c4285d9bf851ec306f97e5fd4336ed88bfb9f11f886bb3b556"
    for record in (reference, candidate):
        exchanges = record["exchanges"]
        require(isinstance(exchanges, list) and len(exchanges) == 4, "Expected four exchanges.")
        for index, stage in enumerate(("initial load", "save", "reload", "cold reopen")):
            body = proposal if index == 1 else b""
            expected = {
                "method": "conversations:save" if body else "conversations:load",
                "request_bytes": len(body), "request_sha256": sha256(body).hexdigest(),
                "reply_bytes": 1303 if index else 106, "reply_sha256": saved if index else absent,
            }
            require(exchanges[index] == expected, f"{stage} differs from the pinned workload.")
    if application_only:
        return
    require(candidate["target"] == "native", "A cross-target run requires --application-only.")
    for key in ("packages", "frames_rgb24_sha256", "native"):
        require(reference[key] == candidate[key], f"Native records differ in {key}.")
    frames = reference["frames_rgb24_sha256"]
    require(frames["initial"] == frames["up"] == frames["pgup"] == frames["reopen"]
            and len({frames["initial"], frames["down"], frames["pgdn"]}) == 3,
            "The reference does not demonstrate selection, scroll and restoration.")
    boots = reference["native"]["boots"]
    require(len(boots) == 2, "Expected a save boot and a read-only boot.")
    for boot, tasks, changes in zip(boots, (8, 2), (1, 0)):
        require(boot["program_tasks"] == tasks and boot["termination"] == "closed"
                and boot["commits"] == changes and boot["sector_flushes"] == 2 * changes
                and boot["sector_writes"] == 129 * changes and boot["authority_revoked"] is True
                and boot["resources_restored"] is True, "Unexpected native shutdown accounting.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--application-only", action="store_true",
                        help="compare request and reply bytes only, excluding native display and storage")
    args = parser.parse_args()
    compare(read(args.reference), read(args.candidate), args.application_only)
    print("Matched the four application exchanges." if args.application_only else
          "Matched native exchanges, navigation frames, disk and shutdown accounting.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError, IndexError) as error:
        sys.exit(f"Comparison failed: {error}")
