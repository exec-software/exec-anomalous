#!/usr/bin/env python3
"""Check the ordinary Threshold image against a private, paused q35 fixture."""
import json
from pathlib import Path
import signal
import struct
import subprocess
import sys
import tempfile
import time


build = Path(__file__).resolve().parents[1] / "build"
omen = struct.Struct("<8s4IQ10IQ2I")
limit = 1 << 32
vga_bytes = 16 << 20


class refusal(Exception):
    """Only fixed reasons can leave the fixture."""


def require(condition, reason):
    if not condition:
        raise refusal(reason)


def prepare(root):
    # Freeze one image/ELF pair for both boots. Only the linked, fixed-size
    # workspace immediately after Threshold can be read through pmemsave.
    for source, name, maximum in (("anomalous.img", "disk.img", 16 << 20),
                                  ("threshold_stage_2.elf", "stage.elf", 1 << 20)):
        path = build / source
        require(path.is_file() and not path.is_symlink() and 0 < path.stat().st_size <= maximum, "build_input")
        (root / name).write_bytes(path.read_bytes())
    image = (root / "disk.img").read_bytes()
    require(len(image) == 16 << 20 and b"platform.probe.begin" not in image, "ordinary_image_required")
    options = dict(cwd=root, stderr=subprocess.DEVNULL, timeout=5)
    subprocess.run(["objcopy", "-O", "binary", "stage.elf", "stage.bin"], check=True, **options)
    stage = (root / "stage.bin").read_bytes()
    require(struct.unpack_from("<8sII", image, 512) == (b"THRESHLD", 1, 96)
            and struct.unpack_from("<Q4I", image, 512 + 24) ==
            (2, len(stage), (len(stage) + 511) // 512, 65536, 65536)
            and 0 < len(stage) <= 127 * 512 and image[1024:1024 + len(stage)] == stage, "stage_mismatch")
    symbols = subprocess.check_output(["nm", "-P", "--defined-only", "stage.elf"], text=True, **options)
    entries = [line.split() for line in symbols.splitlines() if line.startswith("boot_omen ")]
    require(len(entries) == 1 and entries[0][1] == "b", "omen_symbol")
    address = int(entries[0][2], 16)
    require(address == 65536 + ((len(stage) + 15) & ~15) and address + omen.size <= 131072, "omen_location")
    return address


def geometry(raw, display):
    require(len(raw) == omen.size, "omen_length")
    magic, version, size, drive, flags, base, pitch, width, height, bpp, *tail = omen.unpack(raw)
    require((magic, version, size, drive, flags) == (b"ANOMBOOT", 2, 88, 128, 3), "omen_schema")
    table, count, stride = tail[6:]
    require(1 <= count <= 64 and stride == 24 and 65536 <= table <= 131072 - stride * count, "map_header")
    require(24 <= bpp <= 32 and 0 < width <= 65535 and 0 < height <= 65535
            and width * ((bpp + 7) // 8) <= pitch <= 65535, "geometry")
    used = 0
    for position, bits in zip(tail[:6:2], tail[1:6:2]):
        require(1 <= bits <= 16 and position + bits <= bpp, "channel")
        mask = ((1 << bits) - 1) << position
        require(not used & mask, "overlapping_channels")
        used |= mask
    length = pitch * height
    require(0 < base <= limit - length, "identity_limit")
    require((width, height, pitch, bpp) == tuple(number(display[k]) for k in ("width", "height", "pitch", "bpp")),
            "display_mismatch")
    return base, length


def number(value):
    require(type(value) is int and value >= 0, "invalid_number")
    return value


def standard_vga(device, name, slot, kind):
    # query-pci has no header-type byte. Bind the explicitly launched
    # type-zero model by its instance, identity, slot and endpoint BAR2.
    require(device["qdev_id"] == name and device["class_info"]["class"] == kind
            and tuple(number(device[k]) for k in ("bus", "slot", "function")) == (0, slot, 0)
            and (number(device["id"]["vendor"]), number(device["id"]["device"])) == (0x1234, 0x1111),
            "vga_identity")
    regions = device["regions"]
    bars = {number(row["bar"]): row for row in regions}
    require(len(bars) == len(regions) and 0 in bars and 2 in bars
            and bars[2]["type"] == "memory" and number(bars[2]["size"]) == 4096
            and bars[2]["prefetch"] is False and bars[2]["mem_type_64"] is False, "vga_layout")
    region = bars[0]
    start, size = number(region["address"]), number(region["size"])
    require(region["type"] == "memory" and region["mem_type_64"] is False and region["prefetch"] is True
            and size == vga_bytes and start >= 256 << 20 and start % size == 0
            and start <= limit - size, "bar_assignment")
    control = number(bars[2]["address"])
    require(256 << 20 <= control <= limit - 4096 and control % 4096 == 0
            and (control + 4096 <= start or start + size <= control), "control_assignment")
    return start, size, control


def compare(raw, display, buses):
    base, length = geometry(raw, display)
    require(len(buses) == 1 and number(buses[0]["bus"]) == 0, "topology")
    devices = buses[0]["devices"]
    require(1 <= len(devices) <= 32 and all("pci_bridge" not in d for d in devices), "topology")
    displays = [d for d in devices if number(d["class_info"]["class"]) >> 8 == 3]
    require(1 <= len(displays) <= 2, "display_count")
    displays.sort(key=lambda d: number(d["slot"]))
    start, size, control = standard_vga(displays[0], "threshold-vga", 1, 0x0300)
    if len(displays) == 2:
        other, other_size, other_control = standard_vga(displays[1], "second-vga", 2, 0x0380)
        require(other != start, "duplicate_aperture")
        require(control != other_control
                and (control + 4096 <= other or control >= other + other_size)
                and (other_control + 4096 <= start or other_control >= start + size), "overlapping_assignment")
        raise refusal("ambiguous_display")
    require(start == base, "base_mismatch")
    require(base + length <= start + size, "extent_outside_bar")
    return length, size


def command(process, name, **arguments):
    process.stdin.write(json.dumps({"execute": name, "arguments": arguments}).encode() + b"\n")
    process.stdin.flush()
    for _ in range(16):
        reply = json.loads(process.stdout.readline(256 << 10))
        if "return" in reply:
            return reply["return"]
        require("event" in reply, "qmp_failure")
    raise refusal("qmp_event_limit")


def serial(log):
    with log.open("rb") as stream:
        data = stream.read(65537)
    require(len(data) <= 65536 and b'"level":"fatal"' not in data, "guest_log")
    return data


def boot_display(transcript):
    records = [json.loads(line) for line in transcript.splitlines() if line.startswith(b"{")]
    displays = [r for r in records if r.get("event") == "boot.display.ready"]
    ready = [r for r in records if r.get("event") == "boot.ready"]
    require(len(displays) == len(ready) == 1 and ready[0]["framebuffer"] is True
            and displays[0]["schema"] == ready[0]["schema"] == 1, "boot_display")
    return displays[0]


def boot(root, address, dual):
    extra = ["-device", "secondary-vga,id=second-vga,addr=2,vgamem_mb=16"] if dual else []
    args = ["qemu-system-x86_64", "-nodefaults", "-no-user-config", "-machine", "q35,accel=tcg",
            "-m", "256M", "-display", "none", "-nic", "none", "-monitor", "none", "-qmp", "stdio",
            "-serial", "file:boot.log", "-no-reboot", "-no-shutdown",
            "-drive", "file=disk.img,format=raw,snapshot=on,if=ide,index=0",
            "-device", "VGA,id=threshold-vga,addr=1,vgamem_mb=16", *extra]
    log = root / "boot.log"
    log.unlink(missing_ok=True)
    with subprocess.Popen(args, cwd=root, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL) as process:
        try:
            signal.alarm(20)
            require("QMP" in json.loads(process.stdout.readline(4096)), "qmp_greeting")
            command(process, "qmp_capabilities")
            while True:
                require(process.poll() is None, "guest_exited")
                if log.exists() and any(b'"event":"boot.ready"' in line for line in serial(log).split(b"\n")[:-1]):
                    break
                time.sleep(0.03)
            command(process, "stop")
            status = command(process, "query-status")
            require(status["status"] == "paused" and status["running"] is False, "guest_running")
            display = boot_display(serial(log))
            buses = command(process, "query-pci")
            name = "dual.bin" if dual else "single.bin"
            command(process, "pmemsave", val=address, size=omen.size, filename=name)
            return compare((root / name).read_bytes(), display, buses)
        finally:
            signal.alarm(0)
            process.kill()
            process.wait(timeout=3)


def timeout(*_):
    raise refusal("guest_timeout")


def main():
    signal.signal(signal.SIGALRM, timeout)
    with tempfile.TemporaryDirectory(prefix="threshold-aperture-") as directory:
        root = Path(directory)
        address = prepare(root)
        length, size = boot(root, address, False)
        try:
            boot(root, address, True)
        except refusal as error:
            if str(error) != "ambiguous_display":
                raise
        else:
            raise refusal("dual_display_accepted")
    print(json.dumps({"schema": 1, "event": "threshold.aperture.fixture", "profile": "q35-standard-vga",
                      "framebuffer_bytes": length, "bar0_bytes": size, "exact_base": True,
                      "contained": True, "dual_rejected": True, "scanout_owner_verified": False}))


if __name__ == "__main__":
    try:
        main()
    except refusal as error:
        sys.exit(f"Threshold aperture refused ({error})")
    except (OSError, ValueError, TypeError, KeyError, IndexError, struct.error, subprocess.SubprocessError):
        sys.exit("Threshold aperture refused (invalid fixture or tool failure)")
