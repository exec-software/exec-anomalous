# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT

"""Run both shipped Djinn entry points in an isolated Anomalous project."""

import json
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile
import unittest


repository = Path(__file__).resolve().parents[1]
launcher = "djinn"
bundle = ".execute/djinn.an"
canon = "djinn.anomalous.nildata"
entries = (launcher, bundle)

# Exercise the real Matrix bundle, process bridge and Python provider.
# Only the final build tools are fixtures. No guest or compiler is required.
recorder = r"""#!/usr/bin/env python3
import json, os, sys
from pathlib import Path

tool = Path(sys.argv[0]).name
args = sys.argv[1:]
with open(os.environ["COMMAND_LOG"], "a", encoding="utf-8") as log:
    print(json.dumps(dict(tool=tool, args=args, cwd=os.getcwd(),
                          target=os.getenv("CARGO_TARGET_DIR"),
                          build=os.getenv("CARGO_BUILD_BUILD_DIR"))), file=log)
if tool == "cargo":
    if os.getenv("READ_INPUT"):
        print("received " + sys.stdin.readline().rstrip())
    print("cargo output")
    print("cargo diagnostic", file=sys.stderr)
elif tool == "nilcompiler":
    Path(args[args.index("--output") + 1]).write_text("compiled")
elif tool == "nilinterpreter":
    assert Path(args[-1]).read_text() == "compiled"
    print(os.getenv("GREETING", "Oculus: hello from the shared Anomalous runtime"))
sys.exit(int(os.getenv("TOOL_STATUS", "0")))
"""


