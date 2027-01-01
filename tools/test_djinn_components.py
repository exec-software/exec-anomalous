# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT

"""Offline integration checks for the Djinn component targets."""

import contextlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

root = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(root / ".execute/djinn/code/scripts"))
import anomalous_components as components


# Exercise actual argument boundaries, child exit codes, and redirected streams
# without installing an SDK or launching a desktop session.
tool = r"""#!/usr/bin/env python3
import json, os, shutil, sys
from pathlib import Path
name = Path(sys.argv[0]).name
args = sys.argv[1:]
with open(os.environ["COMMAND_LOG"], "a", encoding="utf-8") as log:
    print(json.dumps([name, *args]), file=log)
if name == os.environ.get("FAIL_TOOL"):
    print("tool failed", file=sys.stderr)
    sys.exit(17)
if name.endswith(("compiler", "assembler", "linker")):
    output = Path(args[args.index("--output" if "--output" in args else "-o") + 1])
    if name.endswith("linker"):
        shutil.copy2(__file__, output)
    else:
        output.write_text("built")
elif name.endswith("interpreter"):
    if args[-1] == "build/hello.nil":
        print(os.environ.get("GREETING", "Oculus: hello from the shared Anomalous runtime"))
    else:
        print(os.environ.get("PROOF", "ok"))
        if os.environ.get("DIAGNOSTIC"):
            print(os.environ["DIAGNOSTIC"], file=sys.stderr)
elif name.endswith(".native"):
    print(os.environ.get("NATIVE", os.environ.get("PROOF", "ok")))
"""


