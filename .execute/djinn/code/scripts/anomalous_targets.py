# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT

"""Anomalous targets for Djinn. All host tools run from the Cargo workspace root."""

from __future__ import annotations

import glob
import os
from pathlib import Path
import re
import shlex
import subprocess
import sys
import tempfile


def _xtask_commands() -> dict[str, str]:
    """Map the stable project target names to the commands accepted by xtask."""
    commands = {
        "image": "image",
        "run": "qemu",
        "smoke": "smoke",
        "normal-exclusion": "normal-exclusion",
        "verify-darwin-runtime-log": "verify-darwin-runtime-log",
        "verify-darwin-c-log": "verify-darwin-c-log",
        "verify-darwin-dynamic-log": "verify-darwin-dynamic-log",
        "verify-darwin-startup-log": "verify-darwin-startup-log",
        "verify-darwin-discovery-log": "verify-darwin-discovery-log",
        "darwin-process-run": "darwin-process-run",
        "verify-darwin-process-log": "verify-darwin-process-log",
        "display-demo": "display-demo",
        "supervised-renderer-demo": "supervised-renderer-demo",
        "native-renderer-replies-smoke": "smoke-native-renderer-replies",
        "native-renderer-residency-smoke": "smoke-native-renderer-residency",
    }

    def register(families, *actions):
        for family in families:
            for action in actions:
                name = f"{family}-{action}"
                commands[name] = name

    register(
        (
            "fault",
            "circle",
            "control",
            "rite",
            "scheduler",
            "supervision",
            "shell-vessel",
            "memory",
            "interrupt",
            "radeon-owner",
            "network-device",
            "input-wait",
            "display-vessel",
            "shell",
            "workspace-editor",
        ),
        "smoke",
    )
    register(
        (
            "dispatcher",
            "network-idle",
            "source-mapping-zero",
            "application-profile",
            "darwin-application",
            "darwin-runtime",
            "darwin-c",
            "darwin-dynamic",
            "darwin-startup",
            "owned-dispatcher",
            "owned-multi-region",
        ),
        "image",
        "smoke",
    )
    register(("desktop", "workspace", "darwin-discovery"), "image", "run", "smoke")
    register(("uniscreen",), "image", "run")
    register(("uniscreen-queue",), "image")
    register(
        (
            "source-mapping-write",
            "source-mapping-execute",
            "elf-application",
            "elf-relaunch",
            "native-relaunch",
            "elf-document",
            "native-document",
            "native-application",
            "ny-object",
            "ny-vessel",
            "owned-workspace",
            "owned-workspace-cpu",
        ),
        "inspect",
        "image",
        "smoke",
    )
    register(
        (
            "native-durable",
            "native-durable-failure",
            "native-repeated",
            "native-interactive",
            "mixed-workspace",
            "native-editor-workspace",
        ),
        "build",
        "smoke",
    )
    register(
        (
            "supervised-renderer",
            "semantic-surface-transport",
            "semantic-presentation",
        ),
        "inspect",
        "all-features-link",
        "smoke",
    )
    register(
        (
            "conversation-preferences",
            "conversation-preferences-freestanding",
            "sidebar-preferences",
            "sidebar-preferences-freestanding",
            "desktop-preferences",
            "desktop-preferences-freestanding",
            "setup-completion",
            "program-manifest",
        ),
        "proof",
    )

    # These xtask command families put the verb first for builds and boots.
    inspected = (
        "linux-loader-entry",
        "linux-tls",
        "shared-veil",
        "veil-application",
        "linux-application",
        "native-runtime",
        "native-setup",
        "native-setup-state",
        "native-setup-completion",
        "native-setup-bridge",
        "native-execution",
        "native-mixed",
        "native-manifest",
        "native-program",
        "native-renderer-baseline",
        "native-renderer-persistence",
        "native-renderer-conversation",
        "native-renderer-sidebar",
        "native-renderer-desktop",
        "native-renderer-preferences",
    )
    register(inspected, "inspect")
    for family in (
        *inspected,
        "android-linker",
        "linux-loader-echo",
        "linux-loader-cat",
        "owned-source",
        "owned-tls",
    ):
        commands[f"{family}-image"] = f"build-{family}"
        commands[f"{family}-smoke"] = f"smoke-{family}"
    return commands


_xtasks = _xtask_commands()
_uniscreen_radeon = {
    "uniscreen-radeon-run": "run",
    "uniscreen-radeon-smoke": "check",
    "uniscreen-radeon-reference": "reference",
}
_uniscreen_queue = {
    f"uniscreen-{mode}": mode
    for mode in (
        "queue-run",
        "queue-smoke",
        "queue-reference",
        "sdma-prefer-run",
        "sdma-run",
        "sdma-smoke",
        "sdma-va-run",
        "sdma-va-smoke",
    )
}
_uniscreen_proofs = {
    f"uniscreen-{part}-smoke": part for part in ("drawer", "tooltip", "palette", "shortcut", "card")
}
_vesper = {
    "vesper": "vesper/radeon/scripts/amd-display.sh",
    "vesper-edid": "vesper/edid/scripts/edid.sh",
    "vesper-sdma": "vesper/radeon/scripts/sdma-probe.sh",
}
# These accept only "smoke". Keep discovery, pin verification and dispatch on
# the same list so adding a fixture never creates a hardware probe.
_radeon_fixtures = {
    "vesper-sdma-policy-smoke": (
        "sdma-policy.sh",
        "Test Radeon SDMA packets and address layout without a GPU",
    ),
    "vesper-sdma-memory-smoke": (
        "sdma-test.sh",
        "Check Radeon mapping, rollback and revocation with simulated DRM",
    ),
    "vesper-rebar-policy-smoke": (
        "rebar-policy.sh",
        "Check Radeon BAR0 visibility and proposed sizes without a GPU",
    ),
    "vesper-resize-policy-smoke": (
        "resize-policy.sh",
        "Check BAR0 reassignment and recovery with a simulated PCI owner",
    ),
}
_virtualbox = {
    "virtualbox": "image",
    "desktop-virtualbox": "desktop-image",
    "workspace-virtualbox": "workspace-image",
}