@unittest.skipUnless(
    sys.platform == "linux" and platform.machine() == "x86_64",
    "the checked-in Djinn executable targets x86-64 Linux",
)
class djinn_cli_tests(unittest.TestCase):
    def setUp(self):
        self.temp = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        self.root = self.temp / "Anomalous workspace"
        scripts = self.root / ".execute/djinn/code/scripts"
        scripts.mkdir(parents=True)
        for path in (
            launcher,
            bundle,
            canon,
            "VERSION",
            "Cargo.toml",
            "Cargo.lock",
            "rust-toolchain.toml",
        ):
            shutil.copy2(repository / path, self.root / path)
        for script in (
            "anomalous.py",
            "anomalous_targets.py",
            "anomalous_components.py",
            "anomalous_quality.py",
        ):
            shutil.copy2(repository / ".execute/djinn/code/scripts" / script, scripts)
        for area in ("audits", "logs"):
            (self.root / ".execute/djinn-runtime" / area).mkdir(parents=True)
        tools = self.temp / "stub tools"
        tools.mkdir()
        # Keep real cargo, make, virtual machines and SDKs off the test PATH.
        (tools / "python3").symlink_to(sys.executable)
        (tools / "dirname").symlink_to(shutil.which("dirname"))
        # The security gate has independent integration tests. Here every layer
        # must run and an unsuccessful scan must prevent Cargo from starting.
        for tool in ("git", "sha256sum"):
            program = tools / tool
            program.write_text("#!/bin/sh\nexit 0\n")
            program.chmod(0o755)
        (self.root / "tools").mkdir()
        (self.root / "tools/audit_secrets.py").write_text(
            "import os, sys, pathlib\n"
            'pathlib.Path("scan-ran").touch()\n'
            'sys.exit(int(os.environ.get("SCAN_STATUS", "0")))\n'
        )
        for name in ("cargo", "nilcompiler", "nilinterpreter"):
            path = tools / name
            path.write_text(recorder, encoding="utf-8")
            path.chmod(0o755)
        self.log = self.temp / "calls.jsonl"
        self.env = {
            "PATH": str(tools),
            "HOME": str(self.temp),
            "TMPDIR": str(self.temp),
            "LANG": "C.UTF-8",
            "COMMAND_LOG": str(self.log),
            "NY_RUNTIME_DIR": str(tools),
            "CARGO_TARGET_DIR": str(self.temp / "external target"),
            "CARGO_BUILD_BUILD_DIR": str(self.temp / "external build"),
        }

    def invoke(self, entry, *args, status=0, cwd=None, data=""):
        result = subprocess.run(
            [self.root / entry, *args],
            cwd=cwd or self.root,
            env=self.env,
            text=True,
            input=data,
            capture_output=True,
            timeout=15,
        )
        self.assertEqual(
            result.returncode, status, (entry, args, result.stdout[-1000:], result.stderr[-1000:])
        )
        return result

    def calls(self):
        return [json.loads(line) for line in self.log.read_text().splitlines()]

    def test_list_and_usage_errors_do_not_start_tools(self):
        for entry in entries:
            with self.subTest(entry=entry):
                result = self.invoke(entry, "run", "--", "list")
                names = [line.split()[0] for line in result.stdout.splitlines() if line.strip()]
                self.assertEqual(names, sorted(set(names)))
                for name in ("image", "smoke", "oculus-all-smoke", "eidolon-test-reference"):
                    self.assertIn(name, names)
                unknown = self.invoke(entry, "run", "--", "unknown-target", status=2)
                self.assertIn("unknown-target", unknown.stdout + unknown.stderr)
                self.invoke(entry, "build", "unexpected", status=2)
                self.invoke(entry, "not-a-command", status=1)
        self.assertFalse(self.log.exists())

    def test_windows_guest_checks_oculus_before_building(self):
        (self.root / ".gitmodules").touch()
        (self.root / "tools/source_units.py").write_text(
            'import sys\nassert sys.argv[1:] == ["verify", "oculus"]\nsys.exit(41)\n'
        )
        for target in (
            "windows-x64-guest-smoke",
            "windows-x64-getkey",
            "windows-x64-getkey-image",
            "windows-x64-getkey-smoke",
            "windows-x64-rot13",
            "windows-x64-rot13-image",
            "windows-x64-rot13-smoke",
        ):
            self.invoke(launcher, "run", "--", target, status=41)
        self.assertFalse(self.log.exists())

    def test_uniscreen_image_requires_the_workspace_member_list(self):
        (self.root / ".gitmodules").touch()
        (self.root / "Cargo.toml").write_text("[workspace]\n")
        result = self.invoke(launcher, "run", "--", "uniscreen-image", status=1)
        self.assertIn("expected a workspace.members list in Cargo.toml", result.stderr)
        self.assertFalse(self.log.exists())

    def test_uniscreen_checks_only_the_units_used_by_each_action(self):
        (self.root / ".gitmodules").touch()
        self.env["NIL_SDK"] = self.env["NY_RUNTIME_DIR"]
        (self.root / "tools/source_units.py").write_text(
            "import os, sys\n"
            'assert sys.argv[1:] == ["verify", *os.environ["EXPECTED_UNITS"].split()]\n'
            "sys.exit(41)\n"
        )
        (self.root / "Cargo.toml").write_text(
            '[workspace]\nmembers = ["crates/abi", "kernel", "tools/xtask", "vessels/workspace-service"]\n'
        )
        self.env["EXPECTED_UNITS"] = (
            "oculus vesper/radeon vesper/edid vessels/atoma crates/abi vessels/workspace-service"
        )
        for target in (
            "uniscreen-image",
            "uniscreen-run",
            "uniscreen-smoke",
            "uniscreen-radeon-run",
            "uniscreen-radeon-smoke",
            "uniscreen-radeon-reference",
            "uniscreen-queue-run",
            "uniscreen-queue-smoke",
            "uniscreen-queue-reference",
            "uniscreen-sdma-run",
            "uniscreen-sdma-va-run",
            "uniscreen-sdma-va-smoke",
            "uniscreen-sdma-smoke",
            "uniscreen-sdma-guest-smoke",
            "uniscreen-queue-image",
        ):
            self.invoke(launcher, "run", "--", target, status=41)
        self.env["EXPECTED_UNITS"] = "vesper/radeon crates/abi vessels/workspace-service"
        self.invoke(launcher, "run", "--", "radeon-owner-smoke", status=41)
        self.env["EXPECTED_UNITS"] = "vesper/radeon"
        for part in ("sdma-policy", "sdma-memory", "rebar-policy", "resize-policy"):
            self.invoke(launcher, "run", "--", f"vesper-{part}-smoke", status=41)
        self.env["EXPECTED_UNITS"] = "oculus vessels/atoma"
        for part in ("card", "drawer", "palette", "shortcut", "tooltip"):
            self.invoke(bundle, "run", "--", f"uniscreen-{part}-smoke", status=41)
        self.env["EXPECTED_UNITS"] = "vessels/workspace-service"
        self.invoke(launcher, "run", "--", "uniscreen-render-smoke", status=41)
        self.assertFalse(self.log.exists())

        # With its one mount verified the renderer goes straight to rustc.
        (self.root / "tools/source_units.py").write_text("import sys\nsys.exit(0)\n")
        rustc = self.temp / "stub tools/rustc"
        rustc.write_text(recorder)
        rustc.chmod(0o755)
        self.env["TOOL_STATUS"] = "37"
        self.invoke(launcher, "run", "--", "uniscreen-render-smoke", status=37)
        self.assertEqual([call["tool"] for call in self.calls()], ["rustc"])

    def test_getkey_image_and_launch_forward_arguments_without_a_hosted_sdk(self):
        self.env.pop("NY_RUNTIME_DIR")
        script = self.root / "tools/windows-x64/getkey.sh"
        script.parent.mkdir()
        script.write_text(recorder)
        script.chmod(0o755)
        (self.root / ".gitmodules").touch()
        (self.root / "tools/source_units.py").write_text(
            'import sys\nassert sys.argv[1:] == ["verify", "oculus"]\n'
        )
        self.invoke(launcher, "run", "--", "windows-x64-getkey-image")
        self.assertEqual(self.calls()[-1]["args"], ["image"])

        # Launch must work without the source-unit verifier or any build.
        (self.root / "tools/source_units.py").unlink()
        paths = ["images/guest build", "files/Publisher's GetKey $HOME.exe"]
        target = "windows-x64-getkey-launch"
        for entry, args in ((launcher, paths), (bundle, [*paths, " "])):
            self.invoke(entry, "run", "--", target, *args)
            self.assertEqual(self.calls()[-1]["args"], ["launch", *args])
        self.invoke(launcher, "run", "--", target, *paths, "AB", status=2)
        self.assertEqual([call["tool"] for call in self.calls()], ["getkey.sh"] * 3)

    def test_rot13_keeps_literal_paths_and_text_without_a_hosted_sdk(self):
        self.env.pop("NY_RUNTIME_DIR")
        target = "windows-x64-rot13"
        script = self.root / "tools/windows-x64/rot13.sh"
        script.parent.mkdir()
        script.write_text(recorder)
        script.chmod(0o755)
        (self.root / ".gitmodules").touch()
        verifier = self.root / "tools/source_units.py"
        verifier.write_text('import sys\nassert sys.argv[1:] == ["verify", "oculus"]\n')
        text = " $HOME * ' ~ Ny " * 2
        self.invoke(launcher, "run", "--", target, text)
        self.assertEqual(self.calls()[-1]["args"], ["run", text])
        self.invoke(launcher, "run", "--", target, text + "!", status=2)
        first = text[:16]
        self.invoke(launcher, "run", "--", target + "-live", first)
        self.assertEqual(self.calls()[-1]["args"], ["live", first])
        self.invoke(bundle, "run", "--", target + "-live-smoke")
        self.assertEqual(self.calls()[-1]["args"], ["live-smoke"])
        verifier.unlink()
        paths = ["guest images", "Publisher's files/ROT13.exe"]
        self.invoke(bundle, "run", "--", target + "-launch", *paths, text)
        self.assertEqual(self.calls()[-1]["args"], ["launch", *paths, text])
        self.invoke(launcher, "run", "--", target + "-wine")
        self.assertEqual(self.calls()[-1]["args"], ["wine"])
        self.invoke(bundle, "run", "--", target + "-live-launch", *paths, first)
        self.assertEqual(self.calls()[-1]["args"], ["live-launch", *paths, first])
        self.assertEqual([call["tool"] for call in self.calls()], ["rot13.sh"] * 6)

    def test_audit_controls_cannot_be_disabled_in_the_manifest(self):
        path = self.root / canon
        original = path.read_text()
        for old, new in (
            ("gateBuild is true", "gateBuild is false"),
            ("enabled is true", "enabled is false"),
            ("sweepMinutes is 30", "sweepMinutes is 0"),
            ('"secrets"', '"other"'),
        ):
            path.write_text(original.replace(old, new))
            self.invoke(launcher, "build", status=2)
        self.assertFalse(self.log.exists())
        self.assertFalse((self.root / "scan-ran").exists())

    def test_matrix_and_ny_formatting_is_repeatable(self):
        for name in ("support.mat", "support.matrix", "utility.ny"):
            path = self.root / name
            path.write_text("  sample   \n")
            self.invoke(launcher, "format", name)
            self.assertEqual(path.read_text(), "  sample\n")
            self.invoke(launcher, "format", name)
            self.assertEqual(path.read_text(), "  sample\n")

    def test_preflight_blocks_public_build_and_ci_before_compiling(self):
        self.env["SCAN_STATUS"] = "31"
        for entry in entries:
            for args in (["build"], ["run", "--", "image"], ["ci"], ["scan"], ["audit"]):
                self.invoke(entry, *args, status=31)
                (self.root / "scan-ran").unlink()
        self.assertFalse(self.log.exists())

    def test_smoke_commands_reach_the_expected_xtask(self):
        actions = (
            (["build"], "image"),
            (["run"], "qemu"),
            (["run", "--", "smoke"], "smoke"),
            (["run", "--", "native-renderer-replies-smoke"], "smoke-native-renderer-replies"),
            (["run", "--", "linux-loader-entry-smoke"], "smoke-linux-loader-entry"),
        )
        for entry in entries:
            for args, action in actions:
                with self.subTest(entry=entry, args=args):
                    self.invoke(entry, *args)
                    call = self.calls()[-1]
                    self.assertEqual(call["tool"], "cargo")
                    self.assertEqual(
                        call["args"], ["run", "--locked", "--package", "xtask", "--", action]
                    )
                    self.assertEqual(call["cwd"], str(self.root))
                    self.assertEqual(call["target"], str(self.root / "target"))
                    self.assertIsNone(call["build"])
        self.assertEqual(len(self.calls()), len(entries) * len(actions))

    def test_arguments_are_literal_even_from_another_directory(self):
        nested = self.root / "sub directory"
        nested.mkdir()
        arguments = [
            "a path with spaces",
            '"quoted"',
            "*.toml",
            "$HOME",
            "λ",
            "--",
            "",
            "$(printf unexpected > expanded)",
            "a;b",
            "line one\nline two",
        ]
        for entry, cwd in ((launcher, self.temp), (bundle, nested)):
            with self.subTest(entry=entry):
                self.invoke(entry, "run", "--", "smoke", *arguments, cwd=cwd)
                call = self.calls()[-1]
                self.assertEqual(call["args"][5:], ["smoke", *arguments])
                self.assertEqual(call["cwd"], str(self.root))
                self.assertFalse((self.root / "expanded").exists())

    def test_child_status_and_launcher_streams(self):
        self.env["TOOL_STATUS"] = "37"
        direct = self.invoke(bundle, "run", "--", "smoke", status=37)
        self.assertIn("cargo diagnostic", direct.stdout + direct.stderr)
        self.env["READ_INPUT"] = "1"
        wrapped = self.invoke(launcher, "run", "--", "smoke", data="pipe input\n", status=37)
        self.assertIn("received pipe input", wrapped.stdout)
        self.assertIn("cargo output", wrapped.stdout)
        self.assertIn("cargo diagnostic", wrapped.stderr)
        self.assertNotIn("cargo diagnostic", wrapped.stdout)
        self.assertEqual(len(self.calls()), 2)

    def test_missing_or_invalid_project_cannot_start_a_build(self):
        path = self.root / canon
        valid = path.read_text(encoding="utf-8")
        path.unlink()
        self.invoke(bundle, "build", status=2)
        for marker, replacement in (
            ('"djinn.project.v1"', '"unknown.schema"'),
            ('name is "anomalous"', 'name is "other"'),
            ("tags is an array", "other is an array"),
            ('item is "rust"', 'item is "rust-extra"'),
            ('item is "freestanding"', 'item is "hosted"'),
            ('item is "matrix"', "item is 42"),
        ):
            with self.subTest(marker=marker):
                self.assertIn(marker, valid)
                path.write_text(valid.replace(marker, replacement), encoding="utf-8")
                self.invoke(launcher, "build", status=2)
        path.write_text(valid, encoding="utf-8")
        (self.root / "VERSION").write_text("unrelated-version\n", encoding="utf-8")
        self.invoke(bundle, "run", "--", "smoke", status=2)
        self.assertFalse(self.log.exists())

    def test_bundle_refuses_to_build_a_different_workspace(self):
        other = self.temp / "other project"
        shutil.copytree(self.root, other)
        result = self.invoke(bundle, "run", "--", "smoke", cwd=other, status=1)
        self.assertIn("use the bundle shipped by this project", result.stdout + result.stderr)
        self.assertFalse(self.log.exists())

    def test_linked_outputs_and_workspace_inputs_are_rejected(self):
        for name in ("target", "build", "Cargo.lock"):
            with self.subTest(name=name):
                path = self.root / name
                if name == "Cargo.lock":
                    path.rename(self.temp / name)
                    path.symlink_to(self.temp / name)
                else:
                    path.symlink_to(self.temp, target_is_directory=True)
                self.invoke(launcher, "run", "--", "smoke", status=2)
                path.unlink()
        self.assertFalse(self.log.exists())

    def test_oculus_proof_is_checked_past_the_interpreter_exit_status(self):
        (self.root / "oculus/src").mkdir(parents=True)
        shutil.copy2(repository / "oculus/src/hello.mat", self.root / "oculus/src")
        passed = self.invoke(bundle, "run", "--", "oculus-smoke")
        self.assertIn("oculus hello smoke passed", passed.stdout)
        self.env["GREETING"] = "wrong greeting"
        failed = self.invoke(launcher, "run", "--", "oculus-smoke", status=1)
        self.assertIn("unexpected Oculus greeting", failed.stderr)
        self.assertEqual(
            [call["tool"] for call in self.calls()], ["nilcompiler", "nilinterpreter"] * 2
        )


if __name__ == "__main__":
    unittest.main()
