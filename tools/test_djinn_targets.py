# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT

"""Exercise the Djinn host recipes without launching a guest or touching local builds."""

from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch


repository = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(repository / ".execute/djinn/code/scripts"))
import anomalous_components
import anomalous_targets


xtask = ("cargo", "run", "--locked", "--package", "xtask", "--")


class target_tests(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory(prefix="djinn targets ")))
        self.enterContext(redirect_stdout(StringIO()))
        self.enterContext(redirect_stderr(StringIO()))
        self.process = self.enterContext(patch.object(subprocess, "run"))

    def invoke(self, name, *args):
        return anomalous_targets.run(self.root, name, list(args))

    def commands(self):
        return [call.args[0] for call in self.process.call_args_list]

    def test_public_actions_have_an_xtask_or_a_dedicated_recipe(self):
        catalog = anomalous_targets.targets()
        self.assertTrue(all(catalog.values()))
        self.assertFalse(catalog.keys() & anomalous_components.targets().keys())
        special = {
            "archon-check",
            "crate-build",
            "crate-test",
            "frame-assets-check",
            "archon-smoke",
            "windows-x64-getkey",
            "windows-x64-getkey-image",
            "windows-x64-pair",
            "windows-x64-recover",
            "windows-x64-failover",
            "windows-x64-write-failure",
            "windows-x64-short-write",
            "windows-x64-short-continue",
            "windows-x64-pair-smoke",
            "windows-x64-recover-smoke",
            "windows-x64-failover-smoke",
            "windows-x64-write-failure-smoke",
            "windows-x64-short-write-smoke",
            "windows-x64-short-continue-smoke",
            "windows-x64-stream-smoke",
            "windows-x64-stream-relaunch-smoke",
            "windows-x64-selectable-image",
            "windows-x64-selectable-launch",
            "windows-x64-stream",
            "windows-x64-stream-relaunch",
            "windows-x64-selectable-smoke",
            "windows-x64-getkey-inspect",
            "windows-x64-getkey-launch",
            "windows-x64-getkey-wine",
            "windows-x64-getkey-smoke",
            "windows-x64-rot13",
            "windows-x64-rot13-image",
            "windows-x64-rot13-live",
            "windows-x64-rot13-live-launch",
            "windows-x64-rot13-live-smoke",
            "windows-x64-rot13-launch",
            "windows-x64-rot13-smoke",
            "windows-x64-rot13-wine",
            "windows-x64-inspect",
            "windows-x64-wine-reference",
            "windows-x64-guest-smoke",
            "android-ndk-inspect",
            "android-ndk-guest-smoke",
            "darwin-image-inspect",
            "darwin-veil-policy",
            "test",
            "check",
            "clean",
            "threshold-stream-smoke",
            "native-renderer-comparison-smoke",
            "virtualbox",
            "desktop-virtualbox",
            "workspace-virtualbox",
            "uniscreen-smoke",
            "uniscreen-render-smoke",
            "uniscreen-radeon-run",
            "uniscreen-radeon-smoke",
            "uniscreen-radeon-reference",
            "uniscreen-queue-run",
            "uniscreen-queue-smoke",
            "uniscreen-queue-reference",
            "uniscreen-sdma-prefer-run",
            "uniscreen-sdma-run",
            "uniscreen-sdma-va-run",
            "uniscreen-sdma-va-smoke",
            "uniscreen-sdma-smoke",
            "uniscreen-sdma-guest-smoke",
            "uniscreen-drawer-smoke",
            "uniscreen-tooltip-smoke",
            "uniscreen-palette-smoke",
            "uniscreen-shortcut-smoke",
            "uniscreen-card-smoke",
            "vesper-probe",
            "vesper-smoke",
            "vesper-edid-probe",
            "vesper-edid-smoke",
            "vesper-sdma-smoke",
            "vesper-sdma-probe",
            "vesper-sdma-policy-smoke",
            "vesper-sdma-memory-smoke",
            "branches",
            "pins",
        }
        self.assertTrue(special <= catalog.keys())
        source = (repository / "tools/xtask/src/main.rs").read_text()
        # The root previously exposed 169 independently named Rust actions.
        self.assertGreaterEqual(len(catalog.keys() - special), 169)
        for name in sorted(catalog.keys() - special):
            with self.subTest(name=name):
                self.process.reset_mock()
                self.assertEqual(self.invoke(name), 0)
                self.process.assert_called_once()
                (command,) = self.commands()
                self.assertEqual(command[:-1], xtask)
                self.assertIn(f'"{command[-1]}"', source)
                self.assertEqual(self.process.call_args.kwargs, {"cwd": self.root, "check": True})

    def test_direct_targets_and_aliases_use_literal_arguments(self):
        for name, verb in (
            ("image", "image"),
            ("run", "qemu"),
            ("workspace-run", "workspace-run"),
            ("network-device-smoke", "network-device-smoke"),
            ("network-idle-image", "network-idle-image"),
            ("network-idle-smoke", "network-idle-smoke"),
            ("uniscreen-image", "uniscreen-image"),
            ("uniscreen-run", "uniscreen-run"),
            ("native-setup-state-image", "build-native-setup-state"),
            ("native-renderer-replies-smoke", "smoke-native-renderer-replies"),
            ("source-mapping-execute-smoke", "source-mapping-execute-smoke"),
            ("darwin-application-image", "darwin-application-image"),
            ("darwin-application-smoke", "darwin-application-smoke"),
            ("darwin-runtime-image", "darwin-runtime-image"),
            ("darwin-runtime-smoke", "darwin-runtime-smoke"),
            ("verify-darwin-runtime-log", "verify-darwin-runtime-log"),
            ("darwin-c-image", "darwin-c-image"),
            ("darwin-dynamic-image", "darwin-dynamic-image"),
            ("darwin-startup-image", "darwin-startup-image"),
            ("darwin-c-smoke", "darwin-c-smoke"),
            ("darwin-dynamic-smoke", "darwin-dynamic-smoke"),
            ("darwin-startup-smoke", "darwin-startup-smoke"),
            ("verify-darwin-c-log", "verify-darwin-c-log"),
            ("verify-darwin-dynamic-log", "verify-darwin-dynamic-log"),
            ("verify-darwin-startup-log", "verify-darwin-startup-log"),
            ("elf-relaunch-image", "elf-relaunch-image"),
        ):
            self.process.reset_mock()
            argument = "one value; $HOME *"
            self.assertEqual(self.invoke(name, argument), 0)
            self.assertEqual(self.commands(), [(*xtask, verb, argument)])

    def test_darwin_discovery_forwards_program_input_and_log_as_separate_paths(self):
        program, log = "my program/$HOME *.macho", "guest logs/test;96M.log"
        launch = "my inputs/a;b $USER"
        for name, args in (
            ("darwin-discovery-image", ()),
            ("darwin-discovery-smoke", ()),
            ("darwin-discovery-run", (program,)),
            ("verify-darwin-discovery-log", (program, log)),
            ("darwin-process-run", (program, launch)),
            ("verify-darwin-process-log", (program, launch, log)),
        ):
            with self.subTest(name=name):
                self.process.reset_mock()
                self.assertEqual(self.invoke(name, *args), 0)
                self.assertEqual(self.commands(), [(*xtask, name, *args)])

    def test_library_recipes_use_the_root_lock_and_mounted_package(self):
        library = self.root / "crates/desktop-theme"
        library.mkdir(parents=True)
        (library / "Cargo.toml").touch()
        for action in ("build", "test"):
            self.assertEqual(self.invoke(f"crate-{action}", "desktop-theme"), 0)
            self.assertEqual(
                self.commands()[-1],
                ("cargo", action, "--locked", "--offline", "--package", "anomalous-desktop-theme"),
            )
        self.assertEqual(self.invoke("frame-assets-check"), 0)
        self.assertEqual(
            self.commands()[-1][-6:],
            (
                "--example",
                "export_assets",
                "--target",
                "x86_64-unknown-linux-gnu",
                "--",
                "--check",
            ),
        )

    def test_invalid_requests_never_launch_tools(self):
        for name, args in (
            ("unknown", []),
            ("crate-build", []),
            ("crate-test", ["missing"]),
            ("crate-test", ["../kernel"]),
            ("crate-build", ["abi", "--release"]),
            ("frame-assets-check", ["--out"]),
            ("test", ["other"]),
            ("clean", ["--all"]),
            ("archon-smoke", ["--help"]),
            ("virtualbox", ["extra"]),
            ("uniscreen-drawer-smoke", ["extra"]),
            ("vesper-edid-probe", ["extra"]),
            ("vesper-sdma-policy-smoke", ["extra"]),
            ("vesper-sdma-policy-probe", []),
            ("vesper-sdma-memory-smoke", ["extra"]),
            ("vesper-sdma-memory-probe", []),
            ("vesper-sdma-probe", ["extra"]),
            ("vesper-sdma-smoke", ["extra"]),
            ("uniscreen-sdma-prefer-run", ["extra"]),
            ("uniscreen-sdma-prefer-smoke", []),
            ("uniscreen-sdma-run", ["extra"]),
            ("uniscreen-sdma-va-run", ["extra"]),
            ("uniscreen-sdma-va-smoke", ["extra"]),
            ("uniscreen-sdma-va-reference", []),
            ("uniscreen-sdma-guest-smoke", ["extra"]),
            ("uniscreen-sdma-reference", []),
        ):
            self.assertEqual(self.invoke(name, *args), 2)
        self.process.assert_not_called()

    def test_quick_tests_are_host_only_and_explicitly_run_the_kernel_library(self):
        self.assertEqual(self.invoke("test"), 0)
        cargo = ("cargo", "test", "--locked", "--package")
        self.assertEqual(
            self.commands(),
            [
                (*cargo, "anomalous-abi"),
                (*cargo, "anomalous-elf-adapter"),
                (*cargo, "anomalous-macho-adapter", "--features", "darwin_trap"),
                (*cargo, "anomalous-macho-adapter", "--features", "darwin_link"),
                (*cargo, "anomalous-macho-adapter", "--features", "darwin_startup"),
                (*cargo, "anomalous-macho-adapter", "--features", "darwin_discovery"),
                (*cargo, "kernel", "--lib"),
                # The Darwin personality is feature-exclusive (ADR 0259): its
                # host expectations do not compile unless it is selected, so a
                # featureless kernel run is not coverage of them.
                (*cargo, "kernel", "--lib", "--features", "darwin_application_test"),
                (*cargo, "kernel", "--lib", "--features", "darwin_runtime_test"),
                (*cargo, "kernel", "--lib", "--features", "darwin_c_test"),
                (*cargo, "kernel", "--lib", "--features", "darwin_dynamic_test"),
                (*cargo, "kernel", "--lib", "--features", "darwin_startup_test"),
                (*cargo, "kernel", "--lib", "--features", "darwin_discovery_test"),
                (*cargo, "xtask"),
            ],
        )

    def test_check_preserves_feature_suites_artifacts_and_component_status(self):
        with patch.object(anomalous_components, "run", return_value=23) as components:
            self.assertEqual(self.invoke("check"), 23)
            components.assert_called_once_with(self.root, "oculus-all-smoke", [])
        commands = self.commands()
        self.assertEqual(commands[0], ("cargo", "fmt", "--all", "--", "--check"))
        self.assertEqual(commands[-1][-2:], ("-p", "test_virtualbox_proof.py"))
        self.assertTrue((self.root / "target").is_dir())
        self.assertIn(("target/workspace-mailbox-copy-tests",), commands)
        self.assertIn(("target/workspace-uniscreen-canvas-tests",), commands)
        self.assertIn(("target/workspace-uniscreen-desks-tests",), commands)
        self.assertIn(
            (
                "python3",
                "-B",
                "-m",
                "unittest",
                "discover",
                "-s",
                "scripts",
                "-p",
                "test_uniscreen_*.py",
            ),
            commands,
        )
        self.assertIn(
            (
                "cargo",
                "test",
                "--locked",
                "--package",
                "kernel",
                "--lib",
                "--features",
                "native_setup_state_test",
                "program_setup_state::tests",
            ),
            commands,
        )
        proofs = {
            args[1] for args in commands if args[0] == "python3" and args[-1] == "--self-test"
        }
        self.assertEqual(
            proofs,
            {
                str(p.relative_to(repository))
                for p in (repository / "scripts").glob("program_*_proof.py")
            },
        )
        self.assertIn((*xtask, "semantic-presentation-all-features-link"), commands)
        adapter = ("--locked", "--package", "anomalous-macho-adapter")
        for feature in ("darwin_discovery", "darwin_trap,darwin_discovery"):
            flags = ("--features", feature)
            self.assertIn(("cargo", "test", *adapter, *flags), commands)
            for target in (("--all-targets",), ("--target", "x86_64-unknown-none")):
                self.assertIn(
                    ("cargo", "clippy", *adapter, *target, *flags, "--", "-D", "warnings"),
                    commands,
                )
        for profile in ("application", "runtime", "c", "dynamic", "startup", "discovery"):
            for target in ("image", "smoke"):
                self.assertNotIn((*xtask, f"darwin-{profile}-{target}"), commands)
            for action in ("test", "clippy"):
                self.assertTrue(
                    any(
                        args[:5] == ("cargo", action, "--locked", "--package", "kernel")
                        and f"darwin_{profile}_test" in args
                        for args in commands
                    )
                )
        loader = next(i for i, args in enumerate(commands) if "anomalous-elf-loader" in args)
        self.assertLess(commands.index((*xtask, "elf-application-image")), loader)
        env = self.process.call_args_list[loader].kwargs["env"]
        self.assertEqual(
            env["ANOMALOUS_ELF_DEPLOYMENT"], str(self.root / "build/elf-application/deployment.elf")
        )
        self.assertIn(
            (
                "cargo",
                "clippy",
                "--locked",
                "--package",
                "kernel",
                "--target",
                "x86_64-unknown-none",
                "--features",
                "owned_dispatcher_test,workspace_dev",
                "--",
                "-D",
                "warnings",
            ),
            commands,
        )
        for args in commands:
            self.assertNotEqual(args[0], "make")
            if args[0] == "cargo" and args[1] != "fmt":
                self.assertEqual(args.count("--locked"), 1)
            if args[0] == "python3" and args[1].startswith("scripts/"):
                self.assertTrue((repository / args[1]).is_file(), args)

    def test_failed_prerequisite_stops_the_recipe(self):
        self.process.side_effect = subprocess.CalledProcessError(17, ["cargo"])
        with patch.object(anomalous_components, "run") as components:
            for name in ("check", "test", "workspace-virtualbox", "threshold-stream-smoke"):
                self.process.reset_mock()
                self.assertEqual(self.invoke(name), 17)
                self.process.assert_called_once()
            components.assert_not_called()

    def test_windows_proofs_only_build_the_checked_in_client(self):
        for target, mode in (
            ("windows-x64-inspect", "inspect"),
            ("windows-x64-wine-reference", "wine"),
            ("windows-x64-guest-smoke", "guest"),
        ):
            with self.subTest(target=target):
                self.process.reset_mock()
                self.assertEqual(self.invoke(target, "other.exe"), 2)
                self.process.assert_not_called()
                self.assertEqual(self.invoke(target), 0)
                self.assertEqual(self.commands(), [("tools/windows-x64/proof.sh", mode)])

    def test_selectable_image_requires_a_profile_and_preserves_literal_paths(self):
        script = "tools/windows-x64/selectable.sh"
        for action in ("image", "smoke"):
            name = f"windows-x64-selectable-{action}"
            self.process.reset_mock()
            self.assertEqual(self.invoke(name, "unused"), 2)
            self.process.assert_not_called()
            self.assertEqual(self.invoke(name), 0)
            self.assertEqual(self.commands(), [(script, action)])
        name = "windows-x64-selectable-launch"
        for profile, limit in (("getkey", 1), ("rot13", 32), ("live", 16)):
            prefix = ("one disk", profile, "a file.exe")
            for text in (" ", "X" * limit):
                self.process.reset_mock()
                self.assertEqual(self.invoke(name, *prefix, text), 0)
                self.assertEqual(self.commands(), [(script, "launch", *prefix, text)])
            for text in ("", "X" * (limit + 1), "\n", "é"):
                self.process.reset_mock()
                self.assertEqual(self.invoke(name, *prefix, text), 2)
                self.process.assert_not_called()
        for args in (
            (),
            ("dir", "getkey", "file"),
            ("dir", "bad", "file", "A"),
            ("", "rot13", "file", "A"),
            ("dir", "live", "", "A"),
            ("dir", "live", "file", "A", "extra"),
        ):
            self.process.reset_mock()
            self.assertEqual(self.invoke(name, *args), 2)
            self.process.assert_not_called()

    def test_windows_pair_checks_both_requests_before_boot(self):
        script = "tools/windows-x64/selectable.sh"
        name = "windows-x64-pair"
        self.assertEqual(self.invoke(name + "-smoke", "extra"), 2)
        self.process.assert_not_called()
        self.assertEqual(self.invoke(name + "-smoke"), 0)
        self.assertEqual(self.commands(), [(script, "pair-smoke")])
        paths = ("one disk", "GetKey x64.exe", "my filter.exe")
        for first, second in (
            (("getkey", " "), ("rot13", "x" * 32)),
            (("live", "A" * 16), ("getkey", "-")),
            (("live", "a b"), ("live", "$x *")),
        ):
            self.process.reset_mock()
            args = (*paths, *first, *second)
            self.assertEqual(self.invoke(name, *args), 0)
            self.assertEqual(self.commands(), [(script, "pair", *args)])
        good = (*paths, "getkey", "A", "rot13", "B")
        invalid = [(), good[:-1], (*good, "extra")]
        for index in range(len(good)):
            invalid.append((*good[:index], "", *good[index + 1 :]))
        for bad in (
            ("other", "A"),
            ("getkey", "AB"),
            ("rot13", "x" * 33),
            ("live", "x" * 17),
            ("rot13", "\n"),
            ("live", "é"),
        ):
            invalid.extend([(*paths, *bad, "getkey", "Z"), (*paths, "rot13", "B", *bad)])
        for args in invalid:
            self.process.reset_mock()
            self.assertEqual(self.invoke(name, *args), 2)
            self.process.assert_not_called()

    def test_windows_recovery_checks_refused_profile_and_replacement_before_boot(self):
        script = "tools/windows-x64/selectable.sh"
        name = "windows-x64-recover"
        self.assertEqual(self.invoke(name + "-smoke", "extra"), 2)
        self.process.assert_not_called()
        self.assertEqual(self.invoke(name + "-smoke"), 0)
        self.assertEqual(self.commands(), [(script, "recover-smoke")])
        paths = ("one disk", "GetKey x64.exe", "my filter.exe")
        for first, mode, text in (
            ("getkey", "rot13", "x" * 32),
            ("rot13", "getkey", " "),
            ("getkey", "live", "$x *" * 4),
        ):
            self.process.reset_mock()
            args = (*paths, first, mode, text)
            self.assertEqual(self.invoke(name, *args), 0)
            self.assertEqual(self.commands(), [(script, "recover", *args)])
        good = (*paths, "getkey", "rot13", "B")
        invalid = [(), good[:-1], (*good, "extra"), (*paths, "live", "rot13", "A")]
        for index in range(len(good)):
            invalid.append((*good[:index], "", *good[index + 1 :]))
        for mode, text in (
            ("other", "A"),
            ("getkey", "AB"),
            ("rot13", "x" * 33),
            ("live", "x" * 17),
            ("rot13", "\n"),
            ("live", "é"),
        ):
            invalid.append((*paths, "rot13", mode, text))
        for args in invalid:
            self.process.reset_mock()
            self.assertEqual(self.invoke(name, *args), 2)
            self.process.assert_not_called()

    def test_windows_failover_checks_first_write_and_second_launch_before_boot(self):
        script = "tools/windows-x64/selectable.sh"
        name = "windows-x64-failover"
        self.assertEqual(self.invoke(name + "-smoke", "extra"), 2)
        self.process.assert_not_called()
        self.assertEqual(self.invoke(name + "-smoke"), 0)
        self.assertEqual(self.commands(), [(script, "failover-smoke")])
        paths = ("one disk", "GetKey x64.exe", "my filter.exe")
        for first, mode, text in (
            ("A" * 16, "rot13", "x" * 32),
            ("rot13", "getkey", " "),
            ("Hello, ", "live", "$x *" * 4),
        ):
            self.process.reset_mock()
            args = (*paths, first, mode, text)
            self.assertEqual(self.invoke(name, *args), 0)
            self.assertEqual(self.commands(), [(script, "failover", *args)])
        good = (*paths, "getkey", "rot13", "B")
        invalid = [
            (),
            good[:-1],
            (*good, "extra"),
            (*paths, "A" * 17, "rot13", "A"),
            (*paths, "é", "getkey", "Z"),
            (*paths, "\n", "getkey", "Z"),
        ]
        for index in range(len(good)):
            invalid.append((*good[:index], "", *good[index + 1 :]))
        for mode, text in (
            ("other", "A"),
            ("getkey", "AB"),
            ("rot13", "x" * 33),
            ("live", "x" * 17),
            ("rot13", "\n"),
            ("live", "é"),
        ):
            invalid.append((*paths, "rot13", mode, text))
        for args in invalid:
            self.process.reset_mock()
            self.assertEqual(self.invoke(name, *args), 2)
            self.process.assert_not_called()

    def test_windows_write_failure_bounds_the_second_delivery_before_boot(self):
        script = "tools/windows-x64/selectable.sh"
        name = "windows-x64-write-failure"
        self.assertEqual(self.invoke(name + "-smoke", "extra"), 2)
        self.process.assert_not_called()
        self.assertEqual(self.invoke(name + "-smoke"), 0)
        self.assertEqual(self.commands(), [(script, "write-failure-smoke")])
        paths = ("one disk", "GetKey x64.exe", "my filter.exe")
        for first, reply, mode, text in (
            ("A" * 16, "x" * 16, "rot13", "x" * 32),
            ("rot13", " ", "getkey", " "),
            ("Hello, ", "--help", "live", "$x *" * 4),
        ):
            self.process.reset_mock()
            args = (*paths, first, reply, mode, text)
            self.assertEqual(self.invoke(name, *args), 0)
            self.assertEqual(self.commands(), [(script, "write-failure", *args)])
        good = (*paths, "AB", "CD", "getkey", "Z")
        invalid = [(), good[:-1], (*good, "extra")]
        for index in range(len(good)):
            invalid.append((*good[:index], "", *good[index + 1 :]))
        for first, reply in (("A", "CD"), ("A" * 17, "B"), ("\n", "A"), ("a", "é"), ("AB", "x\t")):
            invalid.append((*paths, first, reply, "getkey", "Z"))
        for mode, text in (
            ("other", "A"),
            ("getkey", "AB"),
            ("rot13", "x" * 33),
            ("live", "x" * 17),
        ):
            invalid.append((*paths, "AB", "C", mode, text))
        for args in invalid:
            self.process.reset_mock()
            self.assertEqual(self.invoke(name, *args), 2)
            self.process.assert_not_called()

    def test_windows_short_write_requires_a_positive_strict_prefix_before_boot(self):
        name = "windows-x64-short-write"
        script = "tools/windows-x64/selectable.sh"
        self.assertEqual(self.invoke(name + "-smoke", "extra"), 2)
        self.process.assert_not_called()
        self.assertEqual(self.invoke(name + "-smoke"), 0)
        self.assertEqual(self.commands(), [(script, "short-write-smoke")])
        paths = ("one disk", "GetKey x64.exe", "my filter.exe")
        for args in (
            (*paths, "AB", "CD", "1", "getkey", " "),
            (*paths, "Hello, ", "Ny!", "2", "live", "Reset"),
            (*paths, "A" * 16, " " * 16, "15", "rot13", "x" * 32),
        ):
            self.process.reset_mock()
            self.assertEqual(self.invoke(name, *args), 0)
            self.assertEqual(self.commands(), [(script, "short-write", *args)])
        good = (*paths, "AB", "CD", "1", "getkey", "Z")
        invalid = [(), good[:-1], (*good, "extra")]
        for index in range(len(good)):
            invalid.append((*good[:index], "", *good[index + 1 :]))
        for count in ("0", "2", "3", "01", "-1", "+1", " 1", "１", "9" * 5000):
            invalid.append((*paths, "AB", "CD", count, "getkey", "Z"))
        for first, reply in (("A", "CD"), ("AB", "C"), ("A" * 17, "AB"), ("AB", "x\t")):
            invalid.append((*paths, first, reply, "1", "getkey", "Z"))
        for mode, text in (("other", "A"), ("getkey", "AB"), ("live", "x" * 17)):
            invalid.append((*paths, "AB", "CD", "1", mode, text))
        for args in invalid:
            self.process.reset_mock()
            self.assertEqual(self.invoke(name, *args), 2)
            self.process.assert_not_called()

    def test_windows_stream_accepts_only_a_disk_a_filter_and_one_initial_chunk(self):
        name = "windows-x64-stream"
        script = "tools/windows-x64/selectable.sh"
        self.assertEqual(self.invoke(name + "-smoke", "extra"), 2)
        self.process.assert_not_called()
        self.assertEqual(self.invoke(name + "-smoke"), 0)
        self.assertEqual(self.commands(), [(script, "stream-smoke")])
        paths = ("one disk", "Publisher's $HOME/*.exe")
        for text in ("A", " ", "Hello, ", "--select", "A" * 16):
            self.process.reset_mock()
            self.assertEqual(self.invoke(name, *paths, text), 0)
            self.assertEqual(self.commands(), [(script, "stream", *paths, text)])
        for args in (
            (),
            paths,
            ("", paths[1], "AB"),
            (paths[0], "", "AB"),
            (*paths, ""),
            (*paths, "α"),
            (*paths, "A\n"),
            (*paths, "A" * 17),
            (*paths, "AB", "CD"),
        ):
            self.process.reset_mock()
            self.assertEqual(self.invoke(name, *args), 2)
            self.process.assert_not_called()

    def test_windows_stream_relaunch_checks_each_program_independently(self):
        name = "windows-x64-stream-relaunch"
        script = "tools/windows-x64/selectable.sh"
        self.assertEqual(self.invoke(name + "-smoke", "extra"), 2)
        self.process.assert_not_called()
        self.assertEqual(self.invoke(name + "-smoke"), 0)
        self.assertEqual(self.commands(), [(script, "stream-relaunch-smoke")])
        paths = ("one disk", "GetKey x64.exe", "Publisher's $HOME/*.exe")
        good = (*paths, "Hello, ", "getkey", "Z")
        for args in (
            good,
            (*paths, " ", "rot13", "A" * 32),
            (*paths, "x" * 16, "live", "--select"),
            (*paths, "A", "stream", "B" * 16),
            (*paths, "x" * 16, "stream", " "),
        ):
            self.process.reset_mock()
            self.assertEqual(self.invoke(name, *args), 0)
            self.assertEqual(self.commands(), [(script, "stream-relaunch", *args)])
        invalid = [(), good[:-1], (*good, "extra")]
        for index in range(len(good)):
            invalid.append((*good[:index], "", *good[index + 1 :]))
        for first in ("A" * 17, "ä", "B\t", "C\n"):
            invalid.append((*paths, first, "getkey", "Z"))
        for mode, text in (
            ("getkey", "AB"),
            ("live", "a" * 17),
            ("rot13", "x" * 33),
            ("getkey", "\r"),
            ("live", "ø"),
            ("stream", "x" * 17),
            ("stream", "A\n"),
            ("stream", "ø"),
            ("stream", ""),
        ):
            invalid.append((*paths, "A", mode, text))
        for args in invalid:
            self.process.reset_mock()
            self.assertEqual(self.invoke(name, *args), 2)
            self.process.assert_not_called()

    def test_windows_stream_as_second_program_requires_stream_relaunch(self):
        paths = ("one disk", "getkey.exe", "rot13.exe")
        for mode, first in (("recover", "rot13"), ("failover", "AB"), ("pair", "rot13")):
            with self.subTest(mode=mode):
                opening = (first, "AB") if mode == "pair" else (first,)
                self.assertEqual(
                    self.invoke(f"windows-x64-{mode}", *paths, *opening, "stream", "CD"), 2
                )
                self.process.assert_not_called()

    def test_windows_short_continue_bounds_the_next_input_by_the_commit(self):
        name = "windows-x64-short-continue"
        script = "tools/windows-x64/selectable.sh"
        self.assertEqual(self.invoke(name + "-smoke", "extra"), 2)
        self.process.assert_not_called()
        self.assertEqual(self.invoke(name + "-smoke"), 0)
        self.assertEqual(self.commands(), [(script, "short-continue-smoke")])
        paths = ("guest image", "GetKey x64.exe", "my filter.exe")
        good = (*paths, "AB", "CD", "1", "E", "getkey", "Z")
        for args in (
            good,
            (*paths, "Hello, ", "Ny!", "2", " ", "live", "Reset"),
            (*paths, "A" * 16, "B" * 16, "15", "C" * 15, "rot13", "X" * 32),
        ):
            self.process.reset_mock()
            self.assertEqual(self.invoke(name, *args), 0)
            self.assertEqual(self.commands(), [(script, "short-continue", *args)])
        invalid = [(), good[:-1], (*good, "extra")]
        for index in range(len(good)):
            invalid.append((*good[:index], "", *good[index + 1 :]))
        for count in ("0", "2", "3", "01", "-1", "+1", " 1", "１", "9" * 5000):
            invalid.append((*paths, "AB", "CD", count, "E", "getkey", "Z"))
        for text in ("EF", "ø", "\n", "\x7f", "\t", " " * 16):
            invalid.append((*paths, "AB", "CD", "1", text, "getkey", "Z"))
        for args in invalid:
            self.process.reset_mock()
            self.assertEqual(self.invoke(name, *args), 2)
            self.process.assert_not_called()

    def test_getkey_accepts_one_printable_input_and_no_executable_argument(self):
        for args in ((), ("A",), (" ",), ("~",)):
            self.process.reset_mock()
            self.assertEqual(self.invoke("windows-x64-getkey", *args), 0)
            self.assertEqual(self.commands(), [("tools/windows-x64/getkey.sh", "run", *args)])
        for args in (("other.exe",), ("",), ("ø",), ("\n",), ("A", "B")):
            self.process.reset_mock()
            self.assertEqual(self.invoke("windows-x64-getkey", *args), 2)
            self.process.assert_not_called()
        for mode in ("image", "inspect", "wine", "smoke"):
            self.process.reset_mock()
            name = f"windows-x64-getkey-{mode}"
            self.assertEqual(self.invoke(name, "A"), 2)
            self.process.assert_not_called()
            self.assertEqual(self.invoke(name), 0)
            self.assertEqual(self.commands(), [("tools/windows-x64/getkey.sh", mode)])

    def test_getkey_launch_requires_two_literal_paths_and_an_optional_printable_key(self):
        name = "windows-x64-getkey-launch"
        paths = ("guest image", "Publisher's files/$HOME *.exe")
        for args in (paths, (*paths, "A"), (*paths, " "), (*paths, "~")):
            with self.subTest(args=args):
                self.process.reset_mock()
                self.assertEqual(self.invoke(name, *args), 0)
                self.assertEqual(
                    self.commands(), [("tools/windows-x64/getkey.sh", "launch", *args)]
                )
        for args in (
            (),
            ("guest image",),
            ("", paths[1]),
            (paths[0], ""),
            (*paths, ""),
            (*paths, "AB"),
            (*paths, "ø"),
            (*paths, "\n"),
            (*paths, "\x7f"),
            (*paths, "A", "B"),
        ):
            with self.subTest(args=args):
                self.process.reset_mock()
                self.assertEqual(self.invoke(name, *args), 2)
                self.process.assert_not_called()

    def test_rot13_accepts_one_bounded_printable_text_argument(self):
        script = "tools/windows-x64/rot13.sh"
        target = "windows-x64-rot13"
        paths = ("guest image", "Publisher's files/$HOME *.exe")
        for name, mode, prefix in [(target, "run", ()), (target + "-launch", "launch", paths)]:
            for args in (
                (),
                (" ",),
                ("~",),
                ("Hello, Ny!",),
                (" 0123456789ABCD ",),
                ("Z" * 17,),
                (" " * 32,),
            ):
                with self.subTest(name=name, args=args):
                    self.process.reset_mock()
                    self.assertEqual(self.invoke(name, *prefix, *args), 0)
                    self.assertEqual(self.commands(), [(script, mode, *prefix, *args)])
            for args in (("",), ("A" * 33,), ("ø",), ("a\nb",), ("\x7f",), ("A", "B")):
                with self.subTest(name=name, args=args):
                    self.process.reset_mock()
                    self.assertEqual(self.invoke(name, *prefix, *args), 2)
                    self.process.assert_not_called()
        for args in ((), ("guest image",), ("", paths[1]), (paths[0], "")):
            self.process.reset_mock()
            self.assertEqual(self.invoke(target + "-launch", *args), 2)
            self.process.assert_not_called()
        for mode in ("image", "smoke", "wine"):
            self.process.reset_mock()
            name = f"{target}-{mode}"
            self.assertEqual(self.invoke(name, "extra"), 2)
            self.process.assert_not_called()
            self.assertEqual(self.invoke(name), 0)
            self.assertEqual(self.commands(), [(script, mode)])

    def test_rot13_live_requires_one_short_first_input(self):
        target = "windows-x64-rot13-live"
        script = "tools/windows-x64/rot13.sh"
        paths = ("path to image", "Publisher's files/ROT13.exe")
        for suffix, action, prefix in (("", "live", ()), ("-launch", "live-launch", paths)):
            for first in [" ", "Az!", "ABCDEFGHIJKLMNOP"]:
                self.process.reset_mock()
                self.assertEqual(self.invoke(target + suffix, *prefix, first), 0)
                self.assertEqual(self.commands(), [(script, action, *prefix, first)])
            for args in ((), ("",), ("A" * 17,), ("ø",), ("\n",), ("A", "B")):
                self.process.reset_mock()
                self.assertEqual(self.invoke(target + suffix, *prefix, *args), 2)
                self.process.assert_not_called()
        for args in ((), ("dir",), ("", "exe", "A"), ("dir", "", "A")):
            self.process.reset_mock()
            self.assertEqual(self.invoke(target + "-launch", *args), 2)
            self.process.assert_not_called()
        self.process.reset_mock()
        self.assertEqual(self.invoke(target + "-smoke"), 0)
        self.assertEqual(self.commands(), [(script, "live-smoke")])
        self.process.reset_mock()
        self.assertEqual(self.invoke(target + "-smoke", "A"), 2)
        self.process.assert_not_called()

    def test_guest_launch_modes_and_stream_validation(self):
        for mode in ("desktop", "workspace"):
            self.process.reset_mock()
            self.assertEqual(self.invoke(mode + "-virtualbox"), 0)
            self.assertEqual(
                self.commands(), [(*xtask, mode + "-image"), ("./scripts/run-virtualbox.sh",)]
            )
            self.assertEqual(self.process.call_args.kwargs["env"]["ANOMALOUS_VM_MODE"], mode)
        self.process.reset_mock()
        self.assertEqual(self.invoke("threshold-stream-smoke"), 0)
        self.assertEqual(
            self.commands(),
            [
                (*xtask, "image"),
                ("python3", "-B", "scripts/test_threshold_stream.py", "build/anomalous.img"),
            ],
        )

    def test_uniscreen_smoke_builds_and_checks_the_rasterizer_before_boot(self):
        self.assertEqual(self.invoke("uniscreen-smoke"), 0)
        image, compile, execute, boot = self.commands()
        self.assertEqual(image, (*xtask, "uniscreen-image"))
        self.assertEqual(compile[:4], ("rustc", "--edition", "2024", "--test"))
        self.assertEqual(execute, ("target/uniscreen-raster-tests",))
        self.assertEqual(compile[-1], execute[0])
        self.assertEqual(
            boot, ("python3", "-B", "scripts/uniscreen-smoke.py", "build/uniscreen-dev.img")
        )
        self.process.reset_mock()
        self.assertEqual(self.invoke("uniscreen-render-smoke"), 0)
        self.assertEqual(self.commands(), [compile, execute])

    def test_radeon_uses_checked_guest_and_separates_hardware_from_software(self):
        for target, mode in (("run", "run"), ("smoke", "check"), ("reference", "reference")):
            self.process.reset_mock()
            self.assertEqual(self.invoke(f"uniscreen-radeon-{target}"), 0)
            self.assertEqual(
                self.commands(),
                [(*xtask, "uniscreen-image"), ("vesper/radeon/scripts/uniscreen.sh", mode)],
            )
        self.process.reset_mock()
        self.process.side_effect = subprocess.CalledProcessError(19, "cargo")
        self.assertEqual(self.invoke("uniscreen-radeon-run"), 19)
        self.assertEqual(self.commands(), [(*xtask, "uniscreen-image")])

    def test_queue_uses_a_separate_image_and_requires_a_successful_build(self):
        for mode in (
            "queue-run",
            "queue-smoke",
            "queue-reference",
            "sdma-prefer-run",
            "sdma-run",
            "sdma-smoke",
            "sdma-va-run",
            "sdma-va-smoke",
        ):
            self.process.reset_mock()
            self.assertEqual(self.invoke(f"uniscreen-{mode}"), 0)
            self.assertEqual(
                self.commands(),
                [
                    (*xtask, "uniscreen-queue-image"),
                    ("vesper/radeon/scripts/uniscreen.sh", mode),
                ],
            )
        self.process.side_effect = subprocess.CalledProcessError(19, "cargo")
        for target in (
            "uniscreen-queue-run",
            "uniscreen-sdma-prefer-run",
            "uniscreen-sdma-run",
            "uniscreen-sdma-smoke",
            "uniscreen-sdma-va-run",
            "uniscreen-sdma-va-smoke",
        ):
            self.process.reset_mock()
            self.assertEqual(self.invoke(target), 19)
            self.assertEqual(self.commands(), [(*xtask, "uniscreen-queue-image")])

    def test_sdma_guest_checks_the_booted_image_without_a_linux_gpu_helper(self):
        self.assertEqual(self.invoke("uniscreen-sdma-guest-smoke"), 0)
        self.assertEqual(
            self.commands(),
            [
                (*xtask, "uniscreen-queue-image"),
                ("python3", "-B", "scripts/uniscreen-queue.py", "guest-check"),
            ],
        )
        self.process.reset_mock()
        self.process.side_effect = subprocess.CalledProcessError(19, "cargo")
        self.assertEqual(self.invoke("uniscreen-sdma-guest-smoke"), 19)
        self.assertEqual(self.commands(), [(*xtask, "uniscreen-queue-image")])

    def test_sdma_profile_checks_do_not_build_an_image_or_start_qemu(self):
        script = "vesper/radeon/scripts/sdma-probe.sh"
        self.assertEqual(self.invoke("vesper-sdma-probe"), 1)
        self.process.assert_not_called()
        entry = self.root / script
        entry.parent.mkdir(parents=True, exist_ok=True)
        entry.touch(mode=0o755)
        for action in ("smoke", "probe"):
            self.process.reset_mock()
            with patch.dict(os.environ, NIL_SDK="/custom sdk"):
                self.assertEqual(self.invoke(f"vesper-sdma-{action}"), 0)
            self.assertEqual(self.commands(), [(script, action)])
            self.assertEqual(self.process.call_args.kwargs["env"]["NIL_SDK"], "/custom sdk")
        self.process.reset_mock()
        self.process.side_effect = subprocess.CalledProcessError(3, "sdma-probe")
        self.assertEqual(self.invoke("vesper-sdma-probe"), 3)
        self.assertEqual(self.commands(), [(script, "probe")])

    def test_sdma_checks_use_only_the_driver_and_selected_sdk(self):
        for check, file in (("policy", "sdma-policy.sh"), ("memory", "sdma-test.sh")):
            with self.subTest(check=check):
                self.process.reset_mock()
                target = f"vesper-sdma-{check}-smoke"
                script = f"vesper/radeon/scripts/{file}"
                self.assertEqual(self.invoke(target), 1)
                self.process.assert_not_called()
                entry = self.root / script
                entry.parent.mkdir(parents=True, exist_ok=True)
                entry.touch(mode=0o755)
                with patch.dict(os.environ, NIL_SDK="/custom sdk"):
                    self.assertEqual(self.invoke(target), 0)
                self.assertEqual(self.commands(), [(script, "smoke")])
                self.assertEqual(self.process.call_args.kwargs["env"]["NIL_SDK"], "/custom sdk")

    def test_guest_proofs_use_strict_vm_and_clean_private_artifacts(self):
        sdk = "/sdk with spaces"
        for part in ("drawer", "tooltip", "palette", "shortcut", "card"):
            self.process.reset_mock()
            with patch.dict(os.environ, NIL_SDK=sdk):
                self.assertEqual(self.invoke(f"uniscreen-{part}-smoke"), 0)
            compile, vm = self.commands()
            self.assertEqual(compile[0], sdk + "/nilcompiler")
            self.assertIn("--no-stdlib", compile)
            self.assertIn(f"oculus/src/oculus/guest/{part}_smoke.ny", compile)
            self.assertIn("vessels/atoma/code/vessels/atoma.ny", compile)
            self.assertEqual(
                "oculus/src/oculus/guest/palette_smoke_text.ny" in compile,
                part in ("palette", "shortcut"),
            )
            artifact = compile[compile.index("--output") + 1]
            self.assertEqual(
                vm,
                (
                    sdk + "/nilinterpreter",
                    "--no-ai",
                    "--strict-bounds",
                    "--memory-mode=safe",
                    artifact,
                ),
            )
            self.assertFalse(Path(artifact).parent.exists())

    def test_vesper_targets_require_the_selected_driver_and_pass_the_sdk(self):
        for name, script in (
            ("vesper", "vesper/radeon/scripts/amd-display.sh"),
            ("vesper-edid", "vesper/edid/scripts/edid.sh"),
        ):
            self.process.reset_mock()
            self.assertEqual(self.invoke(name + "-smoke"), 1)
            self.process.assert_not_called()
            entry = self.root / script
            entry.parent.mkdir(parents=True)
            entry.touch(mode=0o755)
            with patch.dict(os.environ, NIL_SDK=""):
                self.assertEqual(self.invoke(name + "-smoke"), 0)
            env = self.process.call_args.kwargs["env"]
            self.assertEqual(env["NIL_SDK"], str(self.root / ".runtime/oculus-host"))
            with patch.dict(os.environ, NIL_SDK="/custom sdk"):
                self.assertEqual(self.invoke(name + "-probe"), 0)
            self.assertEqual(self.commands(), [(script, "smoke"), (script, "probe")])
            self.assertEqual(self.process.call_args.kwargs["env"]["NIL_SDK"], "/custom sdk")

    def test_renderer_comparison_uses_private_receipts_and_cleans_up_on_failure(self):
        for failure in (False, True):
            self.process.reset_mock()
            if failure:
                self.process.side_effect = [None] * 4 + [
                    subprocess.CalledProcessError(42, ["compare"])
                ]
            self.assertEqual(self.invoke("native-renderer-comparison-smoke"), 42 if failure else 0)
            build, read, verify, replay, compare = self.commands()
            self.assertEqual(build, (*xtask, "build-native-renderer-baseline"))
            self.assertNotIn("--replay", read)
            self.assertIn("--replay", replay)
            self.assertEqual(read[-1], verify[-1])
            self.assertEqual(replay[-1], compare[-1])
            self.assertNotEqual(read[-1], replay[-1])
            self.assertFalse(Path(read[-1]).parent.exists())
            for call in self.process.call_args_list[1:]:
                self.assertEqual(call.kwargs["umask"], 0o077)

    def test_clean_only_removes_generated_top_level_outputs_after_cargo_succeeds(self):
        build = self.root / "build"
        build.mkdir()
        generated = [
            build / ("image." + ext)
            for ext in ("bin", "debug", "elf", "img", "log", "o", "png", "ppm")
        ]
        (build / "subdir").mkdir()
        keep = [build / "subdir/test.img", build / ".private.log", build / "reference.txt"]
        for path in generated + keep:
            path.touch()
        self.process.side_effect = subprocess.CalledProcessError(7, ["cargo"])
        self.assertEqual(self.invoke("clean"), 7)
        self.assertTrue(all(path.exists() for path in generated))
        self.process.side_effect = None
        self.assertEqual(self.invoke("clean"), 0)
        self.assertFalse(any(path.exists() for path in generated))
        self.assertTrue(all(path.exists() for path in keep))

    def test_external_matrix_checks_stay_in_the_pinned_submodule(self):
        for action in ("check", "smoke"):
            self.process.reset_mock()
            self.assertEqual(self.invoke("archon-" + action), 0)
            self.assertEqual(self.commands(), [("make", "-C", "grimoire/matrix", action)])


if __name__ == "__main__":
    unittest.main()
