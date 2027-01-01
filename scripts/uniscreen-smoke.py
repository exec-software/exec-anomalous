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


# One presentation on the command, then five bounded idle steps.
card_frames = 6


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
            if ('"reason":"user_fault"' in data or '"reason":"frame_readback"' in data
                    or '"level":"fatal"' in data):
                raise RuntimeError(data[-960:])
            if data.count(event) >= count:
                return
            time.sleep(0.03)
        raise RuntimeError(f"missing {event} #{count}\n{data[-960:]}")

    def frame(self, advance=1):
        self.count += advance
        self.wait("workspace_service.frame_presented", self.count)

    def presented(self):
        return self.log.read_text(errors="replace").count("workspace_service.frame_presented")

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

    def screen(self, name, *marks, quiet=False):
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
            if not failed and quiet:
                # The first matching rows can precede the frame acknowledgement.
                # Check idle suppression, then validate and save a fresh scanout.
                exec_anomalous_uniscreen_check_quiet(self, name)
                quiet = False
                continue
            if not failed or time.monotonic() >= deadline:
                break
            time.sleep(0.04)
        if target := os.environ.get("ANOMALOUS_UNISCREEN_CAPTURE"):
            Path(target).mkdir(exist_ok=True, parents=True)
            (Path(target) / f"{name}.ppm").write_bytes(path.read_bytes())
        if failed:
            raise RuntimeError(f"{name} " + ", ".join(failed))
        print(f"guest frame {self.count} {name}", flush=True)
        return pixels


@contextmanager
def boot(image, *devices, pass_fds=(), display="none"):
    # A deep build or kit directory can exceed the Unix QMP socket path
    # limit. Keep the session private even when using the short fallback.
    parent = tempfile.gettempdir()
    if len(os.fsencode(parent)) > 78 and Path("/tmp").is_dir():
        parent = "/tmp"
    with tempfile.TemporaryDirectory(prefix="uniscreen-", dir=parent) as tmp:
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
            "-vga", "std", *devices, "-display", display, "-nic", "none", "-no-reboot",
            *(["-no-shutdown"] if display == "none" else []),
            "-serial", f"file:{root / 'serial.log'}", "-monitor", "none",
            "-qmp", f"unix:{server},server=on,wait=off"], pass_fds=pass_fds)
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
            try:
                process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()


# Fixed points in the 1x scanout, after layer opacity and the edge vignette.
workspace_tab = (428, 31, 0xA94635)
first_card = (65, 195, 0x994132)
# Session has no rectangular header. Check the exposed desktop, the focus
# bar at the top of the disc and the caption below the live count.
session_canvas = (533, 195, 0x342A27)
session_tick = (747, 210, 0x403D3A)
session_selected = (747, 210, 0xB84B39)
session_caption = (706, 423, 0x74716C)
moved_card = (91, 220, 0x9F4334)
palette_edge = (251, 123, 0xB14836)
palette_selection = (257, 183, 0x353331)
snapped_card = (105, 195, 0xAA584E)
conflict_ink = (271, 669, 0xAC4636)


def exec_anomalous_uniscreen_display(vm, scenario, *preview):
    for key in ("s", "down", "down", "ret"):
        vm.key(key)
    return vm.screen(scenario, (224, 185, 0xB94B38), (224, 217, 0x403E3B),
                     (213, 548, 0xBC4C38), *preview)


def exec_anomalous_uniscreen_check_display(vm, scenario="display", *preview):
    # Check both ends of the private handoff. Hash only the adapter value, independent of pointer and desk state.
    multiple = scenario == "dual"
    lines = vm.log.read_text().splitlines()
    events = [json.loads(line) for line in lines if '"event":"workspace.display_pci"' in line]
    timings = [json.loads(line) for line in lines if '"event":"workspace.display_timing"' in line]
    available = scenario in ("display", "wide")
    if len(timings) != len(events) or any(
        e["source"] != "vbe_ddc" or e["available"] is not available for e in timings
    ):
        raise RuntimeError(f"unexpected EDID handoff {timings}")
    expected = (2, 0, 0, 0) if multiple else (1, 0x1234, 0x1111, 0x030000)
    if not events or any(
        tuple(e[k] for k in ("state", "vendor", "device", "class")) != expected
        or e["scanout"] != "threshold" for e in events
    ):
        raise RuntimeError(f"unexpected PCI snapshot {events}")
    pixels = exec_anomalous_uniscreen_display(vm, scenario, *preview)
    # Keep one ink mask over both a panel and a dial behind the blurred page.
    label = bytes(pixels[(y * 1024 + x) * 3] >= 169
                  for y in range(224, 245) for x in range(479, 709))
    values = {
        "QEMU standard VGA": "04d97c994ffcbb35c842576a79e9eb96c50a29441b6f25c352a85622b5ff2889",
        "Multiple PCI displays": "966965709bcc933bc3c8751bc00112c57dcfd79845616ff8b69cf9039862ca8e",
    }
    name = "Multiple PCI displays" if multiple else "QEMU standard VGA"
    if sha256(label).hexdigest() != values[name]:
        raise RuntimeError(f"expected rendered adapter name {name}")
    # These are the rendered preferences, independent of the fixed scanout.
    # The base descriptor quantizes the requested clock in 10 kHz units.
    timing = bytes(pixels[(y * 1024 + x) * 3] >= 128
                   for y in range(300, 325) for x in range(479, 691))
    expected_timing = {
        "display": "89c5a43aa0c237c7ff838cdb6b2090f25312dfb12be2058f3c971f1fe35ea657",  # 1280 x 800
        "wide": "1e69ea54f45638e7e83e68a1a60b59bc34cf9ed92156ff12d44ced199f5bc082",  # 1920 x 1080
    }.get(scenario, "6744a67e86127f29c751ad96945dfdc5f3df5cbcbde44e119f5e59907080faca")  # Unavailable
    if sha256(timing).hexdigest() != expected_timing:
        raise RuntimeError(f"wrong preferred timing in {scenario}")


def exec_anomalous_uniscreen_check_layers(vm):
    vm.frame()
    vm.key("ctrl", "k", frames=2)
    for key in "atoma":
        vm.key(key)
    vm.screen("atoma-command", palette_edge, palette_selection)
    vm.key("ret")
    pixels = vm.screen("atoma-offline")
    # Check the rendered identity and disconnected status independently of the blurred desk.
    labels = (
        (224, 300, 83, 112, "1bfdcb2ba426e07c8bc54e3734823534b31c544c09177fd3f30f201aca1de045"),
        (224, 450, 187, 210, "dab8eef8b001bf6107ad8d3b717822e5a3d1b5686de6a764096c5375ac307d2a"),
    )
    for left, right, top, bottom, expected in labels:
        ink = bytes(pixels[(y * 1024 + x) * 3] >= 150
                    for y in range(top, bottom) for x in range(left, right))
        if sha256(ink).hexdigest() != expected:
            raise RuntimeError("expected Atoma and its disconnected host status in scanout")
    vm.key("esc")
    vm.screen("atoma-dismissed", workspace_tab, first_card)
    vm.key("ctrl", "k", frames=2)
    vm.screen("dark-palette", palette_edge, palette_selection)
    for key in "wiring":
        vm.key(key)
    vm.key("ret")
    vm.screen("wiring", (830, 14, 0x5E3229), (370, 296, 0xC44E3A), (370, 458, 0x96928C))
    # The miniature shows the two routes in place of the desk cards.
    exec_anomalous_uniscreen_display(vm, "display-wiring", (319, 243, 0xC44E3A), (319, 274, 0x96928C))
    vm.key("esc")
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
    for key in ("s", "down", "ret", *("up",) * 7, "ret"):
        vm.key(key)
    for key in ("z", "y"):
        vm.key("ctrl", key, frames=2)
        vm.screen(f"reserved-{key}", (213, 431, 0xC44E3A), conflict_ink)
    for key in ("esc", "down", "down", "ret"):
        vm.key(key)
    vm.key("ctrl", "u", frames=2)
    vm.key("esc")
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
    original = vm.screen("workspace", workspace_tab, first_card, session_canvas, session_tick,
                         (512, 384, 0xE8E5E0), (747, 245, 0xDAD6D1))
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
    vm.key("ret", frames=card_frames)
    vm.screen("split", (50, 74, 0x873C2E), (50, 398, 0x3A3936), (259, 11, 0x9B4132))
    vm.key("h", frames=card_frames)
    vm.screen("home", first_card, (96, 11, 0x8B3C2F))
    vm.key("h", frames=card_frames)
    vm.screen("held", (50, 74, 0x873C2E), (50, 398, 0x3A3936))
    vm.key("right")
    vm.key("ret", frames=card_frames)
    vm.screen("stage", (50, 94, 0x8A3D2F), (311, 11, 0x9F4333))
    vm.key("tab")
    vm.screen("independent", moved_card)
    for key in ("r", "p", "o", "i", "ret"):
        vm.key(key)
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
    # Return to the original theme before the full-frame comparison.
    # The service restores the moved instrument. Its old binding is session-local.
    vm.key("j")
    vm.wait("workspace.canvas_applied", 2)
    vm.key("q", frames=0)
    vm.wait('"reason":"task_exit"')
    vm.wait('"resources_restored":true')
    vm.wait("bootstrap_shell.prompt")
    for key in "desktop":
        vm.key(key, frames=0)
    vm.key("ret")
    vm.wait('"kind":"desktop","status":"ok"')
    vm.screen("restarted", workspace_tab, moved_card, (138, 246, 0xC4C2BD))
    vm.key("t")
    vm.screen("binding-reset", (0, 0, 0xE4E1DA))
    vm.key("t")
    # Keep each relative event inside one PS/2 packet. A held press that
    # moves to a different icon must activate neither of the two commands.
    for _ in range(3):
        vm.motion(-91, -92)
    vm.motion(0, -92)
    vm.button(True)
    vm.motion(26, 0)
    vm.button(False)
    vm.screen("cancelled-button", moved_card, (265, 16, 0xFFFAF8))
    vm.motion(-26, 0)
    vm.button(True)
    vm.button(False)
    vm.frame(card_frames - 1)
    # Each split instrument follows its own outline. The dial is centered in its pane.
    vm.screen("across", (233, 11, 0x994131), (490, 74, 0x312926),
              (490, 110, 0xA14435), (768, 167, 0x3F3C38))
    # The two split panes fill the desk with a narrow central gap.
    exec_anomalous_uniscreen_check_display(
        vm, "display", (233, 202, 0xBC4C38), (322, 320, 0xC44E3A),
        (329, 202, 0x96928C), (418, 320, 0x96928C))
    vm.key("esc")
    # A disabled control must not dismiss Settings.
    vm.motion(-74, 0)
    vm.key("s")
    vm.button(True)
    vm.button(False)
    vm.screen("still-settings", (213, 184, 0xB74A37))