class component_tests(unittest.TestCase):
    def setUp(self):
        private = tempfile.TemporaryDirectory(prefix="djinn components ")
        self.addCleanup(private.cleanup)
        self.root = Path(private.name)
        self.oculus = self.root / "oculus"
        self.eidolon = self.root / "eidolon"
        self.oculus.mkdir()
        self.eidolon.mkdir()
        self.log = self.root / "commands.jsonl"
        self.sdk = self.root / "runtime"
        self.sdk.mkdir()
        env = mock.patch.dict(
            os.environ,
            {
                "PATH": os.defpath + os.pathsep + str(Path(sys.executable).parent),
                "COMMAND_LOG": str(self.log),
            },
            clear=True,
        )
        env.start()
        self.addCleanup(env.stop)

    def install(self, prefix="nil"):
        for name in ("compiler", "assembler", "linker", "interpreter"):
            path = self.sdk / (prefix + name)
            path.write_text(tool, encoding="utf-8")
            path.chmod(0o755)
        (self.sdk / (prefix + "std")).mkdir()
        archive = self.sdk / f"{prefix}lib/native/lib{prefix}runtime.a"
        archive.parent.mkdir(parents=True)
        archive.touch()

    def invoke(self, target, *args):
        self.out, self.err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(self.out), contextlib.redirect_stderr(self.err):
            return components.run(self.root, target, list(args))

    def calls(self):
        return [json.loads(line) for line in self.log.read_text().splitlines()]

    def test_component_presence_is_independent_of_version_filename(self):
        (self.root / ".gitmodules").touch()
        for component, marker in (("oculus", "VERSION"), ("eidolon", "version")):
            folder = self.root / component
            target = component + "-clean"
            with mock.patch.object(components, "_" + component) as dispatch:
                self.assertEqual(self.invoke(target), 1)
                self.assertIn("Missing " + component, self.err.getvalue())
                dispatch.assert_not_called()
                (folder / marker).write_text("v7\n")
                manifest = folder / f"djinn.anomalous-grimoire-{component}.nildata"
                manifest.write_text(f'    versionFile is "{marker}"\n')
                self.assertEqual(self.invoke(target), 0)
                dispatch.assert_called_once()

    def test_registry_and_untrusted_arguments(self):
        names = components.targets()
        self.assertEqual(len(names), 68)
        self.assertTrue(all(names.values()))
        self.assertEqual(self.invoke("oculus-../../clean"), 2)
        self.assertEqual(self.invoke("oculus-check", "; touch bad"), 2)
        self.assertFalse(self.log.exists())

    def test_component_check_requires_a_version_file_in_submodule_checkouts(self):
        (self.root / ".gitmodules").touch()
        for component, marker in (("oculus", "VERSION"), ("eidolon", "version")):
            with (
                self.subTest(component=component),
                mock.patch.object(components, f"_{component}") as run,
            ):
                self.assertEqual(self.invoke(f"{component}-check"), 1)
                self.assertIn("./setup.sh --components", self.err.getvalue())
                run.assert_not_called()
                folder = self.root / component
                manifest = folder / f"djinn.anomalous-grimoire-{component}.nildata"
                manifest.write_text(f'    versionFile is "{marker}"\n')
                self.assertEqual(self.invoke(f"{component}-check"), 1)
                run.assert_not_called()
                (folder / marker).touch()
                self.assertEqual(self.invoke(f"{component}-check"), 0, self.err.getvalue())
                run.assert_called_once()

    def test_cleanup_requires_the_pinned_vessel_and_accepts_no_profile_argument(self):
        self.assertEqual(self.invoke("cleanup-smoke"), 1)
        self.assertIn("git submodule update --init vessels/cleanup", self.err.getvalue())
        package = self.root / "vessels" / "cleanup"
        (package / "scripts").mkdir(parents=True)
        (package / "scripts/cleanup.sh").touch()
        with mock.patch.object(components, "_exec") as invoke:
            self.assertEqual(self.invoke("cleanup-smoke", "real-profile"), 2)
            self.assertEqual(self.invoke("cleanup-smoke"), 0)
            self.assertEqual(self.invoke("cleanup-atoma-smoke"), 0)
            self.assertEqual(
                invoke.call_args_list,
                [
                    mock.call(package, "./scripts/cleanup.sh", "smoke"),
                    mock.call(package, "./scripts/atoma.sh"),
                ],
            )

    def test_suite_rebuilds_every_book_and_does_not_need_host_packages(self):
        self.install()
        os.environ["NY_SRC"] = "source path; with spaces"
        self.assertEqual(self.invoke("oculus-all-smoke"), 0, self.err.getvalue())
        calls = self.calls()
        self.assertEqual(len(calls), 32)
        for index, (proof, source) in enumerate(components.books.items()):
            command, vm = calls[2 * index : 2 * index + 2]
            self.assertEqual(command[-3:], ["--output", f"build/{proof}.nil", f"src/{source}"])
            self.assertEqual(vm, ["nilinterpreter", f"build/{proof}.nil"])
            self.assertEqual(os.environ["NY_SRC"] in command, proof != "hello")
            self.assertTrue((root / "oculus/src" / source).is_file())
        self.assertEqual(self.invoke("oculus-build-scene-smoke"), 0)
        self.assertEqual(self.calls()[32:], [calls[2]])

    def test_no_empty_failed_or_unexpected_success(self):
        self.install()
        os.environ["GREETING"] = "Oculus: hello from the shared Anomalous runtime!"
        self.assertEqual(self.invoke("oculus-check"), 1)
        self.assertIn("unexpected Oculus greeting", self.err.getvalue())
        self.assertEqual(len(self.calls()), 2)
        for output in ("", "FAILED", "frame width failed", "Failed to complete"):
            with self.subTest(output=output), mock.patch.dict(os.environ, PROOF=output):
                self.assertEqual(self.invoke("oculus-scene-smoke"), 1)
                self.assertIn("build/scene-smoke.nil did not pass", self.err.getvalue())
        os.environ["DIAGNOSTIC"] = "FAILED on stderr"
        self.assertEqual(self.invoke("oculus-scene-smoke"), 1)
        self.assertIn("FAILED on stderr", self.out.getvalue())

    def test_stops_at_first_command_failure(self):
        self.install()
        os.environ["FAIL_TOOL"] = "nilinterpreter"
        self.assertEqual(self.invoke("oculus-all-smoke"), 17)
        self.assertIn("tool failed", self.err.getvalue())
        self.assertEqual(len(self.calls()), 2)

    def host(self, storage):
        self.install()
        checkout = self.root / "Lambda checkout"
        os.environ.update(
            NIL_SDK=str(self.sdk), LAMBDA_DIR=str(checkout), DIMENSION_DIR="Dimension checkout"
        )
        (self.oculus / "scripts").mkdir()
        shutil.copy2(root / "oculus/scripts/peak-adapter.sh", self.oculus / "scripts")
        surface = checkout / "src/surface"
        surface.mkdir(parents=True)
        (surface / "desktop.ny").touch()
        (surface / "monitor.ny").touch()
        (surface / "scene.ny").write_text(
            f"pub struct Scene\n    kind: {storage}<i32>\nend struct\n"
        )
        return surface

    def test_lambda_build_selects_scene_and_retains_vm_and_native_output(self):
        surface = self.host("vec")
        os.environ["PROOF"] = "oculus lambda smoke passed"
        self.assertEqual(self.invoke("oculus-lambda-smoke"), 0, self.err.getvalue())
        compile, assemble, link, vm, native = self.calls()
        self.assertIn(str(surface / "monitor.ny"), compile)
        self.assertFalse(any(unit.endswith("host/wiring.ny") for unit in compile))
        self.assertIn("src/oculus/lambda/scene_vec.ny", compile)
        self.assertEqual(assemble[-1], "build/lambda/core.nil")
        self.assertEqual(link[-1], "build/lambda/core.o")
        self.assertEqual(vm, ["nilinterpreter", "build/lambda/core.nil"])
        self.assertEqual(native, ["core.native"])
        for output in ("vm.out", "native.out"):
            self.assertEqual(
                (self.oculus / "build/lambda" / output).read_text(), "oculus lambda smoke passed\n"
            )

    def test_core_and_desks_select_one_dock_for_each_unibar_generation(self):
        surface = self.host("array")
        for adapter in ("legacy", "catalogue"):
            if adapter == "catalogue":
                for unit in ("unibar_actions.ny", "unibar_glyphs.ny", "unibar.ny"):
                    (surface / unit).touch()
            for proof in ("lambda-smoke", "desks-smoke"):
                sources = components._host_sources(self.oculus, proof)
                self.assertEqual(
                    [unit.name for unit in sources if unit.name.startswith("dock_")],
                    [f"dock_{adapter}.ny"],
                )
                for unit in ("unibar_actions.ny", "unibar_glyphs.ny", "unibar.ny"):
                    self.assertEqual(surface / unit in sources, adapter == "catalogue")

    def test_host_proofs_follow_the_selected_peak_presenter(self):
        surface = self.host("vec")
        for adapter, args in (("legacy", "x: i32"), ("staged", "x: i32,\n  staged: bool")):
            (surface / "peak.ny").write_text(f"pub fn peak_face({args}) -> Scene\n")
            sources = components._host_sources(self.oculus, "desks-smoke")
            self.assertEqual(
                [unit.name for unit in sources if unit.name.startswith("peak_")],
                [f"peak_{adapter}.ny"],
            )
            self.assertIn(Path("src/oculus/lambda/desk_actions.ny"), sources)

    def test_host_requires_matching_bytes_exact_pass_line_and_no_failures(self):
        self.host("array")
        os.environ["PROOF"] = "oculus layout smoke passed"
        os.environ["NATIVE"] = "oculus layout smoke passed\nextra line"
        self.assertEqual(self.invoke("oculus-layout-smoke"), 1)
        self.assertIn("VM and native output differ", self.err.getvalue())
        compile, _, _, vm, _ = self.calls()
        self.assertIn("src/oculus/lambda/scene_array.ny", compile)
        self.assertIn("Dimension checkout/code/anomalous.desk/open.ny", compile)
        self.assertIn("../vessels/cleanup/code/vessels/cleanup.ny", compile)
        self.assertIn("../vessels/cleanup/code/vessels/cleanup_host.ny", compile)
        self.assertIn("src/oculus/lambda/layout_record.ny", compile)
        self.assertEqual(compile[-1], "src/oculus/lambda/layout_record_smoke.ny")
        self.assertEqual(vm, ["nilinterpreter", "--strict-bounds", "build/layout-smoke/test.nil"])
        del os.environ["NATIVE"]
        for output in ("oculus layout smoke passed!", "oculus layout smoke passed\nFAILED"):
            os.environ["PROOF"] = output
            self.assertEqual(self.invoke("oculus-layout-smoke"), 1)

    def test_canvas_build_uses_the_same_provider_as_the_launcher(self):
        with tempfile.TemporaryDirectory() as directory:
            siblings = Path(directory)
            self.root = siblings / "exec-anomalous"
            self.oculus = self.root / "oculus"
            self.oculus.mkdir(parents=True)
            legacy = "exec-nil-framework-display"
            current = "exec-nilf-display"
            for name in (legacy, current):
                (siblings / name).mkdir()
                with self.subTest(name=name), mock.patch.object(components, "_exec") as invoke:
                    self.assertEqual(self.invoke("oculus-canvas-preview-smoke"), 0)
                    self.assertEqual(invoke.call_args_list[0].args[3], "../../" + name)

    def test_host_launchers_use_fixed_arguments_and_external_display_build(self):
        os.environ["DISPLAY_ROOT"] = "../display with spaces"
        with mock.patch.object(components, "_exec") as invoke:
            self.assertEqual(self.invoke("oculus-canvas-preview-smoke"), 0)
            self.assertEqual(self.invoke("oculus-wiring"), 0)
            self.assertEqual(self.invoke("oculus-lambda-web-smoke"), 0)
            self.assertEqual(
                invoke.call_args_list,
                [
                    mock.call(
                        self.oculus, "make", "-C", "../display with spaces", "build/linux-canvas.so"
                    ),
                    mock.call(self.oculus, "./scripts/uniscreen.sh", "smoke", "--canvas"),
                    mock.call(self.oculus, "./scripts/uniscreen.sh", "run", "--wiring"),
                    mock.call(self.oculus, "./scripts/lambda-web.sh", "smoke"),
                ],
            )
            invoke.side_effect = subprocess.CalledProcessError(9, ["make"])
            self.assertEqual(self.invoke("oculus-canvas"), 9)
            self.assertEqual(invoke.call_count, 5)

    def test_profile_uses_safe_vm_script_without_native_linking(self):
        self.host("array")
        with mock.patch.object(components, "_exec") as invoke:
            self.assertEqual(self.invoke("oculus-profile-smoke"), 0)
            compile, profile = invoke.call_args_list
            self.assertIn(Path("Dimension checkout/code/anomalous.settings/open.ny"), compile.args)
            self.assertEqual(
                profile.args,
                (
                    self.oculus,
                    "./scripts/profile-smoke.sh",
                    self.sdk / "nilinterpreter",
                    Path("build/profile-smoke/profile.nil"),
                ),
            )

    def test_eidolon_native_cli_and_both_runtime_layouts(self):
        self.install("ny")
        self.assertEqual(self.invoke("eidolon-ny-native-cli"), 0, self.err.getvalue())
        text, binary, assemble, link = self.calls()
        self.assertEqual(text[0], "nycompiler")
        self.assertIn("build/ny/eidolon-cli.text.nil", text)
        self.assertIn("--emit-binary-nil", binary)
        self.assertIn("build/ny/eidolon-cli.binary.nil", binary)
        self.assertEqual(assemble[-1], "build/ny/eidolon-cli.text.nil")
        self.assertTrue(link[2].endswith("/nylib/native/libnyruntime.a"))
        self.assertTrue((self.eidolon / "build/ny/eidolon").is_file())
        self.install()
        os.environ["NY_STDLIB"] = str(self.sdk / "nystd")
        self.assertEqual(self.invoke("eidolon-ny-cli"), 0)
        command = self.calls()[-1]
        self.assertEqual(command[0], "nilcompiler")
        self.assertIn(os.environ["NY_STDLIB"], command)
        os.environ["NY_COMPILER"] = str(self.sdk / "nycompiler")
        self.assertEqual(self.invoke("eidolon-ny-cli"), 0)
        self.assertEqual(self.calls()[-1][0], "nycompiler")

    def test_invalid_runtime_does_not_silently_run_a_different_tool(self):
        self.install("ny")
        (self.sdk / "nilcompiler").symlink_to("missing")
        self.assertEqual(self.invoke("eidolon-ny-cli"), 1)
        self.assertIn("nilcompiler", self.err.getvalue())
        os.environ["NY_RUNTIME_DIR"] = ""
        self.assertEqual(self.invoke("oculus-smoke"), 1)
        self.assertIn("NY_RUNTIME_DIR", self.err.getvalue())
        self.assertFalse(self.log.exists())

    def test_eidolon_check_calls_both_suites_and_syntax_checks(self):
        self.install()
        with mock.patch.object(components, "_exec") as invoke:
            self.assertEqual(self.invoke("eidolon-check"), 0)
            all_tests, ny, syntax, shell = invoke.call_args_list
            self.assertEqual(all_tests.args[-4:], ("discover", "-s", "tests", "-v"))
            self.assertIn("test_ny*.py", ny.args)
            self.assertEqual(ny.kwargs["env"]["PYTHONDONTWRITEBYTECODE"], "1")
            self.assertTrue(ny.kwargs["env"]["NY_ASSEMBLER"].endswith("/nilassembler"))
            self.assertEqual(syntax.kwargs["env"]["PYTHONPYCACHEPREFIX"], "build/pycache")
            self.assertEqual(shell.args[-3:], ("bash", "-n", "../scripts/refresh-ny-runtime.sh"))
            self.assertEqual(self.invoke("eidolon-check-ny-native"), 0)
            self.assertEqual(invoke.call_args.args[-1], "tests.test_ny_native_cli")
            self.assertEqual(self.invoke("eidolon-sdk"), 0)
            self.assertEqual(
                invoke.call_args.args, (self.eidolon, "../scripts/refresh-ny-runtime.sh")
            )

    def test_reference_codec_requires_no_sdk_and_preserves_path_arguments(self):
        shutil.copytree(root / "eidolon/reference", self.eidolon / "reference")
        image = self.eidolon / "sample ; picture.ppm"
        image.write_bytes(b"P6\n1 1\n255\n\x10\x20\x30")
        self.assertEqual(self.invoke("eidolon-encode"), 0)
        self.assertIn("OUTPUT.eidolon FRAME.ppm", self.out.getvalue())
        self.assertEqual(self.invoke("eidolon-encode", "test clip.eidolon", image.name), 0)
        self.assertEqual(self.invoke("eidolon-decode", "test clip.eidolon", "out frames"), 0)
        (decoded,) = (self.eidolon / "out frames").glob("*.ppm")
        self.assertEqual(decoded.read_bytes(), image.read_bytes())

    def test_clean_only_removes_the_component_outputs(self):
        (self.oculus / "build").mkdir()
        (self.eidolon / "build").mkdir()
        cache = self.eidolon / "tests/nested/__pycache__"
        cache.mkdir(parents=True)
        self.assertEqual(self.invoke("oculus-clean"), 0)
        self.assertFalse((self.oculus / "build").exists())
        self.assertTrue(cache.is_dir())
        self.assertEqual(self.invoke("eidolon-clean"), 0)
        self.assertFalse(cache.exists())
        self.assertTrue((self.eidolon / "build").is_dir())


if __name__ == "__main__":
    unittest.main()
