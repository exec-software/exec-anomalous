# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT

"""Djinn targets for the Oculus windowing layer and the Eidolon codec."""

from __future__ import annotations

import difflib
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys


# Keep the standalone proofs independent of Lambda and the host display SDK.
# Insertion order is the order of the complete smoke suite.
books = {
    "hello": "hello.mat",
    "scene-smoke": "oculus/scene/smoke.mat",
    "manager-smoke": "oculus/scene/manager-smoke.mat",
    "compositor-smoke": "oculus/compositor/smoke.mat",
    "input-smoke": "oculus/input/smoke.mat",
    "appearance-smoke": "oculus/appearance/smoke.mat",
    "session-smoke": "oculus/session/smoke.mat",
    **{
        f"{name}-smoke": f"oculus/lattice/{name}-smoke.mat"
        for name in (
            "lattice",
            "arrange",
            "present",
            "stage",
            "pointing",
            "painting",
            "pane",
            "free",
            "move",
        )
    },
}
host_proofs = {
    "lambda-smoke": "smoke",
    "desks-smoke": "desks_smoke",
    "layout-smoke": "layout_record_smoke",
    "history-smoke": "history_smoke",
    "lambda-stage-smoke": "lambda_stage_smoke",
    "wiring-smoke": "wiring_smoke",
    "inspection-smoke": "inspection_smoke",
    "canvas-smoke": "canvas_smoke",
    "commands-smoke": "commands_smoke",
    "profile-smoke": "profile_smoke",
}
host_scripts = {
    "lambda-web": ("./scripts/lambda-web.sh", "run"),
    "lambda-web-smoke": ("./scripts/lambda-web.sh", "smoke"),
    "uniscreen": ("./scripts/uniscreen.sh", "run"),
    "uniscreen-smoke": ("./scripts/uniscreen.sh", "smoke"),
    "wiring": ("./scripts/uniscreen.sh", "run", "--wiring"),
    "wiring-preview-smoke": ("./scripts/uniscreen.sh", "smoke", "--wiring"),
    "canvas": ("./scripts/uniscreen.sh", "run", "--canvas"),
    "canvas-preview-smoke": ("./scripts/uniscreen.sh", "smoke", "--canvas"),
}
reference_usage = {
    "encode": "OUTPUT.eidolon FRAME.ppm [...]",
    "decode": "INPUT.eidolon OUTPUT_DIRECTORY",
    "inspect": "INPUT.eidolon",
}


def targets() -> dict[str, str]:
    """List named entry points and compile-only targets for the NIL artifacts."""
    oculus = {
        "hello": "Build and print the Oculus greeting",
        "smoke": "Check the exact Oculus greeting",
        "all-smoke": "Run every standalone Oculus proof in order",
        "check": "Run every standalone Oculus proof in order",
        "clean": "Remove generated Oculus build outputs",
    }
    for name, book in books.items():
        oculus[f"build-{name}"] = f"Compile src/{book} to build/{name}.nil"
        if name != "hello":
            oculus[name] = f"Run the Oculus {name.removesuffix('-smoke')} proof"
    for name in host_proofs:
        subject = name.removesuffix("-smoke").replace("-", " ")
        oculus[name] = f"Compare VM and native results for the {subject} host proof"
    oculus["profile-smoke"] = "Check persistent profiles in separate safe VM processes"
    for name, (_, mode, *_) in host_scripts.items():
        action = "Launch" if mode == "run" else "Test"
        oculus[name] = f"{action} the {name.removesuffix('-smoke')} Linux host"
    eidolon = {
        "check": "Run the codec suites and check Python and SDK script syntax",
        "check-ny": "Run the Ny codec and CLI suites with the selected SDK",
        "check-ny-native": "Compare LLVM JIT, AOT and native CLI results with the reference",
        "clean": "Remove Python caches under reference and tests",
        "decode": "Decode an Eidolon file into PPM frames",
        "encode": "Encode PPM frames into an Eidolon file",
        "inspect": "Inspect an Eidolon file with the reference codec",
        "ny-cli": "Compile the CLI to text and binary NIL",
        "ny-native-cli": "Build the native CLI from text NIL",
        "sdk": "Refresh the shared language runtime from NY_REPO_DIR",
        "test": "Run the Python and Ny codec suites",
        "test-reference": "Run the Python reference codec suite without an SDK",
    }
    return {
        f"{component}-{name}": description
        for component, entries in (("oculus", oculus), ("eidolon", eidolon))
        for name, description in entries.items()
    } | {
        "cleanup-smoke": "Check inventory policy, file reclamation and schedule persistence",
        "cleanup-atoma-smoke": "Exercise approved Atoma cleanup in an isolated profile",
    }