def exec_anomalous_uniscreen_check_quiet(vm, state):
    # Synchronize after the state has reached scanout. Motion may have
    # delivered additional frames while the key was in flight.
    # A screendump may already see the top rows of a frame before its
    # final row and serial acknowledgement. Allow that one completion.
    vm.count = vm.presented()
    for _ in range(2):
        time.sleep(0.65)
        count = vm.presented()
        if count == vm.count:
            return
        if count != vm.count + 1:
            break
        vm.count = count
    raise RuntimeError(f"unexpected idle presentation during {state}")


def exec_anomalous_uniscreen_event_count(pixels):
    return bytes(pixels[(y * 1024 + x) * 3] >= 128
                 for y in range(371, 418) for x in range(698, 799))


def exec_anomalous_uniscreen_check_card_motion(vm):
    # No field animation or hovering tool. Only the layout can add frames.
    vm.frame()
    stage = ((50, 94, 0x8A3D2F), (977, 694, 0x863C2E))
    enabled = ((770, 446, 0xC44E3A), (788, 446, 0x2A2826))
    disabled = ((770, 446, 0x2A2826), (788, 446, 0x413F3C))

    def settled(name, *marks):
        expected = vm.count
        pixels = vm.screen(name, *marks, quiet=True)
        if vm.count != expected:
            raise RuntimeError(f"{name} expected {expected} presentations, got {vm.count}")
        return pixels

    vm.key("ret", frames=card_frames)
    staged = settled("cards-stage", *stage)
    # Queue both Home commands before the next idle opportunity. The
    # interrupted move contributes just its first frame. The reverse
    # gets its own complete run and must recover the very same pixels.
    vm.command("input-send-event", events=[
        {"type": "key", "data": {"down": down, "key": {"type": "qcode", "data": "h"}}}
        for down in (True, False, True, False)])
    vm.frame(1 + card_frames)
    if settled("cards-reverse", *stage) != staged:
        raise RuntimeError("reversing Home left a stale card or changed the active stage")
    vm.key("h", frames=card_frames)
    settled("cards-free", first_card, session_canvas, session_tick)

    vm.key("c")
    vm.screen("cards-enabled", *enabled)
    vm.key("up")
    vm.key("up")
    vm.key("ret")
    vm.screen("cards-disabled", *disabled, (213, 440, 0xC44E3A))
    vm.key("esc")
    vm.key("h")
    settled("cards-still", *stage)
    vm.key("tab")
    vm.key("ret")
    settled("cards-other-desk", *stage, (518, 31, 0xAA4635))

    vm.key("tab")
    vm.key("ctrl", "k", frames=2)
    for key in "card motion":
        vm.key("spc" if key == " " else key)
    vm.screen("cards-command", palette_edge, palette_selection)
    vm.key("ret")
    vm.key("c")
    vm.screen("cards-restored", *enabled)
    vm.key("esc")
    vm.key("h", frames=card_frames)
    settled("cards-settled", first_card, session_canvas, session_tick)


# Sample below the UNIBAR and workbench strip and above both sets of cards.
# These bounds apply to the shader, tuning preview and motion checks.
# The reference guest rendered this area before the workbench was added.
tide_strip = slice(56 * 3072, 176 * 3072)


# Pin phase zero so two backends drawing the wrong field cannot agree to pass.
def exec_anomalous_uniscreen_tide_pixels(pixels, *, light=False):
    expected = ("3792801b52be0a07b7a291f0393f245578929af1fd778807ce3557a3b3916631" if light else
                "2bcb09bbe83f89b2aff3fd7ba04d6eead8060fffc05a6bf167388becdb90a7e1")
    if sha256(pixels[tide_strip]).hexdigest() != expected:
        raise RuntimeError("wrong Ember tide backdrop or palette")


def exec_anomalous_uniscreen_check_tide(vm):
    vm.frame()
    vm.key("ctrl", "k", frames=2)
    for key in "shader":
        vm.key(key)
    vm.key("ret")
    first = vm.screen("tide-from-search", quiet=True)
    exec_anomalous_uniscreen_tide_pixels(first)
    vm.key("tab")
    exec_anomalous_uniscreen_tide_pixels(vm.screen("tide-other-desk", (518, 31, 0xAA4635)))
    vm.key("t")
    exec_anomalous_uniscreen_tide_pixels(vm.screen("tide-light"), light=True)
    vm.key("t")
    vm.key("tab")
    vm.key("m")
    vm.frame(2)
    before = vm.screen("tide-live")
    vm.count = vm.presented()
    vm.frame(4)
    after = vm.screen("tide-drift")
    if sum(a != b for a, b in zip(before[tide_strip], after[tide_strip])) < 10000:
        raise RuntimeError("Ember tide did not animate")
    if before[:32 * 3072] != after[:32 * 3072]:
        raise RuntimeError("shader motion changed the UNIBAR")
    vm.motion(-92, -115)
    vm.motion(0, -117)
    vm.button(True)
    ring = vm.screen("tide-ripple", quiet=True)
    # The antialiased stroke retains a trace of the moving background.
    for x in (403, 437):
        start = (152 * 1024 + x) * 3
        rgb = ring[start:start + 3]
        if any(abs(c - ink) > 4 for c, ink in zip(rgb, (152, 67, 52))):
            raise RuntimeError(f"missing Ember tide ripple at {x},152")
    vm.button(False)
    vm.frame(3)
    vm.key("c", frames=0)
    vm.screen("tide-inlay", (792, 356, 0xC44E3A), quiet=True)
    vm.key("esc")
    vm.frame(2)
    vm.key("m", frames=0)
    held = vm.screen("tide-paused", quiet=True)
    if held[tide_strip] == first[tide_strip]:
        raise RuntimeError("pausing Ember tide reset its phase")
    vm.key("t")
    vm.screen("tide-paused-light", quiet=True)
    vm.key("t")
    if vm.screen("tide-paused-dark", quiet=True)[tide_strip] != held[tide_strip]:
        raise RuntimeError("switching themes changed the paused phase")
    vm.key("q", frames=0)
    vm.wait('"reason":"task_exit"')
    vm.wait('"resources_restored":true')


# Keep these samples outside the preview controls, UNIBAR and card bounds.
# A successful Apply must retain the actual shader frame from the preview.
def exec_anomalous_uniscreen_tune_pixels(pixels, name):
    expected = {
        "lagoon": "87b4fffaa57ad6b2306e74a54ccfc8a6d08c845952a83bd61c640f24fe5e47fd",
        "iris": "c30b791c56a3f9829a0e4baa299a8dcad35dbe7839ecb6a6754da8f43a5a9b00",
        "iris-last": "3b45b028c4644974eed7d7f44d09d19e2d39a0250f7776062baffb9abe840fda",
        "lagoon-144": "5cdd7bd1601a48363e989df963f76132221a262388b6b03f06b9555b2f99afc6",
        "lagoon-light": "e259099f0fdab283545206aa2ce2b416a2d1574fcb56f56c42b9e1bc3359969c",
        "iris-light": "3253d6084fc9372183d3340e6d58626de226be0b8aac701b4ee3b37e84c574ae",
    }
    if sha256(pixels[tide_strip]).hexdigest() != expected[name]:
        raise RuntimeError(f"unexpected Ember tide preview or applied frame for {name}")


