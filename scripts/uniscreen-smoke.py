#!/usr/bin/env python3
"""Drive the actual guest. Require committed kernel frames AND QEMU scanout."""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time


class guest:
    def __init__(self, process, directory, qmp):
        self.process = process
        self.root = directory
        self.qmp = qmp
        self.log = directory / "serial.log"
        self.count = 0

    def command(self, name, **args):
        request = {"execute": name, "arguments": args}
        self.qmp.write(json.dumps(request).encode() + b"\n")
        self.qmp.flush()
        while True:
            answer = json.loads(self.qmp.readline())
            if "error" in answer:
                raise RuntimeError(answer["error"])
            if "return" in answer:
                return answer["return"]

    def wait(self, event, count=1):
        deadline = time.monotonic() + 40
        data = ""
        while time.monotonic() < deadline and self.process.poll() is None:
            data = self.log.read_text(errors="replace") if self.log.exists() else ""
            if '"reason":"user_fault"' in data or '"level":"fatal"' in data:
                raise RuntimeError(data[-960:])
            if data.count(event) >= count:
                return
            time.sleep(0.03)
        raise RuntimeError(f"missing {event} #{count}\n{data[-960:]}")

    def frame(self, advance=1):
        self.count += advance
        self.wait("workspace_service.frame_presented", self.count)

    def key(self, *keys, frames=1):
        self.command("send-key", keys=[{"type": "qcode", "data": k} for k in keys],
                     **{"hold-time": 32})
        time.sleep(0.065)
        if frames:
            self.frame(frames)

    def motion(self, x, y):
        self.command("input-send-event", events=[
            {"type": "rel", "data": {"axis": axis, "value": val}}
            for axis, val in (("x", x), ("y", y)) if val])
        self.frame()

    def button(self, down):
        self.command("input-send-event", events=[
            {"type": "btn", "data": {"button": "left", "down": down}}])
        self.frame()

    def screen(self, name, *marks):
        path = self.root / "screen.ppm"
        deadline = time.monotonic() + 5
        while True:
            self.command("screendump", filename=str(path))
            kind, size, depth, pixels = path.read_bytes().split(b"\n", 3)
            if (kind, size, depth, len(pixels)) != (b"P6", b"1024 768", b"255", 1024 * 768 * 3):
                raise RuntimeError("unexpected QEMU scanout")
            failed = []
            for x, y, want in marks:
                offset = (y * 1024 + x) * 3
                got = int.from_bytes(pixels[offset:offset + 3], "big")
                if got != want:
                    failed.append(f"({x},{y}) {got:06x} expected {want:06x}")
            if not failed or time.monotonic() >= deadline:
                break
            time.sleep(0.04)
        if target := os.environ.get("ANOMALOUS_UNISCREEN_CAPTURE"):
            (Path(target) / f"{name}.ppm").write_bytes(path.read_bytes())
        if failed:
            raise RuntimeError(f"{name} " + ", ".join(failed))
        print(f"guest frame {self.count} {name}", flush=True)
        return pixels


@contextmanager
def boot(image):
    with tempfile.TemporaryDirectory(prefix="uniscreen-") as tmp:
        root = Path(tmp)
        server = root / "qmp"
        accel = os.environ.get("ANOMALOUS_QEMU_ACCEL", "auto")
        if accel == "auto":
            accel = "kvm:tcg" if sys.platform == "linux" else "tcg"
        elif accel not in ("tcg", "kvm"):
            raise ValueError("expected auto, kvm or tcg")
        process = subprocess.Popen([
            "qemu-system-x86_64", "-machine", f"q35,accel={accel}", "-m", "256M",
            "-drive", f"format=raw,snapshot=on,file={image.resolve()}",
            "-display", "none", "-nic", "none", "-no-reboot", "-no-shutdown",
            "-serial", f"file:{root / 'serial.log'}", "-monitor", "none",
            "-qmp", f"unix:{server},server=on,wait=off"])
        try:
            with socket.socket(socket.AF_UNIX) as client:
                client.settimeout(10)
                deadline = time.monotonic() + 15
                while True:
                    try:
                        client.connect(str(server))
                        break
                    except (FileNotFoundError, ConnectionRefusedError):
                        if process.poll() is not None or time.monotonic() > deadline:
                            raise
                        time.sleep(0.05)
                with client.makefile("rwb") as stream:
                    if "QMP" not in json.loads(stream.readline()):
                        raise RuntimeError("missing QMP greeting")
                    vm = guest(process, root, stream)
                    vm.command("qmp_capabilities")
                    yield vm
        finally:
            process.terminate()
            process.wait(timeout=10)