def _runtime(cwd: Path) -> dict[str, str]:
    """Prefer the installed NIL names, while accepting a legacy Ny SDK."""
    configured = os.environ.get("NY_RUNTIME_DIR", "../runtime")
    if not configured:
        raise ValueError("NY_RUNTIME_DIR must name an SDK directory")
    runtime = cwd / os.path.expanduser(configured)

    def select(key, *choices):
        if key in os.environ:
            return os.path.expanduser(os.environ[key])
        for item in choices:
            # A dangling link is an installation error. Keep its path so
            # the caller can diagnose it, even if a legacy tool exists.
            if os.path.lexists(runtime / item):
                return str(runtime / item)
        return str(runtime / choices[0])

    return {
        **{
            f"NY_{tool.upper()}": select(f"NY_{tool.upper()}", "nil" + tool, "ny" + tool)
            for tool in ("compiler", "interpreter", "assembler", "linker")
        },
        "NY_STDLIB": select("NY_STDLIB", "nilstd", "nystd"),
        "NY_RUNTIME": select(
            "NY_RUNTIME",
            "nillib/native/libnilruntime.a",
            "nillib/native/libnil.a",
            "nylib/native/libnyruntime.a",
        ),
    }


def _exec(cwd, *argv, **options):
    return subprocess.run(argv, cwd=cwd, check=True, **options)


def _standalone(cwd, name, tools):
    compile_only = name.startswith("build-")
    book = "hello" if name == "smoke" else name.removeprefix("build-")
    artifact = f"build/{book}.nil"
    (cwd / "build").mkdir(exist_ok=True)
    includes = ["-I", tools["NY_STDLIB"]]
    if book != "hello":
        includes.extend(["-I", os.environ.get("NY_SRC", "src")])
    # Always rebuild. Changes to any imported Matrix book must invalidate a proof.
    _exec(
        cwd,
        tools["NY_COMPILER"],
        "--no-bundle",
        *includes,
        "--output",
        artifact,
        "src/" + books[book],
    )
    if compile_only:
        return
    if name == "hello":
        _exec(cwd, tools["NY_INTERPRETER"], artifact)
        return

    # Interpreter status alone is insufficient. The programs also report
    # failed assertions in their output, including older lowercase messages.
    result = _exec(
        cwd, tools["NY_INTERPRETER"], artifact, stdout=subprocess.PIPE, stderr=subprocess.STDOUT
    )
    output = result.stdout.rstrip(b"\n")
    if name == "smoke":
        if output != b"Oculus: hello from the shared Anomalous runtime":
            raise ValueError(f"unexpected Oculus greeting: {output.decode(errors='replace')}")
        print("oculus hello smoke passed")
    else:
        print(output.decode(errors="replace"))
        if not output or any(word in output for word in (b"FAILED", b"failed", b"Failed")):
            raise ValueError(f"oculus: {artifact} did not pass")