def targets() -> dict[str, str]:
    """Return the named Djinn actions without invoking the toolchain."""
    descriptions = {
        "image": "Build the Threshold boot image in build/anomalous.img",
        "run": "Build and boot the kernel in QEMU",
        "smoke": "Verify a headless boot in QEMU",
        "normal-exclusion": "Verify that the normal image excludes test probes",
        "test": "Run the ABI, ELF adapter, kernel library and xtask unit tests",
        "check": "Run the full host, freestanding, proof and Oculus checks",
        "crate-build": "Build one mounted library by its directory name, e.g. abi",
        "crate-test": "Test one mounted library by its directory name, e.g. abi",
        "frame-assets-check": "Compare the versioned desktop frame references with their exporter",
        "clean": "Clean Cargo output and top-level image and capture files in build/",
        "threshold-stream-smoke": "Check sector streaming with the normal boot image",
        "threshold-aperture-smoke": "Check the inherited display extent and refusal of RAM in q35",
        "uniscreen-radeon-run": "Run the Ny guest desktop on a hosted Radeon GPU",
        "uniscreen-radeon-smoke": "Compare Radeon output with guest CPU rows on Linux",
        "uniscreen-radeon-reference": "Compare Mesa software shaders with guest CPU rows",
        "uniscreen-queue-run": "Boot Uniscreen with a shared-memory Radeon renderer",
        "uniscreen-queue-smoke": "Check QEMU scanout and recovery with Radeon",
        "uniscreen-queue-reference": "Check QEMU scanout and recovery with software Mesa",
        "uniscreen-sdma-va-run": "Boot Uniscreen with guest-translated Radeon copy packets",
        "uniscreen-sdma-va-smoke": "Verify guest GPU addresses, submission and CPU replay on Radeon",
        "uniscreen-sdma-prefer-run": "Prefer SDMA and select OpenGL on a clean profile refusal",
        "uniscreen-sdma-run": "Boot Uniscreen with Radeon SDMA readback",
        "uniscreen-sdma-guest-smoke": "Check guest SDMA commands and CPU replay in QEMU without a GPU",
        "uniscreen-sdma-smoke": "Check Radeon SDMA readback and recovery in QEMU",
        "uniscreen-render-smoke": "Run the guest rasterizer tests on the host",
        "uniscreen-smoke": "Test the renderer and exercise the Uniscreen guest in QEMU",
        **{
            name: f"Check the guest {part} in the strict VM"
            for name, part in _uniscreen_proofs.items()
        },
        "windows-x64-getkey": "Boot LTR Data GetKey in its own task with one printable ASCII key",
        "windows-x64-getkey-image": "Build the GetKey guest image without an executable",
        "windows-x64-getkey-inspect": "Check the publisher's pinned x64 GetKey executable",
        "windows-x64-getkey-launch": "Boot a built image with a separate GetKey file and optional key",
        "windows-x64-getkey-smoke": "Verify independent file delivery, GetKey input, echo and exit",
        "windows-x64-getkey-wine": "Compare GetKey on the host with Wine",
        "windows-x64-failover": "Fail a live ROT13 read after one write, retire the program and launch a fresh selection",
        "windows-x64-failover-smoke": "Check Windows application exit and relaunch after a failed read",
        "windows-x64-write-failure": "Interrupt a second ROT13 write, retire the program and launch a fresh selection",
        "windows-x64-write-failure-smoke": "Check failed Windows writes, committed byte counts and relaunch",
        "windows-x64-short-write": "Accept a prefix of the second ROT13 write and launch another program",
        "windows-x64-short-write-smoke": "Check successful partial Windows writes, EOF and relaunch",
        "windows-x64-stream": "Run ROT13 on the selectable disk and read more lines until EOF",
        "windows-x64-stream-smoke": "Check continuous ROT13 input, EOF and rejected lines",
        "windows-x64-short-continue": "Read another chunk after a partial ROT13 write and relaunch",
        "windows-x64-short-continue-smoke": "Check live input within a reduced Windows read capacity",
        "windows-x64-recover": "Reject a mismatched Windows image and run a fresh selection in the same boot",
        "windows-x64-recover-smoke": "Check Windows image rollback, successful replacement and terminal refusals",
        "windows-x64-pair": "Run two Windows applications in sequence on a single boot of the selectable disk",
        "windows-x64-pair-smoke": "Check Windows launches, retirement and refusal of invalid second requests in one boot",
        "windows-x64-selectable-image": "Build one disk for both Windows utilities without their executables",
        "windows-x64-selectable-launch": "Choose GetKey, ROT13 or live ROT13 on an existing two-profile disk",
        "windows-x64-selectable-smoke": "Run both Windows utilities on one disk and check crossed files and invalid selections",
        "windows-x64-rot13": "Boot LTR Data ROT13 with up to 32 printable ASCII characters",
        "windows-x64-rot13-live": "Read a second line after the Windows ROT13 utility writes its first result",
        "windows-x64-rot13-live-launch": "Run live ROT13 with a built image, separate executable and first input",
        "windows-x64-rot13-live-smoke": "Check the live ROT13 prompt, a second input, EOF and late refusals",
        "windows-x64-rot13-image": "Build the ROT13 guest image without an executable",
        "windows-x64-rot13-launch": "Boot a built image with a separate ROT13 file and optional text",
        "windows-x64-rot13-smoke": "Verify ROT13 file delivery, text output, EOF and exit",
        "windows-x64-rot13-wine": "Compare ROT13 on the host with Wine",
        "windows-x64-inspect": "Build and validate four Windows x64 console fixtures",
        "windows-x64-wine-reference": "Check Windows console writes and handle closure against Wine",
        "windows-x64-guest-smoke": "Trace Windows console writes and independent handle closure in Ny",
        "android-ndk-inspect": "Test the Android NDK artifact inspector",
        "verify-darwin-runtime-log": "Replay the retained Darwin runtime transcript",
        "verify-darwin-c-log": "Replay the retained Darwin C consumer transcript",
        "verify-darwin-dynamic-log": "Replay the retained dynamically linked Darwin C consumer transcript",
        "verify-darwin-startup-log": "Replay the retained Darwin library startup transcript",
        "darwin-discovery-image": "Build the Darwin guest with a two-library catalog",
        "darwin-discovery-smoke": "Verify Darwin dependency discovery and sliding at 96M and 320M",
        "darwin-process-run": "Boot Darwin PROGRAM with arguments and environment from INPUT",
        "verify-darwin-process-log": "Check PROGRAM and INPUT against the Darwin transcript in LOG",
        "darwin-discovery-run": "Boot PROGRAM with the Darwin guest library catalog in QEMU",
        "verify-darwin-discovery-log": "Check PROGRAM against the Darwin discovery transcript in LOG",
        "darwin-image-inspect": "Test the self-built Mach-O fixture and its inert plan",
        "darwin-veil-policy": "Check the Darwin veil's Ny call policy and vessel imports",
        "branches": "Report local branches holding commits that reach no remote",
        "pins": "Compare pins with published default branches (contacts remotes)",
        "android-ndk-guest-smoke": "Exercise the Android NDK client in the guest",
        "native-renderer-comparison-smoke": "Compare native renderer reader and replay receipts",
        "virtualbox": "Build the normal image and launch VirtualBox",
        "desktop-virtualbox": "Build the desktop image and launch VirtualBox",
        "workspace-virtualbox": "Build the workspace image and launch VirtualBox",
        "archon-smoke": "Run the external Matrix submodule smoke suite",
        "archon-check": "Run the external Matrix submodule checks",
    }
    actions = {
        "all-features-link": "Link the {} with every kernel feature",
        "inspect": "Inspect the {} artifacts",
        "image": "Build the {} image",
        "build": "Build the {} fixture",
        "run": "Launch the {} in QEMU",
        "smoke": "Run the {} smoke test",
        "demo": "Launch the {} demo",
        "proof": "Run the {} proof",
    }
    for name, (_, description) in _radeon_fixtures.items():
        descriptions[name] = description
    for name, script in _vesper.items():
        if name == "vesper-sdma":
            descriptions["vesper-sdma-smoke"] = (
                "Check the Radeon probe lifecycle with simulated EGL"
            )
            descriptions["vesper-sdma-probe"] = (
                "Check the active Radeon SDMA profile without submitting copies"
            )
            continue
        driver = Path(script).parts[1]
        descriptions[f"{name}-smoke"] = f"Test the Vesper {driver} driver with fixtures"
        descriptions[f"{name}-probe"] = f"Run the read-only Vesper {driver} host probe"
    for name in _xtasks:
        for action, description in actions.items():
            if name.endswith("-" + action):
                subject = name.removesuffix("-" + action).replace("-", " ")
                descriptions.setdefault(name, description.format(subject))
                break
    return descriptions