accent = 0xFF772C
panel = 0x181818
rule = 0x474643
sheet = (224, 110, accent)


def exercise(vm):
    vm.frame()
    original = vm.screen("workspace", (379, 45, accent), (62, 195, accent),
                         (532, 195, rule), (512, 384, 0xEEEAE2))
    # Real PS/2 motion and button transitions, including a cancelled drag.
    vm.motion(-88, 0)
    vm.button(True)
    vm.motion(25, 25)
    vm.button(False)
    vm.screen("drag", (87, 220, accent), (449, 409, 0xEEEAE2))
    vm.button(True)
    vm.motion(18, 7)
    vm.key("tab")
    vm.button(False)
    vm.screen("input", (520, 45, accent), (62, 195, accent))
    vm.key("tab")
    vm.screen("cancelled", (87, 220, accent), (379, 45, accent))
    vm.key("tab")
    vm.key("ctrl", "k", frames=2)
    vm.screen("palette", sheet, (252, 251, accent))
    vm.key("q")
    vm.key("ret")
    vm.screen("empty", sheet, (252, 251, panel))
    vm.key("backspace")
    for key in "down":
        vm.key(key)
    vm.screen("filtered", sheet, (252, 251, accent), (346, 202, accent))
    vm.key("ret")
    vm.screen("split", (46, 74, accent), (46, 398, rule), (109, 15, accent))
    vm.key("h")
    vm.screen("home", (62, 195, accent), (16, 14, accent))
    vm.key("h")
    vm.screen("held", (46, 74, accent), (46, 398, rule))
    vm.key("right")
    vm.key("ret")
    vm.screen("stage", (46, 94, accent), (193, 15, accent))
    vm.key("tab")
    vm.screen("independent", (87, 220, accent))
    vm.key("r")
    vm.key("down")
    vm.key("down")
    vm.key("ret")
    vm.screen("placed", (87, 220, accent), (111, 242, 0xEEEAE2))
    vm.key("s")
    vm.screen("settings", sheet, (252, 212, accent))
    vm.key("down")
    vm.key("ret")
    vm.screen("shortcuts", sheet, (252, 212, accent), (732, 220, rule))
    for _ in range(3):
        vm.key("down")
    vm.key("ret")
    vm.key("s")  # taken by Settings
    vm.screen("conflict", sheet, (252, 338, accent), (255, 655, accent))
    vm.key("j")
    vm.key("esc")
    vm.key("t")
    vm.screen("old-key", (0, 0, panel))
    vm.key("j")
    vm.screen("light", (0, 0, 0xF8F7F4), (87, 220, 0xB63D04))
    vm.key("ctrl", "shift", "p", frames=3)
    vm.screen("recovery-palette", (224, 110, 0xB63D04))
    vm.key("esc")
    vm.key("q", frames=0)
    vm.wait('"reason":"task_exit"')
    vm.wait('"resources_restored":true')
    vm.wait("bootstrap_shell.prompt")
    for key in "desktop":
        vm.key(key, frames=0)
    vm.key("ret")
    vm.wait('"kind":"desktop","status":"ok"')
    restarted = vm.screen("restarted", (379, 45, accent), (62, 195, accent))
    if original != restarted:
        raise RuntimeError("desktop relaunch did not restore the initial guest frame")
    # Keep each relative event inside one PS/2 packet. A held press that
    # moves to a different icon must activate neither of the two commands.
    for _ in range(4):
        vm.motion(-100, -90)
    vm.motion(-35, 0)
    vm.button(True)
    vm.motion(42, 0)
    vm.button(False)
    vm.screen("cancelled-button", (62, 195, accent), (119, 23, 0xEEEAE2))
    vm.motion(-42, 0)
    vm.button(True)
    vm.button(False)
    vm.screen("across", (495, 74, accent), (528, 74, rule))
    vm.key("s")
    vm.key("down")
    vm.key("down")
    vm.key("ret")
    vm.screen("display", sheet, (304, 301, accent))
    print("Uniscreen guest smoke passed")


if __name__ == "__main__":
    with boot(Path(sys.argv[1])) as machine:
        exercise(machine)