def _host_sources(cwd, name):
    upstream = Path(os.environ.get("LAMBDA_DIR", "../../exec-lambda")) / "src"
    local = Path("src/oculus/lambda")
    if not (cwd / upstream / "surface/desktop.ny").is_file():
        raise ValueError("Set LAMBDA_DIR to an exec-lambda checkout with the desktop controller")
    scene = (cwd / upstream / "surface/scene.ny").read_text(encoding="utf-8")
    declaration = re.search(r"^pub struct Scene$.*?^end struct$", scene, re.M | re.S)
    storage = declaration and re.search(r"^\s*kind:\s*(vec|array)<i32>", declaration[0], re.M)
    if not storage:
        raise ValueError("Lambda Scene.kind must use vec<i32> or array<i32> storage")
    sources = [
        upstream / f"{unit}.ny"
        for unit in (
            "lattice/document",
            "lattice/operation",
            "host/permission",
            "host/surface",
            "host/catalogue",
            "surface/layout",
            "surface/scene",
            "surface/chrome",
            "surface/desktop",
            "surface/calendar",
            "surface/instruments",
            "surface/reactor",
            "surface/launcher",
            "surface/reactor_view",
        )
    ]
    for unit in (
        "surface/monitor.ny",
        "host/wiring.ny",
        "surface/peak.ny",
        "surface/unibar_actions.ny",
        "surface/unibar_glyphs.ny",
        "surface/unibar.ny",
    ):
        if (cwd / upstream / unit).is_file():
            sources.append(upstream / unit)
    dock = "catalogue" if (cwd / upstream / "surface/unibar_actions.ny").is_file() else "legacy"
    sources.extend(
        [
            local / f"scene_{storage[1]}.ny",
            local / f"dock_{dock}.ny",
            local / "core.ny",
            local / "instruments.ny",
        ]
    )
    if name != "lambda-smoke":
        # Use the same presenter selection as the interactive Linux launcher.
        peak = subprocess.check_output(
            ["./scripts/peak-adapter.sh", upstream.parent], cwd=cwd, text=True
        ).strip()
        sources.append(Path(peak))
        kit = Path(os.environ.get("DIMENSION_DIR", "../../exec-anomalous-dimension")) / "code"
        sources.extend(
            upstream / unit
            for unit in ("host/metrics.ny", "surface/access.ny", "surface/wiring_view.ny")
        )
        sources.append(kit / "anomalous.desk/open.ny")
        cleanup = Path(os.environ.get("CLEANUP_DIR", "../vessels/cleanup")) / "code/vessels"
        sources.extend([cleanup / "cleanup.ny", cleanup / "cleanup_host.ny"])
        sources.extend(
            local / f"{unit}.ny"
            for unit in (
                "glyphs",
                "unibar",
                "history",
                "stage",
                "connected",
                "inspection",
                "canvas",
                "desk_actions",
                "commands",
                "tooltip",
                "preferences",
                "uniscreen",
            )
        )
        if name in ("layout-smoke", "profile-smoke"):
            sources.append(local / "layout_record.ny")
        if name == "profile-smoke":
            sources.extend([kit / "anomalous.settings/open.ny", local / "profile.ny"])
    return [*sources, local / f"{host_proofs[name]}.ny"]


def _host_proof(cwd, name):
    sdk = Path(os.environ.get("NIL_SDK", "../.runtime/oculus-host"))
    sources = _host_sources(cwd, name)
    if not os.access(cwd / sdk / "nilcompiler", os.X_OK):
        raise ValueError("Set NIL_SDK to a host SDK supporting record arrays")
    base = name == "lambda-smoke"
    folder = Path("build") / ("lambda" if base else name)
    (cwd / folder).mkdir(parents=True, exist_ok=True)
    stem = folder / ("core" if base else "profile" if name == "profile-smoke" else "test")
    nil = stem.with_suffix(".nil")
    _exec(
        cwd,
        sdk / "nilcompiler",
        "--quiet",
        "--no-bundle",
        "-I",
        sdk / "nilstd",
        "-I",
        "src",
        "-o",
        nil,
        *sources,
    )
    if name == "profile-smoke":
        _exec(cwd, "./scripts/profile-smoke.sh", sdk / "nilinterpreter", nil)
        return
    obj, native = stem.with_suffix(".o"), stem.with_suffix(".native")
    _exec(cwd, sdk / "nilassembler", "-o", obj, nil)
    _exec(cwd, sdk / "nillinker", "-o", native, obj)

    def capture(filename, *command):
        path = cwd / folder / filename
        try:
            with path.open("wb") as output:
                _exec(cwd, *command, stdout=output)
        except subprocess.CalledProcessError:
            print(path.read_bytes().decode(errors="replace"), end="")
            raise
        return path.read_bytes()

    bounds = [] if base else ["--strict-bounds"]
    vm = capture("vm.out", sdk / "nilinterpreter", *bounds, nil)
    actual = capture("native.out", native)
    print(vm.decode(errors="replace"), end="")
    if vm != actual:
        diff = difflib.unified_diff(
            vm.decode(errors="replace").splitlines(True),
            actual.decode(errors="replace").splitlines(True),
            fromfile="vm.out",
            tofile="native.out",
        )
        sys.stderr.writelines(diff)
        raise ValueError(f"oculus: {name} VM and native output differ")
    passed = f"oculus {name.replace('-', ' ')} passed".encode()
    if passed not in vm.split(b"\n") or b"FAILED" in vm:
        raise ValueError(f"oculus: {name} did not pass")