class _workspace:
    def __init__(self, root: Path):
        self.root = root.resolve()

    def command(self, *argv: str, env=None, private=False):
        # Keep the shell out of argument handling, including paths with spaces.
        print("+", shlex.join(argv), flush=True)
        options = {}
        if env:
            options["env"] = {**os.environ, **env}
        if private:
            options["umask"] = 0o077
        subprocess.run(argv, cwd=self.root, check=True, **options)

    def cargo(self, action, *args, env=None):
        self.command("cargo", action, "--locked", *args, env=env)

    def xtask(self, command, *args):
        self.cargo("run", "--package", "xtask", "--", command, *args)

    def tests(self, package, *features, library=False):
        base = ("--package", package)
        if library:
            base += ("--lib",)
        for feature in features or (None,):
            self.cargo("test", *base, *_features(feature))

    def clippy(self, *args, env=None):
        self.cargo("clippy", *args, "--", "-D", "warnings", env=env)

    def lint_host(self, package, *features):
        for feature in features or (None,):
            self.clippy("--package", package, "--all-targets", *_features(feature))

    def lint_guest(self, package, *features, env=None):
        for feature in features or (None,):
            self.clippy("--package", package, "--target", _bare, *_features(feature), env=env)


def _features(feature):
    if feature is None:
        return ()
    if feature == "all":
        return ("--all-features",)
    return ("--features", feature)


_bare = "x86_64-unknown-none"
_macho_features = (
    None,
    "darwin_trap",
    "darwin_link",
    "darwin_trap,darwin_link",
    "darwin_startup",
    "darwin_trap,darwin_startup",
    "darwin_discovery",
    "darwin_trap,darwin_discovery",
)
_renderer_features = (
    "native_renderer_desktop",
    "native_renderer_sidebar",
    "native_renderer_conversation",
    "native_renderer_persistence",
    "native_renderer_baseline",
)
_editor_features = ("native_editor_bridge", "native_editor_remote")

# Preserve fixture order. The image inspections create inputs for later checks,
# notably build/elf-application/deployment.elf for the freestanding ELF loader.
_program_proofs = (
    "execution",
    "flow",
    "scalar_flow",
    "conformance",
    "text",
    "array",
    "callable",
    "record",
    "global",
    "enum",
    "source_debug",
    "typed_scalars",
    "nested_records",
    "hygienic_locals",
    "indexed_storage",
    "boolean_control",
    "cross_book",
    "cross_language",
    "class_twins",
    "disjoint_classes",
    "choice_records",
    "binary_v5",
    "binary_v3",
    "binary_v3_execution",
    "binary_v3_integer_text",
    "binary_v3_text_bytes",
    "binary_v3_immutable_arrays",
    "binary_v3_text_array_append",
    "binary_v3_typed_record_fields",
    "binary_v3_byte_substring",
    "binary_v3_event_option",
    "binary_v3_text_from_byte",
    "binary_v3_sse_process_line",
    "binary_v3_sse_feed",
    "binary_v3_sse_batch_helpers",
    "binary_v3_accept_stream_conditions",
    "binary_v3_chat_event_arrays",
    "binary_v3_chat_packet_results",
    "binary_v3_nildata_request",
    "binary_v3_chat_json_decoder",
    "binary_v3_genuine_json_sse",
    "binary_v3_monotonic_clock",
    "typed_faults",
    "owned_memory",
    "parallel_time",
    "fault_ownership",
    "context_interop",
    "bundled_contracts",
    "bundled_stdlib_map",
    "bundled_byte_access",
    "bundled_extensions",
    "bundled_guide_constructs",
    "telemetry_relay",
    "bundled_file_time",
    "bundled_entropy",
)
_checked_xtasks = (
    "supervised-renderer-inspect",
    "supervised-renderer-all-features-link",
    "semantic-surface-transport-inspect",
    "semantic-surface-transport-all-features-link",
    "semantic-presentation-inspect",
    "semantic-presentation-all-features-link",
    "normal-exclusion",
    "workspace-image",
    "owned-workspace-cpu-inspect",
    "dispatcher-image",
    "owned-dispatcher-image",
    "application-profile-image",
    "mixed-workspace-build",
    "native-editor-workspace-build",
    "native-application-image",
    "build-native-runtime",
    "native-durable-failure-build",
    "native-repeated-build",
    "native-interactive-build",
    "build-native-document",
    "build-elf-document",
    "build-native-relaunch",
    "build-elf-relaunch",
    "elf-application-image",
    "build-linux-application",
    "build-shared-veil",
    "build-linux-tls",
    "build-linux-loader-entry",
    "build-linux-loader-echo",
    "build-linux-loader-cat",
    "source-mapping-execute-image",
    "source-mapping-write-image",
    "source-mapping-zero-image",
    "build-veil-application",
)