def exec_anomalous_uniscreen_check_tune(vm):
    def keys(*codes):
        for code in codes:
            vm.key(code)

    def check(name, sample, *, quiet=False):
        pixels = vm.screen("tune-" + name, quiet=quiet)
        exec_anomalous_uniscreen_tune_pixels(pixels, sample)
        return pixels

    vm.frame()
    move, click = exec_anomalous_uniscreen_pointer(vm)
    keys("c", "up", "ret", "down")
    lagoon = check("lagoon", "lagoon", quiet=True)
    keys("down", "left")
    check("wrap", "iris-last")
    keys("right")
    check("iris", "iris")
    keys("esc")
    vm.screen("tune-cancel", (213, 499, 0xC24D3A), (792, 314, 0xC44E3A), quiet=True)
    # Settings search borrows the page and restores its selected row.
    keys("slash", "t", "u", "n", "e", "ret", "down")
    if check("from-settings", "lagoon") != lagoon:
        raise RuntimeError("cancelled draft leaked into Settings search")
    keys("esc")
    vm.screen("tune-back", (213, 499, 0xC24D3A), (792, 314, 0xC44E3A))
    keys("esc")
    vm.key("ctrl", "k", frames=2)
    keys("i", "r", "i", "s", "ret")
    click(495, 632)
    check("pointer", "iris")
    move(300, 693)
    vm.button(True)
    move(195, 716)
    check("clamp-first", "iris")
    vm.key("a")
    move(801, 655)
    vm.button(False)
    check("clamp-last", "iris-last", quiet=True)
    click(381, 632)
    click(382, 693)
    scrubbed = check("scrub", "lagoon-144")
    vm.key("shift", "right", frames=2)
    stepped = vm.screen("tune-step")
    if stepped[tide_strip] in (lagoon[tide_strip], scrubbed[tide_strip]):
        raise RuntimeError("phase adjustment failed to move the preview")
    vm.key("shift", "left", frames=2)
    check("step-back", "lagoon-144")
    click(967, 16)
    # Move away from the restored UNIBAR before its hint obscures the strip.
    move(932, 648)
    check("applied", "lagoon-144", quiet=True)
    keys("tab")
    check("other-desk", "lagoon-144")
    keys("c", "up", "ret", "home")
    check("home", "lagoon")
    vm.key("spc")
    vm.frame(3)
    active = vm.screen("tune-play")
    vm.count = vm.presented()
    vm.frame(3)
    if vm.screen("tune-playing")[tide_strip] == active[tide_strip]:
        raise RuntimeError("preview playback did not advance")
    vm.key("esc", frames=0)
    vm.screen("tune-stop", (213, 499, 0xC24D3A), quiet=True)
    keys("esc")
    check("restored", "lagoon-144", quiet=True)
    vm.key("q", frames=0)
    vm.wait('"reason":"task_exit"')
    vm.wait('"resources_restored":true')


def exec_anomalous_uniscreen_check_motion(vm):
    vm.frame()
    vm.motion(-92, -115)
    vm.motion(0, -117)
    vm.key("m")
    vm.frame(2)
    before = vm.screen("drift-a")
    vm.count = vm.presented()
    vm.frame(4)
    after = vm.screen("drift-b")
    field = slice(64 * 3072, 190 * 3072)
    if sum(a != b for a, b in zip(before[field], after[field])) < 300:
        raise RuntimeError("particle field did not move")
    if before[:32 * 3072] != after[:32 * 3072]:
        raise RuntimeError("idle motion changed the Unibar")

    count = exec_anomalous_uniscreen_event_count(before)
    if not any(count) or count != exec_anomalous_uniscreen_event_count(after):
        raise RuntimeError("idle motion counted as input")

    vm.button(True)
    vm.screen("ripple", (403, 152, 0x984334), (437, 152, 0x984334), quiet=True)
    vm.button(False)
    vm.frame(3)
    vm.key("c", frames=0)
    vm.screen("canvas-live", (792, 314, 0xC44E3A), (213, 184, 0xB74A37), quiet=True)
    for key in ("down", "ret", "esc"):
        vm.key(key)
    vm.screen("plain-motion", (512, 100, 0x292725), (0, 767, 0x242220), quiet=True)
    for key in ("c", "down", "down", "ret", "esc"):
        vm.key(key)
    vm.frame(3)
    vm.key("m", frames=0)
    vm.key("s", frames=0)
    vm.screen("motion-settings", (213, 184, 0xB74A37), (228, 184, 0x33312E), quiet=True)
    vm.key("esc")
    vm.screen("paused", first_card, quiet=True)
    # Exercise the final slot in the first bank, then pause that same
    # running field through the searchable command catalogue.
    for key in ("s", "down", "ret", "up", "up", "up", "ret", "l", "esc", "m"):
        vm.key(key)
    vm.screen("old-motion-key", first_card, quiet=True)
    vm.key("l")
    vm.frame(3)
    vm.key("ctrl", "k", frames=0)
    vm.screen("motion-palette", palette_edge, palette_selection, (1023, 767, 0x211F1D), quiet=True)
    for key in "motion":
        vm.key(key)
    vm.screen("motion-command", palette_edge, palette_selection)
    vm.key("ret")
    vm.screen("motion-command-paused", first_card, quiet=True)
    # Ignore the elapsed phase. Only explicit motion and source changes
    # produce settings, including a remapped key and a palette command.
    profiles = [json.loads(line)["profile"] & ~0x3fe for line in vm.log.read_text().splitlines()
                if '"event":"workspace.canvas_applied"' in line]
    if profiles != [0x43415000, 0x43414000, 0x43415000, 0x43411000, 0x43415000, 0x43411000]:
        raise RuntimeError(f"unexpected Canvas edits during motion {profiles}")
    vm.key("q", frames=0)
    vm.wait('"reason":"task_exit"')
    vm.wait('"resources_restored":true')


def exec_anomalous_uniscreen_check_palette(vm):
    vm.frame()
    settings = (649, 169, 0xC44E3A)
    keys = (730, 169, 0xBE4C39)
    all_actions = (599, 169, 0xC44E3A)
    single = (318, 256, 0x494643)
    empty = (257, 183, 0x292725)
    focus = (213, 304, 0xC44E3A)

    def type_words(words):
        for letter in words:
            vm.key("spc" if letter == " " else letter)

    for key in ("s", "down", "down"):
        vm.key(key)
    vm.screen("find-preferences", focus, (600, 113, 0x908C87))
    vm.key("ctrl", "k", frames=2)
    vm.screen("find-global-from-settings", all_actions, palette_selection)
    vm.key("esc")
    vm.screen("find-global-back", focus)
    vm.key("slash")
    vm.screen("find-settings", settings, palette_selection)
    vm.key("shift", "tab", frames=2)
    vm.screen("find-wrap", settings, (318, 491, 0x494643))
    vm.key("tab")
    vm.screen("find-wrap-back", settings, palette_selection, (318, 585, 0x494643))
    vm.key("right")
    vm.screen("find-last-page", settings, (318, 491, 0x494643))
    vm.key("left")
    # The 25th letter must be ignored. Cross both query banks on delete.
    type_words("screen resolution outputq")
    vm.screen("find-limit", settings, palette_selection, single)
    for _ in range(13):
        vm.key("backspace")
    vm.screen("find-shortened", settings, palette_selection, single)
    vm.key("esc")
    vm.screen("find-restore", focus)
    vm.key("slash")
    type_words("resolution screen")
    vm.key("ret")
    vm.screen("find-display", (224, 185, 0xB94B38), (213, 548, 0xBC4C38))
    vm.key("slash")
    type_words("geometry")
    vm.key("ret")
    vm.screen("find-excluded", settings, empty)
    vm.key("slash")
    vm.key("slash")
    vm.screen("find-preserved", all_actions, palette_selection, single)
    vm.key("esc")
    vm.screen("find-display-back", (224, 185, 0xB94B38))
    vm.key("slash")
    type_words("remap keys")
    vm.key("ret")
    vm.screen("find-shortcuts", (213, 178, 0xB64A37), (600, 113, 0x908C87))
    vm.key("slash")
    type_words("key d")
    vm.screen("find-key-d", keys, palette_selection, single)
    vm.key("ret")
    vm.key("slash")  # The capture owns input, including the find shortcut.
    vm.screen("find-listening", (213, 580, 0xB74A37), (600, 113, 0x2A2725))
    vm.key("j")
    vm.screen("find-bound", (213, 580, 0xB74A37), (600, 113, 0x908C87))
    vm.key("slash")
    type_words("key d")
    vm.screen("find-retired", keys, empty)
    vm.key("backspace")
    vm.key("j")
    vm.screen("find-key-j", keys, palette_selection, single)
    vm.key("esc")
    vm.screen("find-binding-back", (213, 580, 0xB74A37))
    # A disabled command is editable from Keys, never runnable from All.
    vm.key("slash")
    type_words("undo")
    vm.screen("find-undo-binding", keys, palette_selection)
    vm.key("slash")
    vm.screen("find-disabled-undo", all_actions, empty)
    vm.key("esc")
    vm.key("esc")
    vm.key("j", frames=5)
    vm.screen("find-open-remapped", (748, 512, 0xC04D39))