def _oculus(cwd, name):
    if name == "clean":
        build = cwd / "build"
        if build.is_symlink():
            build.unlink()
        elif build.exists():
            shutil.rmtree(build)
    elif name in host_scripts:
        if name in ("canvas", "canvas-preview-smoke"):
            # This target belongs to the external display provider checkout.
            # Match Oculus' sibling selection, including existing local worktrees.
            display = os.environ.get("DISPLAY_ROOT")
            if not display:
                display = "../../exec-nilf-display"
                legacy = "../../exec-nil-framework-display"
                if not os.path.lexists(cwd / display) and (cwd / legacy).is_dir():
                    display = legacy
            _exec(cwd, "make", "-C", display, "build/linux-canvas.so")
        _exec(cwd, *host_scripts[name])
    elif name in host_proofs:
        _host_proof(cwd, name)
    else:
        tools = _runtime(cwd)
        if name in ("check", "all-smoke"):
            for book in books:
                _standalone(cwd, "smoke" if book == "hello" else book, tools)
        else:
            _standalone(cwd, name, tools)


def _require_sdk(cwd, tools, *, native):
    required = ["NY_COMPILER", "NY_INTERPRETER"]
    if native:
        required.extend(["NY_ASSEMBLER", "NY_LINKER"])
    for key in required:
        path = cwd / tools[key]
        if not path.is_file() or not os.access(path, os.X_OK):
            raise ValueError(f"{key} must name an executable file: {path}")
    if not (cwd / tools["NY_STDLIB"]).is_dir():
        raise ValueError(f"NY_STDLIB must name a directory: {tools['NY_STDLIB']}")