# A comma joins features in one build. Separate entries exercise independent
# configurations, including the cases in which multiple fixtures compete.
_loader_features = (
    "linux_tls_test",
    "linux_loader_entry_test",
    "linux_loader_echo_test",
    "linux_loader_cat_test",
    "android_linker_test",
    "linux_loader_entry_test,workspace_dev",
    "linux_loader_entry_test,linux_tls_test,shared_veil_test",
    "linux_loader_entry_test,application_profile_test",
    "linux_loader_entry_test,native_editor_workspace_test",
    "source_mapping_execute_test",
    "source_mapping_write_test",
    "source_mapping_zero_test",
    "source_mapping_execute_test,workspace_dev,linux_tls_test,"
    "shared_veil_test,application_profile_test,native_editor_workspace_test",
    "source_mapping_execute_test,fault_test",
    "linux_tls_test,workspace_dev",
    "linux_tls_test,shared_veil_test",
    "linux_tls_test,application_profile_test",
    "linux_tls_test,native_editor_workspace_test",
)
_owned_features = (
    "owned_source_test",
    "owned_source_test,workspace_dev",
    "owned_source_test,application_profile_test",
    "owned_tls_test",
    "owned_tls_test,workspace_dev",
    "owned_tls_test,application_profile_test",
    "owned_tls_test,owned_source_test",
)
_kernel_tests = (
    "radeon_owner_test",
    "circle_test",
    "control_test",
    "rite_test",
    "scheduler_test",
    "dispatcher_test",
    "native_application_test",
    "native_runtime_test",
    "native_durable_test",
    "native_durable_failure_test",
    "native_repeated_editor_test",
    "native_interactive_editor_test",
    "native_document_test",
    "elf_document_test",
    "native_relaunch_test",
    "elf_relaunch_test",
    "elf_application_test",
    "darwin_application_test",
    "darwin_runtime_test",
    "darwin_c_test",
    "darwin_dynamic_test",
    "darwin_startup_test",
    "darwin_discovery_test",
    "linux_application_test",
    *_loader_features,
    "shared_veil_test",
    "veil_application_test",
    "ny_object_test",
    "application_profile_test",
    "mixed_workspace_test",
    "native_editor_workspace_test",
    "owned_dispatcher_test",
    "owned_multi_region_test",
    *_owned_features,
    "supervision_test",
    "shell_vessel_test",
    "memory_test",
    "interrupt_test",
    "input_wait_test",
    "display_vessel_test",
    "supervised_renderer_test",
    "semantic_surface_transport_test",
    "semantic_surface_presentation_test",
    "desktop_dev",
    "workspace_dev",
    "workspace_gpu_queue",
    "owned_workspace_test",
    "owned_workspace_cpu_test",
)
_kernel_lints = (
    "radeon_owner_test",
    "desktop_dev",
    "workspace_dev",
    "workspace_gpu_queue",
    "owned_workspace_test",
    "owned_workspace_cpu_test",
    "owned_workspace_cpu_test,owned_dispatcher_test",
    "owned_workspace_test,owned_dispatcher_test",
    "dispatcher_test",
    "dispatcher_test,workspace_dev",
    "native_application_test",
    "native_application_test,workspace_dev",
    "native_runtime_test",
    "native_runtime_test,workspace_dev",
    "native_program_test",
    "native_program_test,workspace_dev",
    "native_durable_test",
    "native_durable_failure_test",
    "native_repeated_editor_test",
    "native_durable_failure_test,native_repeated_editor_test",
    "native_repeated_editor_test,native_relaunch_test",
    "native_durable_failure_test,workspace_dev",
    "native_durable_failure_test,native_relaunch_test",
    "native_durable_failure_test,elf_application_test",
    "native_durable_test,workspace_dev",
    "native_durable_test,native_relaunch_test",
    "native_durable_test,elf_application_test",
    "native_document_test",
    "native_document_test,workspace_dev",
    "elf_document_test",
    "elf_document_test,workspace_dev",
    "native_relaunch_test",
    "native_relaunch_test,workspace_dev",
    "elf_relaunch_test",
    "elf_relaunch_test,workspace_dev",
    "elf_application_test",
    "elf_application_test,workspace_dev",
    "darwin_application_test",
    "darwin_runtime_test",
    "darwin_c_test",
    "darwin_dynamic_test",
    "darwin_startup_test",
    "darwin_discovery_test",
    "linux_application_test",
    "linux_application_test,workspace_dev",
    *_loader_features,
    "shared_veil_test",
    "shared_veil_test,workspace_dev",
    "veil_application_test",
    "veil_application_test,workspace_dev",
    "ny_object_test",
    "ny_object_test,workspace_dev",
    "application_profile_test",
    "mixed_workspace_test",
    "native_editor_workspace_test",
    "mixed_workspace_test,ny_object_test",
    "application_profile_test,workspace_dev",
    "owned_dispatcher_test",
    "owned_multi_region_test",
    "owned_multi_region_test,workspace_dev",
    "owned_multi_region_test,application_profile_test",
    *_owned_features,
    "owned_dispatcher_test,workspace_dev",
)