def exec_anomalous_uniscreen_pointer(vm):
    # Keep each relative motion within one PS/2 packet.
    x, y = 512, 384

    def move(target_x, target_y):
        nonlocal x, y
        while (x, y) != (target_x, target_y):
            dx = max(-120, min(120, target_x - x))
            dy = max(-120, min(120, target_y - y))
            vm.motion(dx, dy)
            x, y = x + dx, y + dy

    def click(target_x, target_y):
        move(target_x, target_y)
        vm.button(True)
        vm.button(False)

    return move, click


# App focus in the folded tree and result focus in a search are distinct.
reactor_workspace = (656, 211, 0xC44E3A)
reactor_result = (656, 185, 0xC44E3A)


def exec_anomalous_uniscreen_reactor_search(vm, capture):
    # Enter is inert on no matches. Escape clears the query first.
    vm.key("r")
    capture("reactor-open", reactor_workspace)
    for key in ("z", "z", "ret"):
        vm.key(key)
    capture("reactor-empty", (656, 185, 0x2A2826), (656, 211, 0x2A2826))
    vm.key("esc")
    capture("reactor-clear", reactor_workspace)
    for key in "poi":
        vm.key(key)
    capture("reactor-pointer", reactor_result)
    vm.key("ret")
    # Pointer's angled sides and Session's free-standing dial are distinct.
    capture("reactor-placed", first_card, (113, 221, 0xBDBAB6), session_caption,
            (491, 199, 0x3F2D29), (62, 589, 0x29312E), (470, 215, 0xA74736),
            (83, 572, 0x8D3F31), (491, 589, 0xB74B39))
    vm.key("ctrl", "z", frames=2)
    capture("reactor-undo", first_card, (142, 216, 0xBCB9B6), session_caption,
            (491, 199, 0xB94B39), (62, 589, 0x964133))


def exec_anomalous_uniscreen_check_reactor(vm):
    vm.frame()
    exec_anomalous_uniscreen_reactor_search(vm, vm.screen)
    move, click = exec_anomalous_uniscreen_pointer(vm)
    workspace = (first_card, (142, 216, 0xBCB9B6), session_caption)
    inputs = ((113, 221, 0xBDBAB6), (587, 216, 0xCECBC6))
    normal = (491, 589, 0xB74B39)
    wider = (501, 587, 0xB74B39)
    preview = ((459, 365, 0xC44E3A), (715, 181, 0xC24D3A))

    def keys(*sequence):
        for key in sequence:
            vm.key(key)

    # Enter opens the Input branch. Only its Default leaf applies the
    # pair, and the active desk remains Workspace.
    keys("r", "down", "ret", "down", "ret")
    vm.screen("reactor-input", workspace_tab, *inputs)
    # The clipped corner is canvas. A drag there must not move Pointer.
    move(488, 201)
    vm.button(True)
    move(478, 201)
    vm.button(False)
    vm.screen("reactor-cutout", first_card, *inputs)
    vm.key("r")
    click(780, 211)
    vm.screen("reactor-expanded", reactor_workspace, (708, 246, 0xE8E5E0))
    vm.key("left")
    vm.screen("reactor-folded", reactor_workspace, (708, 246, 0x2A2826))
    vm.key("esc")
    vm.screen("reactor-header", workspace_tab, *inputs)

    # Drag out and back onto the original folded header to cancel. A free
    # drop at (480,365) moves the two origins to (30,166) and (500,166).
    vm.key("r")
    move(780, 211)
    vm.button(True)
    move(580, 280)
    move(780, 211)
    vm.button(False)
    vm.screen("reactor-invalid", reactor_workspace)
    vm.key("esc")
    vm.screen("reactor-cancel", workspace_tab, *inputs)
    vm.key("r")
    vm.button(True)
    move(480, 365)
    vm.screen("reactor-preview", *preview)
    vm.button(False)
    vm.screen("reactor-drop", (33, 166, 0x913F30), (110, 187, 0xB3B0AD),
              (715, 181, 0x403D3A), (679, 393, 0x8E8984))
    vm.key("ctrl", "z", frames=2)
    vm.screen("reactor-drop-undo", workspace_tab, *inputs)

    # Save a real resize, reapply Default, then find that layout by name.
    keys("r", "right", "down", "ret")
    vm.screen("reactor-workspace", *workspace, normal)
    vm.key("shift", "right", frames=2)
    keys("r", "right", "down", "down", "down", "ret")
    vm.key("ret")  # Reject an empty name.
    vm.screen("reactor-naming", (676, 211, 0xC44E3A), (838, 324, 0x413F3C))
    keys(*"nova", "ret")
    vm.screen("reactor-named", (695, 369, 0xC44E3A))
    vm.key("esc")
    vm.screen("reactor-saved", *workspace, wider)
    keys("r", "right", "down", "ret")
    vm.screen("reactor-default", *workspace, normal)
    keys("r", "right", "down", "down", "down", "down", "ret", *"bay", "spc", "2", "ret")
    vm.screen("reactor-second-name", (695, 408, 0xC44E3A))
    vm.key("ctrl", "ret", frames=2)
    vm.screen("reactor-overwrite", (676, 211, 0xC44E3A), (838, 324, 0xC24D3A))
    keys("esc", "esc")
    keys("r", *"nova")
    vm.screen("reactor-find-layout", reactor_result)
    vm.key("ret")
    vm.screen("reactor-recall", *workspace, wider)
    vm.key("ctrl", "z", frames=2)
    vm.screen("reactor-recall-undo", *workspace, normal)

    # A focus-only placement must leave the pending redo intact. Cover
    # both a tool dropped on itself and a reapplication of the same pair.
    keys("r", *"ses")
    move(780, 185)
    vm.button(True)
    move(780, 345)
    vm.button(False)
    vm.screen("reactor-same-tool", session_selected)
    vm.key("ctrl", "y", frames=2)
    vm.screen("reactor-same-tool-redo", *workspace, wider)
    vm.key("ctrl", "z", frames=2)
    keys("right", "r", "right", "down", "ret")
    vm.key("ctrl", "y", frames=2)
    vm.screen("reactor-same-layout-redo", *workspace, wider)
    keys("r", *"bay", "spc", "2", "ret")
    vm.screen("reactor-second-recall", *workspace, normal)
    vm.key("left")

    # Up cancels capture without moving focus. The delayed button release
    # must leave the folded app and both original cards available.
    vm.key("r")
    move(780, 211)
    vm.button(True)
    move(480, 365)
    vm.screen("reactor-abort-preview", *preview)
    vm.key("up")
    vm.button(False)
    vm.screen("reactor-key-abort", reactor_workspace)

    # Travel nine pixels while the toolbox still covers the top of the
    # dial. At ten pixels the desktop takes over and previews the drop.
    keys(*"poi")
    move(747, 195)
    vm.button(True)
    move(747, 204)
    vm.screen("reactor-tool-held", reactor_result)
    move(747, 205)
    vm.screen("reactor-tool-preview", (532, 365, 0xC44E3A))
    move(747, 345)
    vm.button(False)
    vm.screen("reactor-tool-drop", (142, 216, 0xBCB9B6), (583, 221, 0xD6D3CE),
              (535, 195, 0xB84B38))
    vm.key("ctrl", "z", frames=2)
    vm.screen("reactor-tool-undo", *workspace, normal)

    keys("r", "down", "right", "down", "down")
    vm.key("ret", frames=card_frames)
    split = (workspace_tab, (67, 357, 0x954132), (50, 398, 0x3A3936))
    vm.screen("reactor-input-split", *split)

    # The Desks group folds independently. Its leaves switch tabs without
    # applying an app or replacing the split on the original desk.
    keys("r", "down", "down", "ret")
    vm.screen("reactor-desks-folded", (656, 312, 0xC44E3A), (708, 360, 0x2A2826))
    vm.key("ret")
    vm.screen("reactor-desks-open", (656, 312, 0xC44E3A), (708, 360, 0xC44E3A))
    keys("esc", "r", "down", "down", "down", "down", "ret")
    vm.screen("reactor-input-desk", (518, 31, 0xAA4635), *inputs, normal)
    vm.key("r")
    vm.screen("reactor-input-focus", (656, 257, 0xC44E3A))
    keys("down", "down", "ret")
    vm.screen("reactor-workspace-desk", *split)


