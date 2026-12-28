#!/usr/bin/env python3
# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT
"""Run the QEMU-only Uniscreen renderer and compare it with native CPU scanout."""
import argparse
from contextlib import contextmanager
import fcntl
from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
import signal
import struct
import subprocess
import sys
import time


spec = importlib.util.spec_from_file_location(
    "uniscreen", Path(__file__).with_name("uniscreen-smoke.py"))
uniscreen = importlib.util.module_from_spec(spec)
spec.loader.exec_module(uniscreen)
image = Path("build/uniscreen-queue-dev.img")
queue_bytes = 4 * 1024 * 1024
queue_signature = 0x31515256
# Thresholded Settings → Display glyphs over the resized desk in this trace.
renderer_labels = {
    # Oculus / CPU vectors
    "cpu": "d94f98ac814f9eb1d8b3c9f9523607226c815f2c6afb484f840907456bd483d1",
    # Vesper / Radeon via QEMU
    "radeon": "82400626e8b93f0d054bdc7129e3f7728a4e01e28c50afd6fc30d213c9af0a78",
    # Vesper / Mesa reference via QEMU
    "reference": "dc4960462804d37b47c53d626b234687af6bf3e913009f395e1dd328a0b07b5a",
}


@contextmanager
def exec_anomalous_uniscreen_queue_renderer(binary, mode):
    # Both children see only this session's fixed-size object. No disk pathname
    # is shared with the renderer and it gets no access to guest RAM or QMP.
    fd = os.memfd_create("uniscreen", os.MFD_CLOEXEC | os.MFD_ALLOW_SEALING)
    try:
        os.ftruncate(fd, queue_bytes)
        fcntl.fcntl(fd, fcntl.F_ADD_SEALS,
                    fcntl.F_SEAL_SHRINK | fcntl.F_SEAL_GROW | fcntl.F_SEAL_SEAL)
        env = dict(os.environ)
        reference = mode == "reference"
        if reference:
            env["LIBGL_ALWAYS_SOFTWARE"] = "1"
        if mode != "run":
            env["ANOMALOUS_RADEON_QUEUE_VERIFY"] = "1"
        else:
            env.pop("ANOMALOUS_RADEON_QUEUE_VERIFY", None)
        process = subprocess.Popen(
            [binary.resolve(), "queue-reference" if reference else "queue", str(fd)],
            pass_fds=(fd,), stdin=subprocess.DEVNULL, env=env)
        try:
            deadline = time.monotonic() + 30
            while True:
                if process.poll() is not None:
                    raise RuntimeError(f"renderer exited during startup ({process.returncode})")
                magic, version, size, provider = struct.unpack("<4I", os.pread(fd, 16, 0))
                if magic == queue_signature:
                    if (version, size) != (1, queue_bytes):
                        raise RuntimeError(f"unexpected queue version {version} or extent {size}")
                    if provider != (4 if reference else 3):
                        raise RuntimeError(f"wrong queue provider {provider}")
                    break
                if time.monotonic() >= deadline:
                    raise RuntimeError("renderer did not announce a queue")
                time.sleep(0.02)
            yield process, fd, provider
        finally:
            process.terminate()
            try:
                process.wait(timeout=3)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
    finally:
        os.close(fd)


def exec_anomalous_uniscreen_queue_boot(fd, interactive=False):
    return uniscreen.boot(
        image, "-object",
        f"memory-backend-file,id=scene,mem-path=/proc/self/fd/{fd},size={queue_bytes},share=on",
        "-device", "ivshmem-plain,memdev=scene,addr=08.0", pass_fds=(fd,),
        display="gtk" if interactive else "none")


@contextmanager
def exec_anomalous_uniscreen_queue_renderer_pause(process):
    # Stop before sending the key. A pending completion after resumption must
    # never replace the CPU's frame or re-enable the retired queue.
    process.send_signal(signal.SIGSTOP)
    try:
        deadline = time.monotonic() + 5
        while not os.waitid(os.P_PID, process.pid, os.WSTOPPED | os.WNOHANG):
            if process.poll() is not None or time.monotonic() >= deadline:
                raise RuntimeError("renderer did not stop")
            time.sleep(0.01)
        yield
    finally:
        process.send_signal(signal.SIGCONT)


def exec_anomalous_uniscreen_queue_late_reply(fd, completed):
    # A successful late reply must actually exist before testing subsequent
    # input. Otherwise the test could pass with a renderer that never resumed.
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        request, response, status = struct.unpack("<3I", os.pread(fd, 12, 16))
        if (request, response, status) == (completed + 1, completed + 1, 1):
            return
        time.sleep(0.01)
    raise RuntimeError(f"missing late response {completed + 1}")