def _quick_tests(work: _workspace):
    work.tests("anomalous-abi")
    work.tests("anomalous-elf-adapter")
    work.tests("anomalous-macho-adapter", "darwin_trap")
    work.tests("anomalous-macho-adapter", "darwin_link")
    work.tests("anomalous-macho-adapter", "darwin_startup")
    work.tests("anomalous-macho-adapter", "darwin_discovery")
    # The kernel opts out of implicit testing. --lib explicitly enables its tests.
    work.tests("kernel", library=True)
    # The Darwin personality is feature-exclusive (ADR 0259), so its host
    # expectations compile only when it is selected.
    work.tests("kernel", "darwin_application_test", library=True)
    work.tests("kernel", "darwin_runtime_test", library=True)
    work.tests("kernel", "darwin_c_test", library=True)
    work.tests("kernel", "darwin_dynamic_test", library=True)
    work.tests("kernel", "darwin_startup_test", library=True)
    work.tests("kernel", "darwin_discovery_test", library=True)
    work.tests("xtask")


def _host_tests(work: _workspace):
    work.command("cargo", "fmt", "--all", "--", "--check")
    work.command("python3", "-I", "-B", "scripts/test-threshold-aperture.py")
    work.command("python3", "scripts/native-interactive-proof-test.py")
    work.command("python3", "scripts/native-editor-workspace-proof-test.py")
    work.command(
        "python3",
        "-B",
        "-m",
        "unittest",
        "discover",
        "-s",
        "tools",
        "-p",
        "test_verify_linux_process.py",
    )
    work.tests("anomalous-abi")
    work.tests("anomalous-editor-contract", None, "remote_editor")
    work.tests("anomalous-native-runtime", None, *_renderer_features)
    work.tests("anomalous-program-manifest", "all")
    work.tests(
        "anomalous-program-executor",
        None,
        "native_renderer_persistence",
        "native_renderer_baseline",
    )
    work.tests("anomalous-program-flow", None, "host_conformance")
    work.tests("anomalous-program-executor", "host_conformance")
    for proof in _program_proofs:
        work.command("python3", f"scripts/program_{proof}_proof.py", "--self-test")
    work.tests("anomalous-document-protocol", None, "remote_workspace")
    work.tests("anomalous-elf-adapter", None, "linux_image", "android_image")
    work.tests("anomalous-macho-adapter", *_macho_features)
    work.tests(
        "anomalous-veil-protocol",
        None,
        "linux-policy",
        "linux-tls-policy",
        "linux-loader-policy",
        "read-only-files",
        "source-read",
        "linux-loader-policy,read-only-files,source-mapping",
    )
    work.tests("anomalous-desktop-renderer", None, "scene_conformance", "transport")
    for package in ("scene", "service", "recovery", "theme"):
        work.tests(f"anomalous-desktop-{package}")
    work.cargo(
        "run",
        "--package",
        "anomalous-desktop-theme",
        "--example",
        "export_assets",
        "--target",
        "x86_64-unknown-linux-gnu",
        "--",
        "--check",
    )
    work.tests("anomalous-desktop-workspace", None, *_editor_features)
    work.tests("anomalous-window-surface")
    work.tests("anomalous-desktop-compositor", None, *_editor_features)
    work.cargo(
        "check",
        "--package",
        "anomalous-desktop-workspace",
        "--package",
        "anomalous-desktop-compositor",
        "--features",
        "anomalous-desktop-workspace/native_editor_bridge",
    )
    work.tests("anomalous-workspace-service", None, "native_remote", library=True)
    (work.root / "target").mkdir(exist_ok=True)
    for source in ("mailbox_copy", "uniscreen_canvas", "uniscreen_desks"):
        binary = f"target/workspace-{source.replace('_', '-')}-tests"
        work.command(
            "rustc",
            "--edition",
            "2024",
            "--test",
            "-D",
            "warnings",
            f"vessels/workspace-service/src/{source}.rs",
            "-o",
            binary,
        )
        work.command(binary)
    work.tests("anomalous-desktop-transport", None, "service_adapter")
    work.tests("anomalous-session")
    work.tests("anomalous-session-router")
    work.tests("kernel", None, *_kernel_tests, library=True)
    work.cargo(
        "test",
        "--package",
        "kernel",
        "--lib",
        "--features",
        "native_setup_state_test",
        "program_setup_state::tests",
    )
    work.tests(
        "kernel", *(f"{feature}_test" for feature in _renderer_features), "all", library=True
    )
    work.tests("xtask")