def exec_anomalous_uniscreen_check_atom_surfaces(vm):
    def keys(*sequence):
        for key in sequence:
            vm.key(key)

    def region(frame, left, top, right, bottom):
        return b"".join(frame[(y * 1024 + left) * 3:(y * 1024 + right) * 3]
                        for y in range(top, bottom))

    def complete(name, *marks):
        # The same "Complete" label must accompany each actual change.
        frame = vm.screen(name, *marks, (432, 634, 0x94908A))
        label = region(frame, 414, 626, 486, 649)
        if sha256(label).hexdigest() != "3587dbd4baaeacc448945354f2f9a397553c7fee1b886571d3ed81f4bd940f1a":
            raise RuntimeError(f"{name} did not finish its guide")

    vm.frame()
    move, click = exec_anomalous_uniscreen_pointer(vm)
    dot = (400, 388, 0x726E68)
    original = vm.screen("atom-start", first_card, session_tick, dot)
    vm.key("f1")
    first = (272, 278, 0xC44E3A)
    second = (396, 338, 0xE8E5E0)
    vm.screen("tutor-library", first, second)
    keys(*"card")
    vm.screen("tutor-filter", first, (323, 219, 0xE8E5E0), (396, 338, 0x2A2826))
    vm.key("esc")
    vm.screen("tutor-clear", first, second)
    keys(*"card", "ret")
    vm.screen("tutor-card", dot, (451, 212, 0xC44E3A))

    # Escape first dismisses guidance. The local editor remains open and
    # the grid stays enabled until the user actually toggles the switch.
    click(466, 218)
    enabled = ((437, 405, 0xB74B39), (452, 405, 0xEEE9E7))
    focus = (76, 392, 0xB14836)
    vm.screen("tutor-card-option", focus, *enabled)
    vm.key("esc")
    vm.screen("tutor-card-cancel", (76, 392, 0x292725), (710, 12, 0x706E68), *enabled)
    vm.key("esc")
    move(512, 384)
    unchanged = vm.screen("tutor-card-return", first_card, dot)
    grid = (102, 258, 443, 490)
    if region(unchanged, *grid) != region(original, *grid):
        raise RuntimeError("leaving the guide changed Geometry")
    vm.key("f2")
    click(466, 218)
    vm.screen("tutor-card-retry", focus, *enabled)
    vm.key("ret")
    complete("tutor-card-done", (437, 405, 0xEEE9E7), (452, 405, 0x726E68))
    keys("esc", "esc")
    move(512, 384)
    vm.screen("atom-no-grid", first_card, (400, 388, 0x2A2826), (400, 470, 0x2A2826))

    # Reopening Settings preserves Display. Alt+S parks that selection and
    # shows View 2. Closing it restores the original list and clears the badge.
    keys("s", "down", "down")
    primary = ((213, 312, 0xC44E3A), (648, 19, 0x272523))
    rows = (212, 160, 452, 443)
    selected = region(vm.screen("settings-primary", *primary), *rows)
    vm.key("s")
    if region(vm.screen("settings-reused", *primary), *rows) != selected:
        raise RuntimeError("reopening Settings lost the current selection")
    vm.key("alt", "s", frames=2)
    vm.screen("settings-alternate", (213, 184, 0xB74A37), (648, 19, 0xBEBCB7))
    vm.key("esc")
    if region(vm.screen("settings-restored", *primary), *rows) != selected:
        raise RuntimeError("closing the alternate lost the primary Settings page")
    vm.key("esc")
    vm.screen("settings-closed", first_card, session_tick)

    vm.key("f3")
    vm.screen("tutor-display", *primary, (211, 311, 0xC44E3A))
    vm.key("ret")
    complete("tutor-display-done", (224, 185, 0xB94B38), (213, 548, 0xBC4C38))
    keys("esc", "esc", "f4")
    vm.screen("tutor-shortcuts", (211, 246, 0xBF4D39))
    vm.key("ret")
    vm.screen("tutor-choose", (211, 180, 0xB64A37))
    keys("up", "up", "ret")
    drawer = (213, 580, 0xB74A37)
    listening = (211, 576, 0xB74A37)
    vm.screen("tutor-listening", drawer, listening)
    vm.key("s")
    vm.screen("tutor-conflict", drawer, listening, conflict_ink, (334, 673, 0xD1CEC9))
    vm.key("j")
    complete("tutor-remapped", drawer, (789, 587, 0xD9D6D1))
    keys("esc", "esc", "d")
    vm.screen("tutor-old-key", first_card, (1017, 575, 0x77746F))
    vm.key("j", frames=5)
    vm.screen("tutor-new-key", (748, 512, 0xC04D39))

    # Keyboard must search the live bindings and open the matching editor.
    keys("esc", "tab", "right")
    vm.key("ctrl", "f", frames=2)
    vm.screen("atom-find", (518, 31, 0xAA4635), (845, 240, 0xAF4837))
    keys(*"key", "spc", "j")
    vm.screen("atom-key-j", (595, 222, 0xD9D6D1), (600, 266, 0xD9D6D1))
    vm.key("ret")
    vm.screen("atom-drawer-edit", drawer, (268, 583, 0xBE4C39), (789, 587, 0x33312E))


def exec_anomalous_uniscreen_check_permissions(vm):
    def keys(*sequence):
        for key in sequence:
            vm.key(key)

    def dial(name, mode, *marks):
        # Sample the rendered source label independently of the live count.
        # A denial must replace the number with "Access off" on the dial.
        frame = vm.screen(name, session_selected, *marks, quiet=True)
        labels = {
            "off": (700, 385, 793, 406, "b9ff1ad002812aaf36c9b4487bee44d93b0ceb6c76f48dc2dabeed7d4bda3ff4"),
            "draw": (701, 353, 794, 369, "1860bdf00ba6de0263b7ffb1386cab9b29703bf2c5bf3e71936ccfbcbc6fa7d5"),
            "layers": (701, 353, 794, 369, "e7858a5936db9695e9128dc4cfe7fd1c7450d09127e2e573a3fbbfeef82a6089"),
        }
        left, top, right, bottom, expected = labels[mode]
        label = bytes(frame[(y * 1024 + x) * 3] >= 100
                      for y in range(top, bottom) for x in range(left, right))
        number = any(frame[(y * 1024 + x) * 3] >= 180
                     for y in range(379, 411) for x in range(706, 788))
        if sha256(label).hexdigest() != expected or number != (mode != "off"):
            raise RuntimeError(f"{name} expected {mode} on the Session dial")

    vm.frame()
    move, click = exec_anomalous_uniscreen_pointer(vm)
    vm.screen("permissions-start", first_card, session_tick)
    click(747, 299)
    vm.screen("permissions-events", (300, 334, 0xC44E3A))
    vm.key("right")
    vm.screen("permissions-draw-source", (508, 334, 0xC44E3A))
    vm.key("esc")
    dial("permissions-draw-blocked", "off")
    move(512, 384)
    dial("permissions-draw-retry", "off")

    # Selecting a source cannot grant access. Use a new input to sample
    # the last completed frame after explicitly allowing frame data.
    data = (537, 294, 0xE8E5E0)
    workflows = (662, 298, 0xE8E5E0)
    blocked = ((437, 499, 0xE8E5E0), (430, 496, 0x1C1A18))
    allowed = ((437, 499, 0x1C1A18), (430, 496, 0xE8E5E0))
    vm.key("p")
    vm.screen("permissions-data", data, *blocked)
    vm.key("y")
    vm.screen("permissions-allow", data, *allowed)
    vm.key("esc")
    move(505, 384)
    dial("permissions-draw", "draw")
    click(747, 299)
    vm.key("right")
    vm.screen("permissions-layer-source", (688, 334, 0xC44E3A))
    vm.key("esc")
    move(512, 384)
    dial("permissions-layers", "layers")
    vm.key("p")
    vm.screen("permissions-data-retained", data, *allowed)
    vm.key("n")
    vm.screen("permissions-revoke", data, *blocked)
    vm.key("esc")
    dial("permissions-layers-blocked", "off")

    # The exact same name and layout should publish only on the allowed
    # attempt. Reopening Permissions or typing a draft cannot publish it.
    applied = "workspace.views_applied"
    draft = ((676, 211, 0xC44E3A), (697, 225, 0xE8E5E0))
    keys("p", "down")
    vm.screen("permissions-workflows", workflows, *allowed)
    vm.key("n")
    vm.screen("permissions-read-only", workflows, *blocked)
    vm.key("esc")
    vm.key("ctrl", "ret", frames=2)
    keys(*"iris")
    vm.screen("permissions-draft", *draft)
    vm.key("ret")
    vm.screen("permissions-refused", *draft, (680, 269, 0xC44E3A), quiet=True)
    if applied in vm.log.read_text():
        raise RuntimeError("blocked workbench edit was published")
    keys("esc", "p", "down")
    vm.screen("permissions-still-locked", workflows, *blocked)
    vm.key("y")
    vm.screen("permissions-editable", workflows, *allowed)
    vm.key("esc")
    vm.key("ctrl", "ret", frames=2)
    keys(*"iris")
    vm.screen("permissions-retry", *draft)
    if applied in vm.log.read_text():
        raise RuntimeError("allowing edits published an unconfirmed draft")
    vm.key("ret")
    saved_frame = vm.count
    dial("permissions-saved", "off", (37, 46, 0x989491))
    # A frame can be acknowledged before its COM1 publication finishes.
    # Wait for the next frame, checking that granting writes left reads off.
    vm.key("p")
    vm.screen("permissions-read-still-blocked", data, *blocked)
    # The Workspace project is slot four. The other five slots stay empty.
    records = [json.loads(line) for line in vm.log.read_text().splitlines() if applied in line]
    iris = 9 | 18 << 6 | 9 << 12 | 19 << 18
    if len(records) != 1 or records[0]["sequence"] != saved_frame:
        raise RuntimeError(f"unexpected workbench publication {records}")
    words = records[0]["views"]
    if len(words) != 24 or not all(words[16:18]) or words[18] != iris or any(words[:16] + words[19:]):
        raise RuntimeError(f"unexpected workbench publication {records}")