def exec_anomalous_uniscreen_queue_desktop(vm, source, cpu, queue):
    def capture(name, *marks):
        pixels = vm.screen(f"queue-{source}-{name}", *marks)
        if name in ("display", "retired-display"):
            label = source if name == "display" else "cpu"
            mask = bytes(pixels[(y * 1024 + x) * 3] >= 160
                         for y in range(379, 406) for x in range(373, 709))
            if sha256(mask).hexdigest() != renderer_labels[label]:
                raise RuntimeError(f"expected {label} renderer in {name}")
        if queue is None:
            cpu[name] = pixels
            return
        expected = cpu[name]
        if name == "display":
            # Only the renderer value should change. Adapter and monitor
            # still belong to the guest, even when the host draws the scene.
            expected = bytearray(expected)
            for y in range(379, 406):
                start = (y * 1024 + 373) * 3
                end = (y * 1024 + 709) * 3
                expected[start:end] = pixels[start:end]
        if pixels != expected:
            raise RuntimeError(f"{name} scanout differs from CPU")

    def display(name):
        for key in ("s", "down", "down", "ret"):
            vm.key(key)
        capture(name, (224, 185, 0xB94B38), (213, 548, 0xBC4C38))
        vm.key("esc")

    vm.frame()
    capture("desktop", uniscreen.first_card, uniscreen.workspace_tab)
    vm.key("ret", frames=uniscreen.card_frames)
    capture("stage", (50, 94, 0x8A3D2F), (977, 694, 0x863C2E))
    vm.key("h", frames=uniscreen.card_frames)
    capture("free", uniscreen.first_card, (491, 589, 0xB74B39))
    move, _ = uniscreen.exec_anomalous_uniscreen_pointer(vm)
    move(480, 581)
    vm.button(True)
    move(370, 493)
    capture("drag", (381, 501, 0xB84C39), (370, 493, 0xD0CDC9))
    vm.button(False)
    move(512, 340)  # Keep the pointer clear of the renderer label.
    capture("resize", (381, 501, 0xB74B39))
    vm.key("s")
    capture("blur", (213, 184, 0xB74A37), (228, 184, 0x33312E))
    vm.key("esc")
    display("display")
    vm.key("ctrl", "k", frames=2)
    capture("palette", uniscreen.palette_edge, uniscreen.palette_selection)
    vm.key("esc")
    completed = vm.count
    if queue is not None:
        process, fd, _ = queue
        vm.wait('"event":"workspace.queue_complete"', completed)
        with exec_anomalous_uniscreen_queue_renderer_pause(process):
            vm.key("tab")
            vm.wait('"event":"workspace.queue_retired"')
        exec_anomalous_uniscreen_queue_late_reply(fd, completed)
    else:
        vm.key("tab")
    capture("recovered", (518, 31, 0xAA4635))
    vm.key("tab")
    capture("retained", (381, 501, 0xB74B39))
    display("retired-display")
    vm.key("q", frames=0)
    vm.wait('"reason":"task_exit"')
    vm.wait('"resources_restored":true')
    # A new desktop must never inherit the retired mapping or the prior
    # task's resized layout. Keep the old renderer alive across relaunch.
    vm.wait("bootstrap_shell.prompt")
    for key in "desktop":
        vm.key(key, frames=0)
    vm.key("ret")
    vm.wait('"kind":"desktop","status":"ok"')
    capture("restarted", uniscreen.workspace_tab, uniscreen.first_card)
    if cpu["restarted"] != cpu["desktop"]:
        raise RuntimeError("fresh desktop differed from initial scanout")
    vm.key("q", frames=0)
    vm.wait('"reason":"task_exit"', 2)
    vm.wait('"resources_restored":true', 2)
    return completed


def exec_anomalous_uniscreen_queue_check(vm, source, cpu, queue=None):
    completed = exec_anomalous_uniscreen_queue_desktop(vm, source, cpu, queue)
    frame = "workspace_service.frame_presented"
    events = [json.loads(line) for line in vm.log.read_text().splitlines()
              if '"event":"workspace.queue_' in line or frame in line]
    expected = [frame] * vm.count
    if queue is not None:
        expected[:completed] = (["workspace.queue_ready"]
                                + ["workspace.queue_complete", frame] * completed
                                + ["workspace.queue_retired"])
    if [item["event"] for item in events] != expected:
        raise RuntimeError(f"unexpected queue lifecycle {events[:2]} ... {events[-2:]}")
    if queue is None:
        return
    process, _, provider = queue
    if process.poll() is not None:
        raise RuntimeError("renderer died during withdrawal test")
    lifecycle = [item for item in events if item["event"] != frame]
    if lifecycle[0]["provider"] != provider or lifecycle[-1]["reason"] != "timeout":
        raise RuntimeError(f"unexpected queue endpoints {lifecycle[0]} ... {lifecycle[-1]}")
    for index, item in enumerate(lifecycle[1:-1], 1):
        if item["sequence"] != index or not 1 <= item["chunks"] <= 6:
            raise RuntimeError(f"unexpected queue completion {index} {item}")
    print(f"{source} completed {completed} frames, ignored a late reply "
          f"and matched {len(cpu) - 1} full CPU scanouts")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("run", "smoke", "reference"),
                        help="open GTK on Radeon, test Radeon headlessly, or test Mesa software")
    parser.add_argument("binary", type=Path, help="path to the Linux Vesper Radeon queue-host")
    args = parser.parse_args()
    if not image.is_file():
        parser.error(f"missing guest image {image}")
    with exec_anomalous_uniscreen_queue_renderer(args.binary, args.mode) as queue:
        _, fd, provider = queue
        if args.mode == "run":
            print("Close the QEMU window to stop. The guest keeps its CPU renderer if the queue retires.",
                  flush=True)
            with exec_anomalous_uniscreen_queue_boot(fd, interactive=True) as vm:
                return vm.process.wait()
        cpu = {}
        with uniscreen.boot(image) as vm:
            exec_anomalous_uniscreen_queue_check(vm, "cpu", cpu)
        with exec_anomalous_uniscreen_queue_boot(fd) as vm:
            source = "radeon" if provider == 3 else "reference"
            exec_anomalous_uniscreen_queue_check(vm, source, cpu, queue)
    return 0


if __name__ == "__main__":
    def stop(signum, _frame):
        sys.exit(128 + signum)

    signal.signal(signal.SIGHUP, stop)
    signal.signal(signal.SIGTERM, stop)
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        sys.exit(130)
    except (OSError, RuntimeError, ValueError) as error:
        sys.exit(f"Uniscreen queue failed ({error})")