def _lint(work: _workspace):
    work.lint_host("anomalous-abi")
    work.lint_host("anomalous-editor-contract", None, "remote_editor")
    work.lint_guest("anomalous-editor-contract", "remote_editor")
    work.lint_host("anomalous-native-runtime")
    for feature in _renderer_features:
        work.clippy("--package", "anomalous-native-runtime", "--features", feature, "--all-targets")
    work.lint_host("anomalous-program-manifest", "all")
    work.lint_host("anomalous-program-flow", None, "host_conformance")
    work.lint_guest("anomalous-program-flow")
    work.lint_host("anomalous-program-executor", None, "host_conformance")
    work.lint_guest("anomalous-program-executor", None, "native_setup_completion")
    work.lint_guest("anomalous-program-manifest")
    work.lint_host("anomalous-document-protocol", None, "remote_workspace")
    for feature in (None, "linux_image", "android_image"):
        work.lint_host("anomalous-elf-adapter", feature)
        work.lint_guest("anomalous-elf-adapter", feature)
    for feature in _macho_features:
        work.lint_host("anomalous-macho-adapter", feature)
        work.lint_guest("anomalous-macho-adapter", feature)

    deployment = work.root / "build/elf-application/deployment.elf"
    work.lint_guest("anomalous-elf-loader", env={"ANOMALOUS_ELF_DEPLOYMENT": str(deployment)})
    for package in (
        "native-client",
        "native-runtime-client",
        "native-program-client",
        "native-manifest-loader",
    ):
        work.lint_guest(f"anomalous-{package}")
    for feature in (
        "native_execution",
        "native_setup",
        "native_setup_state",
        "native_setup_completion",
        "native_setup_bridge",
    ):
        work.lint_guest("anomalous-native-manifest-loader", feature)
        work.lint_guest("kernel", f"{feature}_test")
    work.lint_guest(
        "anomalous-native-manifest-loader", "native_renderer_preferences", *_renderer_features
    )
    for area, probe in (
        ("desktop", "probe"),
        ("sidebar", "sidebar-probe"),
        ("conversation", "conversation-probe"),
    ):
        work.lint_guest("anomalous-program-flow", f"native_{area}_preferences")
        work.lint_guest("anomalous-program-executor", f"native_{area}_preferences")
        if area == "conversation":
            work.lint_guest(
                "anomalous-program-executor",
                "native_renderer_persistence",
                "native_renderer_baseline",
            )
        work.lint_guest("desktop-preferences-probe", probe)
    work.lint_guest("desktop-preferences-probe", "conversation-shared-probe")
    work.lint_guest(
        "kernel",
        "native_renderer_preferences_test",
        *(f"{feature}_test" for feature in _renderer_features),
    )
    work.lint_guest("anomalous-native-document-client")
    work.lint_guest("anomalous-native-relaunch-client")
    work.lint_guest(
        "anomalous-native-durable-client",
        None,
        "failure_proof",
        "repeated_proof",
        "interactive_proof",
        "remote_workspace_proof",
    )
    build_std = ("-Zbuild-std=core,compiler_builtins", "-Zbuild-std-features=compiler-builtins-mem")
    work.clippy(
        *build_std,
        "--package",
        "kernel",
        "--features",
        "native_interactive_editor_test",
        "--target",
        _bare,
    )
    work.lint_guest("anomalous-native-durable-client", "all")
    work.lint_guest("anomalous-linux-client")
    work.lint_guest(
        "anomalous-linux-veil",
        None,
        "tls",
        "loader-entry",
        "loader-echo",
        "loader-cat",
        "android-linker",
    )
    work.lint_guest("anomalous-linux-client", "tls")
    work.lint_host("anomalous-veil-protocol", "all")
    work.lint_guest(
        "anomalous-veil-protocol",
        "linux-policy",
        "linux-tls-policy",
        "read-only-files",
        "source-read",
    )
    work.lint_host("anomalous-desktop-theme")
    work.lint_guest("anomalous-desktop-theme")
    for package in (
        "anomalous-desktop-workspace",
        "anomalous-window-surface",
        "anomalous-desktop-compositor",
    ):
        work.lint_host(package)
        if package == "anomalous-window-surface":
            work.lint_guest(package)
            continue
        for feature in _editor_features:
            work.lint_host(package, feature)
            work.lint_guest(package, feature)
    work.clippy("--package", "anomalous-workspace-service", "--lib")
    work.clippy("--package", "anomalous-workspace-service", "--lib", "--features", "native_remote")
    work.lint_guest("anomalous-desktop-workspace")
    work.lint_guest("anomalous-desktop-compositor")
    for feature in (None, "owned_cpu_probe", "native_remote"):
        work.clippy(
            "-Zjson-target-spec",
            *build_std,
            "--release",
            "--package",
            "anomalous-workspace-service",
            "--target",
            "targets/x86_64-anomalous-workspace.json",
            "--no-default-features",
            *_features(feature),
        )
    work.lint_host("anomalous-desktop-renderer", "all")
    work.lint_host("anomalous-desktop-scene")
    work.lint_host("anomalous-desktop-service")
    work.lint_host("anomalous-desktop-recovery")
    work.lint_guest("anomalous-desktop-recovery")
    work.lint_host("anomalous-desktop-transport", "all")
    work.lint_host("anomalous-session")
    work.lint_host("anomalous-session-router")
    work.clippy(*build_std, "--package", "kernel", "--all-features", "--target", _bare)
    for vessel in (
        "semantic-surface-source",
        "semantic-surface-consumer",
        "semantic-surface-renderer",
        "supervised-renderer",
    ):
        spec = "renderer" if vessel == "supervised-renderer" else "semantic-surface"
        work.clippy(
            "-Zjson-target-spec",
            *build_std,
            "--release",
            "--package",
            f"anomalous-{vessel}",
            "--target",
            f"targets/x86_64-anomalous-{spec}.json",
            "--no-default-features",
        )
    work.lint_host("xtask")
    work.lint_guest("kernel", *_kernel_lints)


def _check(work: _workspace) -> int:
    _host_tests(work)
    for command in _checked_xtasks:
        work.xtask(command)
    _lint(work)
    # Needs no SDK and no foreign binary: the Mach-O fixture is self-built.
    work.command("python3", "-B", "tools/darwin/test_inspect.py")
    # Needs the optional Ny runtime; skips explicitly when it is absent.
    work.command("python3", "-B", "tools/darwin/test_veil_policy.py")
    work.command("bash", "-n", "scripts/run-virtualbox.sh")
    for pattern in ("test_antimatter*.py", "test_uniscreen_*.py", "test_virtualbox_proof.py"):
        work.command("python3", "-B", "-m", "unittest", "discover", "-s", "scripts", "-p", pattern)
    import anomalous_components

    return anomalous_components.run(work.root, "oculus-all-smoke", [])


def _compare_renderer(work: _workspace):
    work.xtask(_xtasks["native-renderer-baseline-image"])
    with tempfile.TemporaryDirectory(prefix="anomalous-renderer-") as directory:
        for mode in ("reader", "replay"):
            receipt = str(Path(directory) / f"{mode}.json")
            flags = ("--replay",) if mode == "replay" else ()
            work.command(
                "python3",
                "-B",
                "scripts/preview_native_antimatter.py",
                "--self-test",
                *flags,
                "--receipt",
                receipt,
                private=True,
            )
            work.command(
                "python3", "-B", "scripts/compare_antimatter_receipts.py", receipt, private=True
            )