def exec_anomalous_uniscreen_check_resize(vm):
    vm.frame()
    move, click = exec_anomalous_uniscreen_pointer(vm)
    original = (491, 589, 0xB74B39)
    small = (381, 501, 0xB74B39)
    wider = (391, 511, 0xB74B39)
    input_minimum = (766, 421, 0xB84B38)
    # A focus mark, the southeast grip and the two pixels straddling the rim
    # distinguish exact sizes even if the centre moves by less than a tick.
    minimum = ((649, 210, 0xB84B39), (717, 373, 0x817E78),
               (649, 416, 0x2B2826), (649, 417, 0x322A26))
    centre = (512, 384)

    def left_card(frame):
        # Session counts input. Compare only Geometry with the cursor back
        # in its original place, including the outline and live readings.
        return b"".join(frame[(y * 1024 + 62) * 3:(y * 1024 + 492) * 3]
                        for y in range(195, 593))

    before = vm.screen("resize-default", first_card, original)
    move(480, 581)
    vm.screen("resize-cursor", (480, 581, 0xD0CDC9))
    vm.button(True)
    move(370, 493)
    vm.screen("resize-preview", first_card, (381, 501, 0xB84C39), (370, 493, 0xD0CDC9))
    vm.button(False)
    move(*centre)
    after = vm.screen("resize-drop", first_card, small)
    # A stationary grip press must preserve the previous edit.
    click(370, 493)
    move(*centre)
    vm.key("ctrl", "z", frames=2)
    restored = vm.screen("resize-undo", first_card, original)
    if left_card(restored) != left_card(before):
        raise RuntimeError("undo did not restore the full Geometry card")
    vm.key("ctrl", "y", frames=2)
    redone = vm.screen("resize-redo", first_card, small)
    if left_card(redone) != left_card(after):
        raise RuntimeError("redo did not reproduce the resized Geometry card")
    vm.key("shift", "down", frames=2)
    vm.screen("resize-taller", first_card, (381, 511, 0xB74B39))
    vm.key("shift", "right", frames=2)
    vm.screen("resize-wider", first_card, wider)
    move(380, 503)
    vm.button(True)
    move(651, 694)
    vm.screen("resize-overlap", first_card, (662, 702, 0xA44535))
    vm.key("esc")
    vm.button(False)
    move(*centre)
    vm.screen("resize-cancel", first_card, wider)
    # Shrink the other card beyond the minimum. Its origin stays fixed
    # and a release outside the card still commits the clamped preview.
    # The grip follows the southeast rim, inside the inscribed square.
    move(870, 517)
    vm.screen("resize-dial-grip", (870, 517, 0xD0CDC9))
    vm.button(True)
    move(488, 230)
    vm.button(False)
    move(*centre)
    vm.screen("resize-session", session_canvas, *minimum)
    vm.key("tab")
    vm.screen("resize-input-default", first_card, original)
    for start, end in (((480, 581), (200, 320)), ((950, 581), (700, 280))):
        move(*start)
        vm.button(True)
        move(*end)
        vm.button(False)
    move(*centre)
    vm.screen("resize-input-compact", (518, 31, 0xAA4635), input_minimum)
    vm.key("tab")
    vm.key("ctrl", "z", frames=2)
    vm.screen("resize-peer-undo", wider, session_tick)
    vm.key("ctrl", "y", frames=2)
    vm.screen("resize-peer-redo", *minimum)
    vm.key("ret", frames=card_frames)
    vm.key("shift", "left", frames=2)
    vm.screen("resize-stage", (512, 109, 0xB14937), (512, 687, 0x292725))
    vm.key("h", frames=card_frames)
    vm.screen("resize-home", *minimum)
    move(712, 373)
    vm.button(True)
    move(1023, 767)
    vm.screen("resize-clamp", (774, 226, 0xB74A39), (931, 601, 0x8B3E30))
    vm.button(False)
    move(*centre)
    limit = ((774, 226, 0xB64B39), (931, 601, 0x6D6A66),
             (1007, 454, 0x282523), (1008, 454, 0x2D2724))
    vm.screen("resize-limit", *limit)
    vm.key("h", frames=card_frames)
    vm.key("esc", frames=card_frames)
    vm.screen("resize-released", *limit)
    # A late release after switching desks must affect neither desk.
    move(927, 606)
    vm.button(True)
    move(881, 566)
    vm.key("tab")
    vm.button(False)
    move(*centre)
    vm.screen("resize-switch", (518, 31, 0xAA4635), input_minimum)
    vm.key("tab")
    vm.screen("resize-switch-back", workspace_tab, *limit)
    # The left card is smaller. The selected right card reaches the limit.
    exec_anomalous_uniscreen_display(
        vm, "display-resized", (241, 225, 0x94908A), (301, 284, 0x96928C),
        (329, 225, 0xC44E3A), (418, 320, 0xC44E3A))


def exec_anomalous_uniscreen_check_divider(vm):
    vm.frame()
    move, click = exec_anomalous_uniscreen_pointer(vm)
    # Track Geometry's selected corner and the Session focus bar.
    # Clear the divider, the pointer and the live event count.
    across = ((495, 78, 0xAB4735), (768, 167, 0x3F3C38))
    wider = ((559, 78, 0xAA4736), (800, 200, 0x3F3B38))
    stepped = ((569, 78, 0xAA4736), (805, 204, 0x3F3B38))
    down = ((50, 377, 0xA14434), (512, 413, 0x403E3B))
    limit = ((50, 451, 0x9F4434), (512, 487, 0x403E3B))

    click(239, 16)
    vm.frame(card_frames - 1)
    move(517, 398)
    vm.screen("divider-across", *across, (512, 365, 0xC44E3A), (525, 398, 0xE8E5E0))
    # Start five pixels off centre. Only the horizontal displacement counts.
    vm.button(True)
    move(581, 441)
    vm.screen("divider-preview", *wider, (576, 365, 0xC44E3A))
    vm.button(False)
    vm.screen("divider-drop", *wider)
    vm.key("h", frames=card_frames)
    vm.screen("divider-home", first_card, (491, 589, 0xB74B39))
    vm.key("h", frames=card_frames)
    vm.screen("divider-restored", *wider)
    # A stationary grab must leave the last resize available for undo.
    click(581, 441)
    vm.key("ctrl", "z", frames=2)
    vm.screen("divider-undo", *across)
    vm.key("ctrl", "y", frames=2)
    vm.screen("divider-redo", *wider)
    vm.key("shift", "right", frames=2)
    vm.key("shift", "down", frames=2)
    vm.screen("divider-step", *stepped)
    vm.button(True)
    move(470, 441)
    vm.key("tab")
    vm.button(False)
    vm.screen("divider-switch", (518, 31, 0xAA4635), first_card)
    vm.key("tab")
    vm.screen("divider-switch-back", workspace_tab, *stepped, (586, 392, 0x96928C))

    click(265, 16)
    vm.frame(card_frames - 1)
    move(512, 392)
    vm.screen("divider-down", *down, (490, 388, 0xC44E3A), (512, 400, 0xE8E5E0))
    vm.button(True)
    move(531, 502)
    vm.screen("divider-limit", *limit, (512, 462, 0xC44E3A))
    vm.key("esc")
    vm.button(False)
    vm.screen("divider-cancel", *down)
    move(512, 392)
    vm.button(True)
    move(512, 435)
    # Queue the last 67 pixels and release in a single QMP request.
    # The guest can acknowledge them in one or two frames.
    vm.command("input-send-event", events=[
        {"type": "rel", "data": {"axis": "y", "value": 67}},
        {"type": "btn", "data": {"button": "left", "down": False}}])
    vm.frame()
    vm.screen("divider-outside-release", *limit, (512, 462, 0x96928C), quiet=True)
    vm.key("shift", "up", frames=2)
    raised = ((50, 441, 0xA04534), (512, 477, 0x403E3B))
    vm.screen("divider-up", *raised)
    # Choosing the current orientation again centres both panes. It is
    # a stage edit, so undo restores the keyboard-adjusted split.
    vm.motion(0, -67)  # Return to the position tracked by move() before the raw packet.
    click(265, 16)
    # The cursor has left the centre line. Its backdrop glow no longer
    # contributes to the translucent dial at x=512.
    vm.screen("divider-centred", down[0], (512, 413, 0x3F3D3A))
    vm.key("ctrl", "z", frames=2)
    vm.screen("divider-before-centre", raised[0], (512, 477, 0x3F3D3B))
    vm.key("esc", frames=card_frames)
    vm.screen("divider-closed", first_card, (491, 589, 0xB74B39))