def _eidolon(cwd, name, args):
    python = os.environ.get("python") or os.environ.get("PYTHON") or sys.executable
    if name == "clean":
        for source in ("reference", "tests"):
            directory = cwd / source
            if not directory.is_symlink():
                for cache in directory.rglob("__pycache__"):
                    if cache.is_dir() and not cache.is_symlink():
                        shutil.rmtree(cache)
        return
    if name == "sdk":
        _exec(cwd, "../scripts/refresh-ny-runtime.sh")
        return
    env = dict(os.environ, PYTHONDONTWRITEBYTECODE="1")
    if name in reference_usage:
        if args:
            _exec(cwd, python, "-m", "reference.cli", name, *args, env=env)
        else:
            print(f"usage: python3 -m reference.cli {name} {reference_usage[name]}")
        return
    if name == "test-reference":
        _exec(cwd, python, "-m", "unittest", "-v", "tests.test_codec", env=env)
        return
    tools = _runtime(cwd)
    if name in ("ny-cli", "ny-native-cli"):
        _require_sdk(cwd, tools, native=name == "ny-native-cli")
        (cwd / "build/ny").mkdir(parents=True, exist_ok=True)
        prefix = "build/ny/eidolon-cli"
        for encoding in ("text", "binary"):
            binary = ["--emit-binary-nil"] if encoding == "binary" else []
            _exec(
                cwd,
                tools["NY_COMPILER"],
                "--no-stdlib",
                "--sdk-path",
                tools["NY_STDLIB"],
                "--no-bundle",
                "--quiet",
                *binary,
                "--output",
                f"{prefix}.{encoding}.nil",
                "src/cli.ny",
                "src/format.ny",
                "src/ppm.ny",
                "src/codec.ny",
                "src/limits.ny",
            )
        if name == "ny-native-cli":
            if not (cwd / tools["NY_RUNTIME"]).is_file():
                raise ValueError(f"NY_RUNTIME must name a native runtime: {tools['NY_RUNTIME']}")
            _exec(cwd, tools["NY_ASSEMBLER"], "-o", prefix + ".o", prefix + ".text.nil")
            _exec(
                cwd,
                tools["NY_LINKER"],
                "--runtime",
                tools["NY_RUNTIME"],
                "-o",
                "build/ny/eidolon",
                prefix + ".o",
            )
        return
    env.update(tools)
    if name in ("test", "check"):
        _exec(cwd, python, "-m", "unittest", "discover", "-s", "tests", "-v", env=env)
    if name in ("check-ny", "check-ny-native", "check"):
        _require_sdk(cwd, tools, native=True)
        if name == "check-ny-native":
            _exec(
                cwd,
                python,
                "-m",
                "unittest",
                "-v",
                "tests.test_ny_codec.ny_codec_tests.test_llvm_jit_matches_the_interpreted_oracle",
                "tests.test_ny_codec.ny_codec_tests.test_llvm_aot_matches_the_interpreted_oracle",
                "tests.test_ny_native_cli",
                env=env,
            )
        else:
            _exec(
                cwd,
                python,
                "-m",
                "unittest",
                "discover",
                "-s",
                "tests",
                "-p",
                "test_ny*.py",
                "-v",
                env=env,
            )
    if name == "check":
        sources = sorted(
            path.relative_to(cwd)
            for folder in ("reference", "tests")
            for path in (cwd / folder).glob("*.py")
        )
        _exec(
            cwd,
            python,
            "-m",
            "py_compile",
            *sources,
            env=dict(os.environ, PYTHONPYCACHEPREFIX="build/pycache"),
        )
        _exec(cwd, "bash", "-n", "../scripts/refresh-ny-runtime.sh")


def run(root: Path, name: str, args: list[str]) -> int:
    """Run a registered component target with paths relative to that component."""
    if name not in targets():
        print(f"Unknown component target: {name}", file=sys.stderr)
        return 2
    component, _, action = name.partition("-")
    if args and not (component == "eidolon" and action in reference_usage):
        print(f"{name} takes no arguments", file=sys.stderr)
        return 2
    try:
        if component == "cleanup":
            package = root.resolve() / "vessels" / "cleanup"
            if package.is_symlink() or not (package / "scripts/cleanup.sh").is_file():
                raise ValueError("Run git submodule update --init vessels/cleanup")
            if action == "smoke":
                _exec(package, "./scripts/cleanup.sh", "smoke")
            else:
                _exec(package, "./scripts/atoma.sh")
            return 0
        cwd = root.resolve() / component
        if cwd.is_symlink() or not cwd.is_dir():
            raise ValueError(f"Expected a component directory at {cwd}")
        if (root / ".gitmodules").is_file():
            # Each mounted component has a manifest and a version marker.
            # Oculus and Eidolon can roll to VERSION independently.
            manifest = cwd / f"djinn.anomalous-grimoire-{component}.nildata"
            markers = (cwd / "VERSION", cwd / "version")
            if (
                manifest.is_symlink()
                or not manifest.is_file()
                or not any(path.is_file() and not path.is_symlink() for path in markers)
            ):
                raise ValueError(f"Missing {component} sources. Run ./setup.sh --components")
        if component == "oculus":
            _oculus(cwd, action)
        else:
            _eidolon(cwd, action, args)
    except subprocess.CalledProcessError as error:
        if error.stdout:
            print(error.stdout.decode(errors="replace"), end="", file=sys.stderr)
        return error.returncode if error.returncode > 0 else 128 - error.returncode
    except (OSError, ValueError) as error:
        print(f"{name}: {error}", file=sys.stderr)
        return 1
    return 0