def _uniscreen_render(work: _workspace):
    (work.root / "target").mkdir(exist_ok=True)
    binary = "target/uniscreen-raster-tests"
    work.command(
        "rustc",
        "--edition",
        "2024",
        "--test",
        "-D",
        "warnings",
        "vessels/workspace-service/src/uniscreen_raster.rs",
        "-o",
        binary,
    )
    work.command(binary)


def _nil_sdk(work: _workspace) -> str:
    return os.environ.get("NIL_SDK") or str(work.root / ".runtime/oculus-host")


def _uniscreen_proof(work: _workspace, part: str):
    sdk = Path(_nil_sdk(work))
    source = "oculus/src/oculus"
    guest = f"{source}/guest"
    sources = (
        [f"{guest}/palette_smoke_text.ny"]
        if part in ("palette", "shortcut")
        else [f"{guest}/{part}.ny", f"{guest}/draw.ny"]
    )
    with tempfile.TemporaryDirectory(prefix="anomalous-uniscreen-") as directory:
        artifact = str(Path(directory) / "test.nil")
        work.command(
            str(sdk / "nilcompiler"),
            "--quiet",
            "--no-bundle",
            "--no-stdlib",
            "--output",
            artifact,
            f"{guest}/{part}_smoke.ny",
            *sources,
            f"{guest}/model.ny",
            f"{source}/lambda/desk_actions.ny",
            "vessels/atoma/code/vessels/atoma.ny",
        )
        work.command(
            str(sdk / "nilinterpreter"),
            "--no-ai",
            "--strict-bounds",
            "--memory-mode=safe",
            artifact,
        )


def _clean(work: _workspace):
    work.cargo("clean")
    output = work.root / "build"
    if output.is_symlink():
        raise OSError(f"Refusing to clean a linked build directory: {output}")
    for extension in ("bin", "debug", "elf", "img", "log", "o", "png", "ppm"):
        for filename in glob.glob(f"*.{extension}", root_dir=output):
            (output / filename).unlink(missing_ok=True)