def exec_anomalous_uniscreen_check_shortcuts(vm):
    def keys(*sequence):
        for key in sequence:
            vm.key(key)

    vm.frame()
    _, click = exec_anomalous_uniscreen_pointer(vm)
    drawer_row = (213, 580, 0xB74A37)
    default = (786, 584, 0xD1CEC9)
    unbound = (758, 585, 0x918D87)
    confirm = (734, 669, 0xAF4836)
    keys("s", "down", "ret", "up", "up", "ret", "s")
    vm.screen("keys-owner", drawer_row, conflict_ink, (341, 672, 0xD3D0CB))
    vm.key("ctrl", "shift", "p", frames=3)
    vm.screen("keys-reserved", drawer_row, (316, 672, 0xB24836))
    vm.key("ctrl", "shift", "1", frames=3)
    vm.screen("keys-chord", drawer_row, (752, 585, 0x928E88), (789, 586, 0xCBC8C4),
              (544, 587, 0x96928C))
    keys("esc", "d", "1")
    vm.key("ctrl", "1", frames=2)
    vm.screen("keys-wrong-mods", workspace_tab, first_card)
    vm.key("ctrl", "shift", "1", frames=7)
    vm.screen("keys-dispatch", (748, 512, 0xC04D39))
    keys("esc", "s", "down", "ret", "slash", "k", "e", "y", "spc", "1")
    vm.screen("keys-digit", palette_selection, (606, 190, 0x96928C), (643, 194, 0xD7D4CF))
    keys("ret", "delete")
    vm.screen("keys-clear", drawer_row, unbound, (563, 589, 0xDCD9D4))
    keys("slash", *"unbound")
    vm.screen("keys-unbound", palette_selection, (639, 190, 0x96928C))
    # Give D to motion. Resetting Drawer may not displace that owner.
    keys("esc", "up", "ret", "d", "down")
    vm.key("ctrl", "backspace", frames=2)
    blocked = vm.screen("keys-blocked", unbound, conflict_ink, (786, 550, 0xD6D3CF))
    owner = bytes(blocked[(y * 1024 + x) * 3] >= 156
                  for y in range(659, 687) for x in range(300, 550))
    if sha256(owner).hexdigest() != "0cec731b3e982c7f3d37f4372dba4ccfd8ea0ea6b993b18344950b61f0455d03":
        raise RuntimeError("reset conflict must identify Enable canvas motion")
    # Repeated Enter cannot commit. Escape and Cancel preserve both edits.
    keys("down", "ret", "ret")
    vm.screen("keys-confirm", confirm, unbound)
    keys("esc")
    vm.screen("keys-escape", unbound, (364, 673, 0x8B8782))
    click(309, 619)
    click(596, 672)
    vm.screen("keys-cancel", unbound, (364, 673, 0x8B8782))
    keys("ret", "y")
    vm.screen("keys-reset", (786, 584, 0xD0CDC9), (786, 555, 0xD1CFCA))
    keys("up", "ret")
    vm.key("alt", "shift", "slash", frames=3)
    keys("slash", "k", "e", "y", "spc", "slash")
    vm.screen("keys-slash", palette_selection, (589, 189, 0x95918B), (642, 192, 0xD2CFCB))
    keys("esc")
    vm.key("ctrl", "backspace", frames=2)
    vm.screen("keys-restore", drawer_row, default)
    click(333, 586)
    click(618, 586)
    vm.screen("keys-click-clear", unbound)
    click(544, 586)
    vm.screen("keys-click-restore", default)
    # Clearing the palette leaves the fixed chord usable during exploration.
    click(300, 420)
    keys("delete", "esc")
    vm.key("ctrl", "k", frames=2)
    vm.screen("keys-no-palette", workspace_tab, first_card)
    keys("slash")
    vm.key("ctrl", "shift", "p", frames=3)
    vm.screen("keys-recovery", palette_edge, palette_selection)
    keys(*"reset", "ret")
    vm.screen("keys-palette-confirm", confirm)
    click(732, 672)
    keys("esc")
    vm.key("ctrl", "k", frames=2)
    vm.screen("keys-restored-palette", palette_edge, palette_selection)


def exec_anomalous_uniscreen_check_shortcut_capacity(vm):
    # Replace Session's live counter with Pointer so the pixels behind the
    # translucent inlay agree when we return the pointer to its origin.
    vm.frame()
    move, _ = exec_anomalous_uniscreen_pointer(vm)
    for key in ("right", "r", "p", "o", "i", "ret", "s", "down", "ret"):
        vm.key(key)
    first = (213, 178, 0xB64A37)
    original = vm.screen("keys-original", first, (780, 187, 0x3F3D3A), quiet=True)
    # Render every reset target and two-modifier prefix at once.
    for i, key in enumerate("abcdefghijklm"):
        if i:
            vm.key("down")
        vm.key("ret")
        vm.key("ctrl", "shift", key, frames=3)
    vm.screen("keys-full", (213, 580, 0xB74A37), (544, 587, 0x96928C), (752, 585, 0x928E88))
    vm.key("esc")
    vm.key("slash")
    vm.key("ctrl", "shift", "h", frames=3)
    vm.screen("keys-explore-palette", palette_edge, palette_selection)
    for key in ("esc", "slash", "right", "right", "right", "right"):
        vm.key(key)
    vm.screen("keys-tip", (1003, 33, 0x863B2D), (935, 109, 0x77746F))
    vm.key("esc")
    move(1017, 575)
    vm.screen("keys-hint", (828, 560, 0x3E3C39), (918, 574, 0x827E79))
    move(512, 384)
    vm.key("ctrl", "shift", "c", frames=3)
    for key in ("down", "ret", "up", "ret", "y", "down"):
        vm.key(key)
    if vm.screen("keys-round-trip", first, quiet=True) != original:
        raise RuntimeError("shortcut reset did not reproduce the default guest frame")


def exec_anomalous_uniscreen_check_palette_pointer(vm):
    _, click = exec_anomalous_uniscreen_pointer(vm)

    vm.frame()
    vm.key("s")
    click(648, 93)
    vm.screen("find-click", (649, 169, 0xC44E3A), palette_selection)
    click(749, 570)
    vm.screen("find-click-next", (318, 491, 0x494643))
    click(661, 476)
    vm.screen("find-click-previous", palette_selection, (318, 585, 0x494643))
    click(599, 146)
    for key in "drawer":
        vm.key(key)
    vm.screen("find-drawer-both", (599, 169, 0xC44E3A), (318, 303, 0x494643))
    click(656, 146)
    vm.screen("find-drawer-one", (649, 169, 0xC44E3A), (318, 256, 0x494643))
    click(506, 193)
    vm.screen("find-click-drawer", (408, 378, 0xC44E3A))
    for _ in range(4):
        vm.key("down")
    vm.key("slash")
    for key in "atoma":
        vm.key(key)
    vm.screen("find-no-agent", (257, 183, 0x292725))
    click(824, 346)  # The empty panel closes to the original focus.
    vm.screen("find-return-slide", (520, 388, 0x96928C))


def exec_anomalous_uniscreen_check_explore(vm):
    vm.frame()
    activity = (900, 33, 0x923F30)
    primary = (768, 51, 0xA34433)
    secondary = (768, 114, 0xB04836)
    settings = (1003, 33, 0x863B2D)
    vm.key("slash")
    vm.screen("explore-activity", activity, primary)
    # Focus owns ordinary keys. Q must not return to the shell.
    vm.key("q")
    vm.screen("explore-still-active", activity, primary)
    for _ in range(4):
        vm.key("right")
    vm.screen("explore-settings", settings, primary)
    vm.key("tab")
    vm.screen("explore-personalize", settings, secondary, (768, 51, 0x3A3835))
    vm.key("ret")
    vm.screen("explore-canvas", (792, 314, 0xC44E3A), (213, 184, 0xB74A37))
    vm.key("esc")
    vm.key("slash")
    vm.key("left")
    vm.screen("explore-wiring", (855, 33, 0x974031))
    vm.key("left")  # Desktop
    vm.key("left")
    vm.screen("explore-tutor", (713, 33, 0xA44433), (587, 51, 0xAE4736))
    vm.key("left")
    vm.screen("explore-permissions", (683, 33, 0xA64534))
    for _ in range(9):
        vm.key("right")
    vm.screen("explore-wrap", (44, 33, 0x893C2E))
    vm.key("right")  # Home, Undo and Redo are disabled on a fresh desk.
    vm.screen("explore-snap", (202, 33, 0x9A4132))
    vm.key("ctrl", "k", frames=2)
    for letter in "unibar":
        vm.key(letter)
    vm.screen("explore-search", palette_edge, palette_selection)
    vm.key("ret")
    vm.screen("explore-from-search", activity, primary)
    for key in ("esc", "s", "up", "up", "ret", "left", "left", "esc", "slash", "left"):
        vm.key(key)
    vm.screen("explore-drawer", (874, 33, 0x954031))
    vm.key("tab")
    vm.key("ret")
    vm.screen("explore-drawer-settings", (406, 273, 0xC44E3A))


