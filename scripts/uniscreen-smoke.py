#!/usr/bin/env python3
"""Drive the actual guest. Require committed kernel frames AND QEMU scanout."""
from contextlib import contextmanager
from hashlib import sha256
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
def boot(image, *devices):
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
            "-vga", "std", *devices, "-display", "none", "-nic", "none", "-no-reboot", "-no-shutdown",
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


# Fixed points in the 1x scanout, after layer opacity and the edge vignette.
workspace_tab = (428, 31, 0xA94635)
first_card = (65, 195, 0x994132)
moved_card = (91, 220, 0x9F4334)
palette_edge = (251, 123, 0xB14836)
palette_selection = (257, 183, 0x353331)
snapped_card = (105, 195, 0xAA584E)
conflict_ink = (271, 669, 0xAC4636)


def exec_anomalous_uniscreen_check_display(vm, multiple=False):
    # Check both ends of the private handoff. Hash only the adapter value, independent of pointer and desk state.
    events = [json.loads(line) for line in vm.log.read_text().splitlines()
              if '"event":"workspace.display_pci"' in line]
    expected = (2, 0, 0, 0) if multiple else (1, 0x1234, 0x1111, 0x030000)
    if not events or any(
        tuple(e[k] for k in ("state", "vendor", "device", "class")) != expected
        or e["scanout"] != "threshold" for e in events
    ):
        raise RuntimeError(f"unexpected PCI snapshot {events}")
    for key in ("s", "down", "down", "ret"):
        vm.key(key)
    pixels = vm.screen("dual" if multiple else "display", (224, 185, 0xB94B38), (224, 217, 0x403E3B),
                       (213, 548, 0xBC4C38))
    # Threshold the ink to keep the softly blurred desk out of the mask.
    label = bytes(pixels[(y * 1024 + x) * 3] >= 128
                  for y in range(224, 245) for x in range(479, 709))
    values = {
        "QEMU standard VGA": "3cd49256f99a0f621f7f740a1e81bb49ede545fd5d208b8c4cf74e4beeaeea92",
        "Multiple PCI displays": "a431add655f2e902184fde4de368258ff110836a56c44b5bd1a8c259d8ca314b",
    }
    name = "Multiple PCI displays" if multiple else "QEMU standard VGA"
    if sha256(label).hexdigest() != values[name]:
        raise RuntimeError(f"expected rendered adapter name {name}")


def exec_anomalous_uniscreen_check_layers(vm):
    vm.frame()
    vm.key("ctrl", "k", frames=2)
    vm.screen("dark-palette", palette_edge, palette_selection)
    for key in "wiring":
        vm.key(key)
    vm.key("ret")
    vm.screen("wiring", (830, 14, 0x5E3229), (370, 296, 0xC44E3A), (370, 458, 0x96928C))
    vm.key("esc")
    vm.key("s")
    vm.screen("dark-settings", (213, 184, 0xB74A37), (228, 184, 0x33312E))
    vm.key("esc")
    vm.key("c")
    vm.key("down")
    vm.key("ret")
    vm.key("esc")
    vm.screen("dark-surface", (0, 767, 0x242220), (512, 100, 0x292725), (512, 384, 0xE8E5E0))
    vm.key("t")
    vm.screen("light-surface", (0, 767, 0xE4E1DA), (512, 100, 0xEDEAE4), (512, 384, 0x484440))
    vm.key("s")
    vm.screen("light-settings", (213, 184, 0xA14238), (228, 184, 0xE1DDD7))
    vm.key("esc")
    vm.key("ctrl", "k", frames=2)
    vm.screen("light-palette", (251, 123, 0xA2463C), (257, 183, 0xDFDCD5))
    for key in "snap":
        vm.key(key)
    vm.key("ret")
    vm.motion(-88, 0)
    vm.button(True)
    vm.motion(34, 6)
    vm.button(False)
    vm.screen("snap", snapped_card, (196, 13, 0xA7564C))
    vm.key("tab")
    vm.key("ctrl", "z", frames=2)
    vm.key("tab")
    vm.screen("retained", snapped_card, (428, 31, 0xA34A40))
    vm.key("ctrl", "z", frames=2)
    vm.screen("snap-undo", (65, 195, 0xAB5B51), (196, 13, 0xA7564C))
    vm.key("t")
    vm.key("c")
    vm.key("down")
    vm.key("down")
    vm.key("ret")
    vm.key("esc")
    vm.button(True)
    vm.motion(25, 25)
    vm.button(False)
    exec_anomalous_uniscreen_check_history_bindings(vm)


def exec_anomalous_uniscreen_check_history_bindings(vm):
    # The three Ctrl shortcuts share the same editor and conflict checks.
    for key in ("s", "down", "ret", "up", "up", "up", "up", "up", "ret"):
        vm.key(key)
    for key in ("z", "y"):
        vm.key(key)
        vm.screen(f"reserved-{key}", (213, 445, 0xC44E3A), conflict_ink)
    for key in ("esc", "down", "down", "ret", "u", "esc"):
        vm.key(key)
    vm.key("ctrl", "z", frames=2)
    vm.screen("previous-undo", moved_card)
    vm.key("ctrl", "u", frames=2)
    vm.screen("remapped-undo", first_card)
    vm.key("ctrl", "y", frames=2)
    vm.screen("remapped-redo", moved_card)
    # Place the card six pixels from both targets with Snap off, then
    # re-enable it. A stationary click must not replace the last edit.
    for placing in (True, False):
        vm.key("ctrl", "k", frames=2)
        for key in "snap":
            vm.key(key)
        vm.key("ret")
        vm.button(True)
        if placing:
            vm.motion(9, -19)
        vm.button(False)
    vm.key("ctrl", "u", frames=2)
    vm.screen("stationary-click-undo", moved_card)