def run(root: Path, name: str, args: list[str]) -> int:
    """Execute one named action, stopping on the first unsuccessful command."""
    work = _workspace(root)
    try:
        if name in _xtasks:
            if name == "radeon-owner-smoke" and args:
                print(f"{name} takes no arguments", file=sys.stderr)
                return 2
            work.xtask(_xtasks[name], *args)
        elif name not in targets():
            print(f"Unknown Anomalous target: {name}", file=sys.stderr)
            return 2
        elif name in ("crate-build", "crate-test"):
            if (
                len(args) != 1
                or not re.fullmatch(r"[a-z0-9]+(?:-[a-z0-9]+)*", args[0])
                or not (work.root / "crates" / args[0] / "Cargo.toml").is_file()
            ):
                print(f"Usage: ./djinn run -- {name} MOUNTED_LIBRARY", file=sys.stderr)
                return 2
            work.cargo(
                name.removeprefix("crate-"), "--offline", "--package", "anomalous-" + args[0]
            )
        elif name in (
            "windows-x64-selectable-launch",
            "windows-x64-stream",
            "windows-x64-pair",
            "windows-x64-recover",
            "windows-x64-failover",
            "windows-x64-write-failure",
            "windows-x64-short-write",
            "windows-x64-short-continue",
        ):
            limits = {"getkey": 1, "rot13": 32, "live": 16}

            def valid_input(profile: str, text: str) -> bool:
                return (
                    1 <= len(text) <= limits.get(profile, 0)
                    and text.isascii()
                    and text.isprintable()
                )

            if name in ("windows-x64-recover", "windows-x64-failover"):
                mode = name.removeprefix("windows-x64-")
                first = "FIRST_TEXT" if mode == "failover" else "getkey|rot13"
                usage = f"IMAGE_DIR GETKEY_EXE ROT13_EXE {first} getkey|rot13|live TEXT"
                valid = (
                    len(args) == 6
                    and all(args[:3])
                    and (
                        valid_input("live", args[3])
                        if mode == "failover"
                        else args[3] in ("getkey", "rot13")
                    )
                    and valid_input(args[4], args[5])
                )
            elif name in (
                "windows-x64-write-failure",
                "windows-x64-short-write",
                "windows-x64-short-continue",
            ):
                mode = name.removeprefix("windows-x64-")
                short = mode != "write-failure"
                more = mode == "short-continue"
                count = "COUNT NEXT " if more else "COUNT " if short else ""
                usage = (
                    f"IMAGE_DIR GETKEY_EXE ROT13_EXE FIRST_TEXT REPLY {count}getkey|rot13|live TEXT"
                )
                valid = (
                    len(args) == 7 + int(short) + int(more)
                    and all(args[:3])
                    and valid_input("live", args[3])
                    and valid_input("live", args[4])
                    and len(args[4]) <= len(args[3])
                    and (not short or args[5] in map(str, range(1, len(args[4]))))
                    and (
                        not more or (valid_input("live", args[6]) and len(args[6]) <= int(args[5]))
                    )
                    and valid_input(args[-2], args[-1])
                )
            elif name == "windows-x64-stream":
                mode = "stream"
                usage = "IMAGE_DIR ROT13_EXE FIRST"
                valid = len(args) == 3 and all(args[:2]) and valid_input("live", args[2])
            elif name == "windows-x64-pair":
                mode = "pair"
                usage = "IMAGE_DIR GETKEY_EXE ROT13_EXE MODE1 TEXT1 MODE2 TEXT2 (modes: getkey, rot13, live)"
                valid = (
                    len(args) == 7
                    and all(args[:3])
                    and valid_input(args[3], args[4])
                    and valid_input(args[5], args[6])
                )
            else:
                mode = "launch"
                usage = "IMAGE_DIR getkey|rot13|live EXE TEXT"
                valid = len(args) == 4 and args[0] and args[2] and valid_input(args[1], args[3])
            if not valid:
                print(f"Usage: ./djinn run -- {name} {usage}", file=sys.stderr)
                return 2
            work.command("tools/windows-x64/selectable.sh", mode, *args)
        elif name.removesuffix("-launch") in (
            "windows-x64-getkey",
            "windows-x64-rot13",
            "windows-x64-rot13-live",
        ):
            launch = name.endswith("-launch")
            target = name.removesuffix("-launch").removeprefix("windows-x64-")
            live = target.endswith("-live")
            program = target.removesuffix("-live")
            label, limit = {
                "getkey": ("[KEY]", 1),
                "rot13": ("[TEXT]", 32),
                "rot13-live": ("FIRST", 16),
            }[target]
            values = args[2:] if launch else args
            if (launch and (len(args) < 2 or not all(args[:2]))) or (live and len(values) != 1):
                prefix = "IMAGE_DIR EXE " if launch else ""
                print(f"Usage: ./djinn run -- {name} {prefix}{label}", file=sys.stderr)
                return 2
            if len(values) > 1 or any(
                not (1 <= len(value) <= limit and value.isascii() and value.isprintable())
                for value in values
            ):
                expected = (
                    "printable ASCII key"
                    if limit == 1
                    else f"text argument of 1 to {limit} printable ASCII characters"
                )
                qualifier = "" if live else "optional "
                print(f"{name} accepts one {qualifier}{expected}", file=sys.stderr)
                return 2
            if live:
                mode = "live-launch" if launch else "live"
            else:
                mode = "launch" if launch else "run"
            work.command(f"tools/windows-x64/{program}.sh", mode, *args)
        elif args:
            print(f"{name} takes no arguments", file=sys.stderr)
            return 2
        elif name == "frame-assets-check":
            work.cargo(
                "run",
                "--offline",
                "--package",
                "anomalous-desktop-theme",
                "--example",
                "export_assets",
                "--target",
                "x86_64-unknown-linux-gnu",
                "--",
                "--check",
            )
        elif name == "test":
            _quick_tests(work)
        elif name == "check":
            return _check(work)
        elif name == "clean":
            _clean(work)
        elif name == "threshold-aperture-smoke":
            work.xtask("image")
            work.command("python3", "-I", "-B", "scripts/test-threshold-aperture.py")
            work.command("python3", "-I", "-B", "scripts/threshold-aperture.py")
        elif name == "threshold-stream-smoke":
            work.xtask("image")
            work.command("python3", "-B", "scripts/test_threshold_stream.py", "build/anomalous.img")
        elif name in _uniscreen_radeon:
            # Link the same checked Ny object. Every launch rebuilds the guest
            # first so a failed import check can never reuse a stale image.
            work.xtask("uniscreen-image")
            work.command("vesper/radeon/scripts/uniscreen.sh", _uniscreen_radeon[name])
        elif name == "uniscreen-sdma-guest-smoke":
            work.xtask("uniscreen-queue-image")
            work.command("python3", "-B", "scripts/uniscreen-queue.py", "guest-check")
        elif name in _uniscreen_queue:
            work.xtask("uniscreen-queue-image")
            work.command("vesper/radeon/scripts/uniscreen.sh", _uniscreen_queue[name])
        elif name == "uniscreen-smoke":
            work.xtask("uniscreen-image")
            _uniscreen_render(work)
            work.command("python3", "-B", "scripts/uniscreen-smoke.py", "build/uniscreen-dev.img")
        elif name == "uniscreen-render-smoke":
            _uniscreen_render(work)
        elif name in _uniscreen_proofs:
            _uniscreen_proof(work, _uniscreen_proofs[name])
        elif name.startswith("vesper-"):
            if name in _radeon_fixtures:
                script = f"vesper/radeon/scripts/{_radeon_fixtures[name][0]}"
                action = "smoke"
            else:
                driver, _, action = name.rpartition("-")
                script = _vesper[driver]
            if not os.access(work.root / script, os.X_OK):
                print(f"Run git submodule update --init {Path(script).parents[1]}", file=sys.stderr)
                return 1
            work.command(script, action, env={"NIL_SDK": _nil_sdk(work)})
        elif name in (
            "windows-x64-pair-smoke",
            "windows-x64-recover-smoke",
            "windows-x64-failover-smoke",
            "windows-x64-write-failure-smoke",
            "windows-x64-short-write-smoke",
            "windows-x64-short-continue-smoke",
            "windows-x64-stream-smoke",
        ):
            work.command("tools/windows-x64/selectable.sh", name.removeprefix("windows-x64-"))
        elif name.startswith(
            ("windows-x64-getkey-", "windows-x64-rot13-", "windows-x64-selectable-")
        ):
            program, mode = name.removeprefix("windows-x64-").split("-", 1)
            work.command(f"tools/windows-x64/{program}.sh", mode)
        elif name == "windows-x64-inspect":
            work.command("tools/windows-x64/proof.sh", "inspect")
        elif name == "windows-x64-wine-reference":
            work.command("tools/windows-x64/proof.sh", "wine")
        elif name == "windows-x64-guest-smoke":
            work.command("tools/windows-x64/proof.sh", "guest")
        elif name == "android-ndk-inspect":
            work.command("python3", "-B", "tools/android-ndk/test_inspect.py")
        elif name == "darwin-image-inspect":
            work.command("python3", "-B", "tools/darwin/test_inspect.py")
        elif name == "darwin-veil-policy":
            work.command("python3", "-B", "tools/darwin/test_veil_policy.py")
        elif name == "pins":
            work.command("python3", "-I", "-B", "tools/source_units.py", "tips")
        elif name == "branches":
            work.command(
                "python3",
                "-I",
                "-B",
                str(Path(__file__).with_name("anomalous_quality.py")),
                "branches",
            )
        elif name == "android-ndk-guest-smoke":
            work.command("tools/android-ndk/guest-smoke.sh")
        elif name == "native-renderer-comparison-smoke":
            _compare_renderer(work)
        elif name in _virtualbox:
            work.xtask(_virtualbox[name])
            env = None if name == "virtualbox" else {"ANOMALOUS_VM_MODE": name.split("-")[0]}
            work.command("./scripts/run-virtualbox.sh", env=env)
        elif name in ("archon-check", "archon-smoke"):
            # This external project owns its build system and pinned revision.
            work.command("make", "-C", "grimoire/matrix", name.removeprefix("archon-"))
    except subprocess.CalledProcessError as error:
        return error.returncode
    except OSError as error:
        print(f"{name}: {error}", file=sys.stderr)
        return 1
    return 0
