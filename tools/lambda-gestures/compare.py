#!/usr/bin/env python3
"""Compare SDL input with the Oculus projection in a Hivemind / Ny replay."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
from experiment import provider
from scenarios import cases, events

here = Path(__file__).resolve().parent
required = ("exercise.native", "exercise.nil", "gesture.hvb", "events.txt", "stock.txt",
            "candidate.txt", "stock-paint.txt", "candidate-paint.txt")
commands = "".join(" ".join(map(str, row[1:])) + "\n" for row in events).encode()
sizes = [(1000, 1000), (1280, 800), (1365, 769)]


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def location(name):
    require(os.environ.get(name), f"Set {name} to a local directory")
    path = Path(os.environ[name]).resolve()
    require(path.is_dir(), f"Missing directory for {name}: {path}")
    return path


def run(work, *args):
    return subprocess.check_output(args, cwd=work, timeout=120)


def rows(data):
    return [tuple(map(int, line.split())) for line in data.splitlines()]


def check_capture(work, version):
    samples = rows((work / f"{version}.txt").read_bytes())
    require(len(samples) == len(events) and
            all(len(pt) == 2 and all(0 <= k <= 1000 for k in pt) for pt in samples),
            "Invalid input capture")
    pixels = rows((work / f"{version}-paint.txt").read_bytes())
    require([r[:2] for r in pixels] == sizes and
            all(len(r) == 3 and 0 <= r[2] <= r[0] * r[1] for r in pixels),
            "Invalid paint results")
    if version == "candidate":
        require(all(r[2] == 0 for r in pixels), "A trial fill moved off the projected edge")
    return samples


def dock_sources(work):
    # The recorded coordinates and expected card IDs describe the fixed strip.
    # A measured UNIBAR dispatches actions before desktop_input sees the press.
    require(not (work / "lambda/surface/unibar_actions.ny").exists(),
            "The gesture experiment needs fixed-strip Lambda (for example fcebdb3)")
    adapter = "oculus/lambda/dock_legacy.ny"
    if (work / adapter).is_file():
        return [adapter]
    # Earlier Oculus builds used dock_hit directly.
    require("import oculus.lambda.dock_adapter" not in
            (work / "oculus/lambda/core.ny").read_text(encoding="utf-8"),
            "The selected Oculus core needs lambda/dock_legacy.ny")
    return []


def build(work, sdk):
    display = location("DISPLAY_ROOT")
    for path, name in [(location("LAMBDA_SRC"), "lambda"), (location("OCULUS_SRC"), "oculus")]:
        shutil.copytree(path, work / name)
    dock = dock_sources(work)
    require((sdk / "hive.zip").is_file(), "NIL_SDK needs the Hivemind development package")
    sys.path.insert(0, str(sdk / "hive.zip"))
    from gestures import author

    (work / "events.txt").write_bytes(commands)
    samples = []
    for version in ("stock", "candidate"):
        data = provider(display, work / version, version == "candidate", commands)
        (work / f"{version}.txt").write_bytes(data)
        painted = run(work, work / version / "run/capture", "--paint")
        (work / f"{version}-paint.txt").write_bytes(painted)
        samples.append(check_capture(work, version))
    graph = work / "gesture.hvb"
    author(*samples, graph)
    run(work, sdk / "nilassembler", "--hvb-check", graph)
    run(work, sdk / "nilassembler", "--hvb-roundtrip", graph, "-o", "copy.hvb")
    require(graph.read_bytes() == (work / "copy.hvb").read_bytes(), "Hivemind round trip changed")
    shutil.copyfile(here / "replay.ny", work / "replay.ny")
    run(work, sdk / "nilcompiler", "-q", "--no-bundle", "-I", sdk / "nilstd", "-I", ".",
        "-o", "exercise.nil", "lambda/lattice/document.ny", "lambda/lattice/operation.ny",
        "lambda/host/permission.ny", "lambda/host/surface.ny", "lambda/surface/layout.ny",
        "lambda/surface/desktop.ny", *dock, "oculus/lambda/core.ny", "gesture.hvb", "replay.ny")
    run(work, sdk / "nilassembler", "-o", "exercise.o", "exercise.nil")
    run(work, sdk / "nillinker", "-o", "exercise.native", "exercise.o")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(work, directory):
    # Leave the SDK, provider builds and external source trees in scratch space.
    directory.mkdir(mode=0o700)
    hashes = {}
    for name in (*required, "observations.tsv"):
        shutil.copy(work / name, directory / name)
        hashes[name] = digest(directory / name)
    (directory / "digests.json").write_text(json.dumps(hashes, indent=2) + "\n")


def restore(directory, work):
    # Copy only known files into a fresh directory before checking or executing.
    hashes = json.loads((directory / "digests.json").read_text())
    require(isinstance(hashes, dict), "Invalid recording manifest")
    for name in (*required, "observations.tsv"):
        src = directory / name
        require(src.is_file() and not src.is_symlink(), f"Invalid recording file {name}")
        shutil.copy(src, work / name)
        # The first snapshot format checked observations directly against replay.
        if name == "observations.tsv" and name not in hashes and "replay.ny" in hashes:
            continue
        require(digest(work / name) == hashes.get(name), f"Missing or changed digest for {name}")
    require((work / "events.txt").read_bytes() == commands, "Unexpected event stream")
    for version in ("stock", "candidate"):
        check_capture(work, version)


def proof(work, sdk, recorded):
    vm = run(work, sdk / "nilinterpreter", "exercise.nil")
    native = run(work, "./exercise.native")
    require(vm == native, "NIL VM and native output differ")
    observations = work / "observations.tsv"
    if recorded:
        require(observations.read_bytes() == vm.replace(b" ", b"\t"), "Recorded result changed")
    else:
        observations.write_bytes(vm.replace(b" ", b"\t"))
    records = vm.decode().splitlines()
    require(len(records) == len(events), "Unexpected event count")

    # Independently check results even if all three controllers regress together.
    # revision, count, selection, drag, decisions, then first card kind and rect.
    oracle = {
        0: "2,1,0,0,2,1,65,180,415,640",
        1: "2,1,0,0,2,2,540,180,380,300",
        4: "2,1,0,1,2,1,65,180,415,640",
        8: "2,1,-1,0,2,1,65,180,415,640",
        10: "2,1,0,2,2,1,65,180,415,640",
        12: "3,0,-1,0,3",
        17: "5,2,0,0,5,1,565,210,415,640",
        20: "2,1,0,2,2,2,540,180,235,230",
        22: "2,1,0,0,2,2,540,180,380,300",
        26: "3,1,0,0,3,2,540,180,290,250",
    }
    failed = 0
    print(f"{len(cases)} cases, {len(events)} events. NIL VM and native execution agree.")
    print("Event             Point       Linux        Oculus       Trial")
    for i, record in enumerate(records):
        index, original, trial, linux, oculus, candidate = record.split()
        group, _, _, _, x, y = events[i]
        require(int(index) == i and original in ("match", "drift"), f"Invalid record {i}")
        require(trial == "match" and candidate == oculus, f"Trial differs at {i}")
        require(i not in oracle or oracle[i] == oculus, f"Unexpected controller outcome at {i}")
        if original == "drift":
            failed += 1
            point = f"{x},{y}"
            print(f"{cases[group][0]:17} {point:11} {label(linux):12} {label(oculus):12} {label(candidate)}")
        else:
            require(linux == oculus, f"False match at {i}")
    print(f"Stock provider differs at {failed} of {len(events)} events. Trial differs at 0.")
    total = sum(w * h for w, h in sizes)
    stock = sum(row[2] for row in rows((work / "stock-paint.txt").read_bytes()))
    print(f"SDL fill differences across {total:,} pixels at 1:1 scale, stock {stock:,}, trial 0.")
    if recorded:
        print("Replayed saved coordinates and reported saved fill counts.")
    return failed


def label(state):
    _, count, selected, drag, _, *card = map(int, state.split(","))
    if not count:
        return "empty"
    if selected < 0:
        return "miss"
    if drag == 2:
        return "resize"
    if count > 1:
        return f"{card[1]},{card[2]}"
    if drag == 1:
        return "move"
    return {1: "Clock", 2: "Geometry", 3: "Session"}[card[0]]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--experiment", action="store_true", help="build and test a temporary provider change")
    mode.add_argument("--recorded", type=Path, help="execute a trusted local recording, including native code")
    parser.add_argument("--save", type=Path, help="save a new private recording after a live comparison")
    parser.add_argument("--strict", action="store_true", help="exit 1 if the stock controller differs")
    args = parser.parse_args()
    if args.recorded and args.save:
        parser.error("--save requires --experiment")
    os.umask(0o077)
    sdk = location("NIL_SDK")
    os.environ["PATH"] = str(sdk) + os.pathsep + os.environ["PATH"]
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        if args.recorded:
            restore(args.recorded, work)
        else:
            build(work, sdk)
        failed = proof(work, sdk, bool(args.recorded))
        if args.save:
            save(work, args.save)
    return int(args.strict and failed > 0)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, subprocess.SubprocessError, ImportError) as exc:
        sys.exit(f"Comparison failed: {exc}")