def exec_anomalous_uniscreen_check_session(vm):
    vm.frame()
    original = vm.screen("workspace", workspace_tab, first_card, (533, 195, 0x403D3A),
                         (512, 384, 0xE8E5E0), (747, 258, 0xB84B39))
    coverage = {original[i:i + 3] for y in range(212, 225) for x in range(83, 172)
                for i in [(y * 1024 + x) * 3]}
    if len(coverage) < 12:
        raise RuntimeError("missing antialiased title outlines")
    # Real PS/2 motion and button transitions, including a cancelled drag.
    vm.motion(-88, 0)
    vm.button(True)
    vm.motion(25, 25)
    vm.screen("held-drag", (91, 220, 0x893E30), (449, 409, 0xFFFAF8))
    vm.button(False)
    vm.screen("drag", moved_card, (449, 409, 0xFFFAF8))
    vm.key("ctrl", "z", frames=2)
    vm.screen("undo", first_card, (168, 14, 0x736F6A))
    vm.key("ctrl", "y", frames=2)
    vm.screen("redo", moved_card, (141, 14, 0x716D69))
    vm.button(True)
    vm.motion(18, 7)
    vm.key("tab")
    vm.button(False)
    vm.screen("input", (518, 31, 0xAA4635), first_card)
    vm.key("tab")
    vm.screen("cancelled", moved_card, workspace_tab)
    vm.key("tab")
    vm.key("ctrl", "k", frames=2)
    vm.screen("palette", palette_edge, palette_selection, (65, 195, 0x603026))
    vm.key("q")
    vm.key("ret")
    vm.screen("empty", palette_edge, (257, 183, 0x292725))
    vm.key("backspace")
    for key in "down":
        vm.key(key)
    vm.screen("filtered", palette_edge, palette_selection, (304, 141, 0xB94B38))
    vm.key("ret")
    vm.screen("split", (50, 74, 0x873C2E), (50, 398, 0x3A3936), (259, 11, 0x9B4132))
    vm.key("h")
    vm.screen("home", first_card, (96, 11, 0x8B3C2F))
    vm.key("h")
    vm.screen("held", (50, 74, 0x873C2E), (50, 398, 0x3A3936))
    vm.key("right")
    vm.key("ret")
    vm.screen("stage", (50, 94, 0x8A3D2F), (311, 11, 0x9F4333))
    vm.key("tab")
    vm.screen("independent", moved_card)
    vm.key("r")
    vm.key("down")
    vm.key("down")
    vm.key("ret")
    vm.screen("placed", moved_card, (138, 246, 0xC4C2BD))
    vm.key("s")
    vm.screen("settings", (213, 184, 0xB74A37), (228, 184, 0x33312E))
    vm.key("down")
    vm.key("ret")
    vm.screen("shortcuts", (213, 178, 0xB64A37), (780, 187, 0x3F3D3A))
    for _ in range(3):
        vm.key("down")
    vm.key("ret")
    vm.key("s")  # taken by Settings
    vm.screen("conflict", (213, 294, 0xC44E3A), conflict_ink)
    vm.key("j")
    vm.key("esc")
    vm.key("t")
    vm.screen("old-key", (0, 0, 0x242220), moved_card)
    vm.key("j")
    vm.screen("light", (0, 0, 0xE4E1DA), (91, 220, 0xA9564D))
    vm.key("ctrl", "shift", "p", frames=3)
    vm.screen("recovery-palette", (251, 123, 0xA2463C), (257, 183, 0xDFDCD5))
    vm.key("esc")
    vm.key("q", frames=0)
    vm.wait('"reason":"task_exit"')
    vm.wait('"resources_restored":true')
    vm.wait("bootstrap_shell.prompt")
    for key in "desktop":
        vm.key(key, frames=0)
    vm.key("ret")
    vm.wait('"kind":"desktop","status":"ok"')
    restarted = vm.screen("restarted", workspace_tab, first_card)
    if original != restarted:
        raise RuntimeError("desktop relaunch did not restore the initial guest frame")
    # Keep each relative event inside one PS/2 packet. A held press that
    # moves to a different icon must activate neither of the two commands.
    for _ in range(3):
        vm.motion(-91, -92)
    vm.motion(0, -92)
    vm.button(True)
    vm.motion(26, 0)
    vm.button(False)
    vm.screen("cancelled-button", first_card, (265, 16, 0xFFFAF8))
    vm.motion(-26, 0)
    vm.button(True)
    vm.button(False)
    vm.screen("across", (233, 11, 0x994131), (490, 74, 0xAA4735), (532, 74, 0x3D3A37))
    exec_anomalous_uniscreen_check_display(vm)
    vm.key("esc")
    # A disabled control must not dismiss Settings.
    vm.motion(-74, 0)
    vm.key("s")
    vm.button(True)
    vm.button(False)
    vm.screen("still-settings", (213, 184, 0xB74A37))


if __name__ == "__main__":
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_session(machine)
    with boot(Path(sys.argv[1]), "-device", "secondary-vga") as machine:
        machine.frame()
        exec_anomalous_uniscreen_check_display(machine, multiple=True)
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_layers(machine)
    print("Uniscreen guest smoke passed")