def exec_anomalous_uniscreen_check_hover(vm):
    vm.frame()
    settings = (1003, 33, 0x863B2D)
    option = (768, 114, 0xB04836)
    for dx, dy in ((120, -115), (120, -115), (120, -115), (120, -23), (12, 0)):
        vm.motion(dx, dy)
    before = vm.screen("hover-pending", (1004, 16, 0xFFFAF8))
    vm.frame()
    after = vm.screen("hover-settings", settings, (768, 114, 0x3D3B38), quiet=True)
    if exec_anomalous_uniscreen_event_count(before) != exec_anomalous_uniscreen_event_count(after):
        raise RuntimeError("hover counted as input")
    # Cross Reactor on the way to Personalize canvas, then cancel the press.
    vm.motion(-26, 4)
    vm.motion(-110, 90)
    vm.screen("hover-diagonal", settings, option)
    vm.button(True)
    vm.key("esc")
    vm.button(False)
    vm.screen("hover-cancelled", first_card, (1003, 33, 0x262321))
    vm.motion(120, -94)
    vm.motion(16, 0)
    vm.frame()
    vm.screen("hover-again", settings)
    vm.motion(-26, 4)
    vm.frame(2)  # Grace expires, then the newly hovered tool opens.
    reactor = (972, 33, 0x8A3C2E)
    vm.screen("hover-reactor", reactor)
    vm.motion(-80, 25)
    vm.button(True)
    vm.button(False)
    vm.screen("hover-body", reactor, first_card)
    vm.motion(-30, 65)
    vm.button(True)
    vm.motion(0, 45)
    vm.button(False)
    vm.screen("hover-released", first_card, (868, 155, 0xE8E5E0), (972, 33, 0x262321))
    vm.motion(120, -120)
    vm.motion(16, -19)
    vm.frame()
    vm.motion(-26, 4)
    vm.motion(-110, 90)
    vm.button(True)
    vm.button(False)
    vm.screen("hover-canvas", (792, 314, 0xC44E3A), (213, 184, 0xB74A37))


def exec_anomalous_uniscreen_check_drawer(vm):
    move, click = exec_anomalous_uniscreen_pointer(vm)

    def settings():
        vm.key("up")
        vm.key("ret")

    vm.frame()
    handle = (1017, 575, 0x77746F)
    vm.screen("drawer-handle", handle)
    vm.key("d", frames=5)
    vm.screen("drawer-right", (748, 512, 0xC04D39))
    settings()
    vm.screen("drawer-settings", (408, 378, 0xC44E3A), (370, 185, 0xC44E3A))
    vm.key("left")
    vm.screen("drawer-midpoint", (408, 330, 0xC44E3A), (770, 7, 0x60332A))
    vm.key("shift", "left", frames=2)
    vm.screen("drawer-upper", (406, 273, 0xC44E3A), (744, 7, 0x61332A))
    vm.key("d")
    folded = (742, 91, 0xAA4635)
    vm.screen("drawer-folded", folded, (874, 11, 0x913E30))
    # A drag beginning outside the menu dismisses it without moving the card.
    move(183, 300)
    vm.button(True)
    move(213, 333)
    vm.button(False)
    vm.screen("drawer-dismissed", first_card, (744, 7, 0x61332A))
    click(1010, 576)
    vm.screen("drawer-old-edge", first_card)
    click(874, 16)
    vm.screen("drawer-tray", folded)
    # The first item and the bar icon share a command, but a press on
    # one cannot complete on the other.
    move(854, 96)
    vm.button(True)
    move(978, 16)
    vm.button(False)
    vm.screen("drawer-crossed", folded)
    settings()
    move(475, 361)
    vm.button(True)
    move(230, 409)
    vm.button(False)
    vm.screen("drawer-drag", (224, 385, 0xC44E3A), (719, 316, 0xC44E3A))
    vm.key("d", frames=5)
    vm.screen("drawer-left", (0, 452, 0x9F4332), (12, 513, 0x9D4233))
    vm.key("esc")
    click(14, 576)
    vm.frame(4)
    vm.screen("drawer-left-click", (0, 452, 0x9F4332), (12, 513, 0x9D4233))
    settings()
    click(352, 269)
    vm.screen("drawer-top", (516, 180, 0xC44E3A), (406, 273, 0xC44E3A), (744, 7, 0x61332A))
    click(352, 453)
    vm.screen("drawer-bottom-settings", (662, 180, 0xC44E3A), (316, 400, 0xC44E3A))
    move(657, 316)
    vm.button(True)
    move(782, 316)
    vm.screen("drawer-slider", (408, 400, 0xC44E3A))
    move(657, 316)
    vm.button(False)
    for key in ("down", "ret"):
        vm.key(key)
    vm.screen("drawer-no-slide", (745, 415, 0x413F3C))
    vm.key("d")
    vm.screen("drawer-bottom", (368, 517, 0xC04D39), (380, 572, 0xC04D39))
    if vm.presented() != vm.count:
        raise RuntimeError("unexpected frames with drawer animation off")
    vm.key("tab")
    vm.screen("drawer-switched", (518, 31, 0xAA4635), (512, 761, 0x7F7B76))
    vm.key("tab")
    for key in ("s", "down", "ret", "up", "up", "ret", "m"):
        vm.key(key)
    vm.screen("drawer-conflict", (213, 580, 0xB74A37), conflict_ink)
    for key in ("j", "esc", "d"):
        vm.key(key)
    vm.screen("drawer-unbound", (512, 761, 0x7F7B76), workspace_tab)
    vm.key("j")
    vm.screen("drawer-remapped", (380, 572, 0xC04D39))
    # Activate a real drawer row over the desk, then reopen settings via search.
    click(469, 654)
    vm.screen("drawer-canvas", (792, 314, 0xC44E3A), (213, 184, 0xB74A37))
    vm.key("esc")
    vm.key("ctrl", "k", frames=2)
    for key in "drawer":
        vm.key(key)
    vm.screen("drawer-commands", palette_edge, palette_selection)
    vm.key("down")
    vm.key("ret")
    vm.screen("drawer-preferences", (316, 400, 0xC44E3A), (745, 415, 0x413F3C))
    vm.key("esc")
    vm.key("ctrl", "k", frames=2)
    for key in ("k", "e", "y", "spc", "d"):
        vm.key(key)
    vm.screen("drawer-unused-key", palette_edge, (257, 183, 0x292725))
    vm.key("backspace")
    vm.key("j")
    vm.screen("drawer-lookup", palette_edge, palette_selection)
    vm.key("ret")
    vm.screen("drawer-from-key", (380, 572, 0xC04D39))
    vm.key("esc")
    vm.key("q", frames=0)
    vm.wait('"reason":"task_exit"')
    vm.wait('"resources_restored":true')



def exec_anomalous_uniscreen_panel(width, height):
    return ("-global", "VGA.edid=on", "-global", f"VGA.xres={width}",
            "-global", f"VGA.yres={height}", "-global", "VGA.refresh_rate=75000")


if __name__ == "__main__":
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_palette(machine)
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_palette_pointer(machine)
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_reactor(machine)
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_atom_surfaces(machine)
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_permissions(machine)
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_shortcuts(machine)
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_resize(machine)
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_divider(machine)
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_shortcut_capacity(machine)
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_explore(machine)
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_hover(machine)
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_drawer(machine)
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_motion(machine)
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_tide(machine)
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_tune(machine)
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_card_motion(machine)
    with boot(Path(sys.argv[1]), *exec_anomalous_uniscreen_panel(1280, 800)) as machine:
        exec_anomalous_uniscreen_check_session(machine)
    with boot(Path(sys.argv[1]), "-device", "secondary-vga") as machine:
        machine.frame()
        exec_anomalous_uniscreen_check_display(machine, "dual")
    with boot(Path(sys.argv[1]), "-global", "VGA.edid=off") as machine:
        machine.frame()
        exec_anomalous_uniscreen_check_display(machine, "missing")
    with boot(Path(sys.argv[1]), *exec_anomalous_uniscreen_panel(1920, 1080)) as machine:
        machine.frame()
        # Opposite corners of each free card at 3/16 scale in the fixed output.
        exec_anomalous_uniscreen_check_display(
            machine, "wide", (241, 225, 0xC14D39), (320, 298, 0xC44E3A),
            (329, 225, 0x96928C), (408, 298, 0x96928C))
    with boot(Path(sys.argv[1])) as machine:
        exec_anomalous_uniscreen_check_layers(machine)
    print("Uniscreen guest smoke passed")
