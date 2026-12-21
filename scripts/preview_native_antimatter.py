#!/usr/bin/env python3
"""Preview the native Antimatter conversation reader on Linux.

Build with 'cargo xtask build-native-renderer-baseline'. Supply the two pinned
Matrix packages with --fixtures DIR or ANOMALOUS_NATIVE_RENDERER_BASELINE_FIXTURES.
The trusted local boot image is checked for Threshold integrity and the baseline
profile, not authenticated. No network adapter or host renderer is used.
"""

import argparse
from contextlib import ExitStack
from hashlib import sha256
import json
import os
from pathlib import Path
import resource
import socket
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

from antimatter_baseline_volume import encrypted_volume


repo = Path(__file__).resolve().parents[1]
packages = {
    "conversations.re": ("conversation", 53_521,
                         "981b150b3d9a3f59fd77ef611c4413a146403fb56bab579f75f74dfacf591f89"),
    "save.re": ("save", 129_328,
                "6aad5a4bfc0ebd9e7253b95e199e55e360fc0c54221b0c27d6aea394e604e723"),
}
open_session, close_session = 0xfffffffe, 0xffffffff
load, save = 5, 6
empty = {"activeThreadId": None, "drafts": {}, "pinned": [], "revision": 0,
         "threads": [], "version": 1}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sample():
    def thread(name, title, created, *messages):
        return {"id": name, "title": title, "createdAt": created,
                "messages": [{"role": "assistant" if i % 2 else "user", "content": text}
                             for i, text in enumerate(messages)]}

    return {
        **empty,
        "activeThreadId": "welcome",
        "threads": [
            thread("welcome", "First steps", 2,
                   "What am I looking at?",
                   "This is the Antimatter reader in Anomalous. These are sample messages.",
                   "How do I switch chats?",
                   "Press Down to open the second conversation. Press Up to come back.",
                   "Can I scroll?",
                   "Yes. Press Page Down to read the rest of this conversation. "
                   "Use Page Up to return here.",
                   "Can I type a reply?",
                   "This preview is read only. The box below shows a draft saved with the chat."),
            thread("notes", "Field notes", 1,
                   "What should we bring on the hike?",
                   "Pack water, a trail map and a pencil. The lookout is a good place to sketch.",
                   "Which trail reaches the lookout?",
                   "Take the ridge path past the old stone wall. Turn left at the pine grove."),
        ],
        "drafts": {"notes": {"text": "Check the weather before we set out.", "attachments": []}},
    }


def checked_file(path, size):
    with path.open("rb") as stream:
        data = stream.read(size + 1)
    require(len(data) == size, f"Unexpected size for {path.name}.")
    return data


def check_boot(image):
    # Use the same manifest offsets and FNV-1a checks as Threshold. A fresh
    # build can relink the kernel without changing the pinned Matrix editions.
    def check_sum(data, expected):
        value = 0x811c9dc5
        for byte in data:
            value = ((value ^ byte) * 0x01000193) & 0xffffffff
        require(value == expected, "Threshold image checksum mismatch.")

    header = image[512:608]
    require(image[510:512] == b"\x55\xaa" and header[:8] == b"THRESHLD"
            and struct.unpack_from("<II", header, 8) == (1, 96), "Expected a Threshold image.")
    check_sum(header[20:], struct.unpack_from("<I", header, 16)[0])
    stage, size, count = struct.unpack_from("<QII", header, 24)
    start, length, _, sectors = struct.unpack_from("<QIII", header, 56)
    require(stage == 2 and 0 < count <= 127 and count == (size + 511) // 512
            and start == stage + count and 0 < length <= 0x60000
            and sectors == (length + 511) // 512, "Invalid Threshold image layout.")
    check_sum(image[1024:1024 + size], struct.unpack_from("<I", header, 48)[0])
    kernel = image[start * 512:start * 512 + length]
    check_sum(kernel, struct.unpack_from("<I", header, 88)[0])
    require(all(marker in kernel for marker in (
        b"ANMCVOL2", b"conversation_window_readback", b"opt/anomalous-renderer-save",
        b"opt/anomalous-renderer-conversation", b"candidate_readback",
    )), "Expected the opt-in image from 'cargo xtask build-native-renderer-baseline'.")


def prepare(args, work):
    # Keep all QEMU filenames relative to a private working directory. Neither
    # changes to the originals after verification nor commas in paths affect it.
    for name, (_, size, digest) in packages.items():
        data = checked_file(args.fixtures / name, size)
        require(sha256(data).hexdigest() == digest, f"Unexpected {name} identity.")
        (work / name).write_bytes(data)
    image = checked_file(args.image, 16 * 1024 * 1024)
    check_boot(image)
    (work / "boot.img").write_bytes(image)
    print(f"Boot image SHA-256 {sha256(image).hexdigest()}", flush=True)


def exact(stream, length):
    data = bytearray()
    while len(data) < length:
        block = stream.recv(length - len(data))
        require(block, "The guest closed COM2 before completing its reply.")
        data.extend(block)
    return bytes(data)


class session:
    def __init__(self, bridge, monitor, work, evidence=None):
        self.bridge = bridge
        self.monitor = monitor
        self.work = work
        self.request_id = 0
        self.evidence = evidence

    def command(self, action, **arguments):
        self.monitor.write(json.dumps({"execute": action, "arguments": arguments}).encode() + b"\n")
        self.monitor.flush()
        while True:
            reply = json.loads(self.monitor.readline(4096))
            if "event" not in reply:
                require("return" in reply, f"QEMU rejected {action}.")
                return

    def exchange(self, method, body=b""):
        self.request_id += 1
        request = struct.pack("<8sHHIQ", b"ANMRQ001", 5, 24 + len(body), method, self.request_id)
        started = time.monotonic_ns()
        self.bridge.sendall(request)
        # Leave time for the polled UART to drain during longer proposals.
        for start in range(0, len(body), 64):
            self.bridge.sendall(body[start:start + 64])
            time.sleep(0.0005)
        header = exact(self.bridge, 24)
        magic, version, size, status, length, number = struct.unpack("<8sHHHHQ", header)
        expected = {open_session: 4, close_session: 5}.get(method, 0)
        require((magic, version, size, status, number) ==
                (b"ANMRS001", 5, length + 24, expected, self.request_id)
                and (length == 0 if expected else 0 < length <= 16_384),
                f"Invalid or refused v5 reply to method {method} (status {status}).")
        reply = exact(self.bridge, length)
        if self.evidence is not None and method in (load, save):
            self.evidence["exchanges"].append({
                "method": "conversations:load" if method == load else "conversations:save",
                "request_bytes": len(body), "request_sha256": sha256(body).hexdigest(),
                "reply_bytes": length, "reply_sha256": sha256(reply).hexdigest(),
            })
            self.evidence["elapsed_ns"].append(time.monotonic_ns() - started)
        return reply

    def open(self, pristine):
        require(json.loads(self.monitor.readline(4096)).get("QMP"), "Missing QMP greeting.")
        self.command("qmp_capabilities")
        self.command("cont")
        require(exact(self.bridge, 8) == b"ANMRDY01", "Missing native renderer bridge.")
        self.exchange(open_session)
        reply = self.exchange(load)
        result = json.loads(reply)
        state = result["result"]
        require(result["ok"] is True and state["version"] == 1 and isinstance(state["threads"], list),
                "Invalid conversation load.")
        if not pristine:
            require(state["revision"] > 0, "Refusing to seed a nonblank disk.")
            return reply
        require(state == empty, "Expected an empty guest volume.")
        proposal = sample()
        saved = self.exchange(save, json.dumps(proposal, separators=(",", ":")).encode())
        proposal["revision"] = 1
        for thread in proposal["threads"]:
            thread["revision"] = 1
        require(json.loads(saved) == {"ok": True, "result": proposal},
                "The saved sample differs from the proposed conversations.")
        require(self.exchange(load) == saved, "Reload did not reproduce the saved conversations.")
        return saved

    def frame(self):
        self.command("screendump", filename="frame.ppm")
        header = b"P6\n1024 768\n255\n"
        data = checked_file(self.work / "frame.ppm", len(header) + 1024 * 768 * 3)
        require(data.startswith(header), "Unexpected QEMU framebuffer geometry.")
        # The left rail must change when selecting a chat, and stay fixed
        # while scrolling the transcript. Check both against the full frame.
        pixels = memoryview(data)[len(header):]
        rail = sha256()
        for offset in range(0, len(pixels), 1024 * 3):
            rail.update(pixels[offset:offset + 275 * 3])
        return sha256(pixels).digest(), rail.digest()

    def navigate(self):
        first = self.frame()
        if self.evidence is not None:
            self.evidence["frames"]["initial"] = first[0].hex()
        for key, restore in [("down", False), ("up", True), ("pgdn", False), ("pgup", True)]:
            self.command("send-key", keys=[{"type": "qcode", "data": key}], **{"hold-time": 50})
            deadline = time.monotonic() + 8
            previous = None
            while time.monotonic() < deadline:
                time.sleep(0.12)
                current = self.frame()
                selection_changed = current[1] != first[1]
                if (previous == current and (current == first) == restore
                        and selection_changed == (key == "down")):
                    if self.evidence is not None:
                        self.evidence["frames"][key] = current[0].hex()
                    break
                previous = current
            else:
                raise ValueError(f"The guest did not repaint as expected after {key}.")
        return first


def verify_shutdown(log, seeded):
    rows = [json.loads(line) for line in log.read_bytes().splitlines()
            if line.startswith(b'{"schema":1,"event":"kernel.native_setup_bridge_test.')]
    end = rows[-1] if rows else {}
    require(end.get("event") == "kernel.native_setup_bridge_test.session_end"
            and end["conversation_requests"] == 1 + seeded and end["save_requests"] == int(seeded)
            and end["program_tasks"] == (8 if seeded else 2)
            and end["termination"] == "closed" and end["resources_restored"]
            and end["authority_revoked"] and end["commits"] == int(seeded)
            and end["sector_writes"] == 129 * seeded and end["sector_flushes"] == 2 * seeded,
            "Guest resource accounting or storage verification failed.")
    candidates = [row for row in rows if row["event"].endswith(".candidate_readback")]
    require(len(candidates) == int(seeded) and all(
        row["verified"] and row["resources_restored"] and row["authority_revoked"]
        for row in candidates), "Expected verified guest candidate readback.")
    return {key: end[key] for key in (
        "program_tasks", "commits", "sector_writes", "sector_flushes",
        "authority_revoked", "resources_restored", "termination",
    )}


def stop(process):
    if process.poll() is None:
        process.kill()
        process.wait()


def run(args, work, volume, pristine, evidence=None):
    with ExitStack() as stack:
        bridge, com2 = socket.socketpair()
        control, qmp = socket.socketpair()
        for stream in (bridge, com2, control, qmp):
            stack.enter_context(stream)
        bridge.settimeout(90)
        control.settimeout(15)
        command = [
            "qemu-system-x86_64", "-machine", "q35", "-m", "96M", "-nic", "none",
            "-accel", "kvm" if args.kvm else "tcg", "-cpu", "host" if args.kvm else "Nehalem",
            "-name", "Anomalous - Antimatter", "-display", "none" if args.self_test else "gtk",
            "-drive", "format=raw,file=boot.img,snapshot=on",
            "-device", "isa-ide,id=proof_ide,iobase=0x170,iobase2=0x376,irq=15",
            *volume.qemu_args,
            "-device", "ide-hd,drive=proof_data,bus=proof_ide.0,unit=0,logical_block_size=512,physical_block_size=512",
            "-device", "isa-debug-exit,iobase=0xf4,iosize=0x04", "-no-reboot",
            "-serial", "file:boot.log", "-monitor", "none",
            "-chardev", f"socket,id=bridge,fd={com2.fileno()}",
            "-device", "isa-serial,chardev=bridge,index=1",
            "-chardev", f"socket,id=qmp,fd={qmp.fileno()}", "-mon", "chardev=qmp,mode=control", "-S",
        ]
        for name, (route, _, _) in packages.items():
            command.extend(["-fw_cfg", f"name=opt/anomalous-renderer-{route},file={name}"])
        process = subprocess.Popen(command, cwd=work, stdin=subprocess.DEVNULL,
                                   pass_fds=(*volume.pass_fds, com2.fileno(), qmp.fileno()))
        stack.callback(stop, process)
        com2.close()
        qmp.close()
        guest = session(bridge, stack.enter_context(control.makefile("rwb")), work, evidence)
        reply = guest.open(pristine)
        if not args.self_test:
            print("Up/Down select a chat. Page Up/Page Down scroll. Close QEMU to exit.", flush=True)
            require(process.wait() == 0, "The preview exited unexpectedly.")
            return
        frame = guest.navigate() if pristine else guest.frame()
        guest.exchange(close_session)
        require(process.wait(timeout=20) == 33 and not bridge.recv(1), "Guest did not close cleanly.")
        terminal = verify_shutdown(work / "boot.log", pristine)
        if evidence is not None:
            evidence["boots"].append(terminal)
            if not pristine:
                evidence["frames"]["reopen"] = frame[0].hex()
        return reply, frame


def write_receipt(path, work, kvm, evidence, disk):
    # Only called after two verified boots on a disposable synthetic profile.
    # Keep application results separate from native proof and timing details.
    receipt = {
        "schema": "anomalous.antimatter.conversations.v1",
        "target": "native",
        "accelerator": "kvm" if kvm else "tcg",
        "boot_sha256": sha256((work / "boot.img").read_bytes()).hexdigest(),
        "packages": {name: digest for name, (_, _, digest) in packages.items()},
        "exchanges": evidence["exchanges"],
        "frames_rgb24_sha256": evidence["frames"],
        "native": {"boots": evidence["boots"], "logical_disk_sha256": sha256(disk).hexdigest()},
        "round_trip_ns": evidence["elapsed_ns"],
    }
    with path.open("x", encoding="utf-8") as stream:
        json.dump(receipt, stream, indent=2, sort_keys=True)
        stream.write("\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fixtures", type=Path, metavar="DIR",
                        default=os.getenv("ANOMALOUS_NATIVE_RENDERER_BASELINE_FIXTURES") or None,
                        help="directory containing conversations.re and save.re")
    parser.add_argument("--image", type=Path, default=repo / "build/native-renderer-baseline-test.img",
                        help="trusted baseline boot image")
    parser.add_argument("--kvm", action="store_true", help="use KVM instead of software emulation")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--self-test", action="store_true", help="test headless with a disposable disk")
    mode.add_argument("--profile", type=Path, metavar="DIR",
                      help="persist an encrypted disk in a private directory using Secret Service")
    parser.add_argument("--receipt", type=Path, metavar="FILE",
                        help="write a new JSON comparison record for --self-test only")
    args = parser.parse_args()
    if args.receipt and not args.self_test:
        parser.error("--receipt requires --self-test")
    evidence = ({"exchanges": [], "frames": {}, "boots": [], "elapsed_ns": []}
                if args.receipt else None)
    if not args.fixtures:
        parser.error("supply --fixtures DIR or set ANOMALOUS_NATIVE_RENDERER_BASELINE_FIXTURES")
    os.umask(0o077)
    # The launcher and its children can hold disk keys and guest plaintext.
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    with TemporaryDirectory(prefix="anomalous-preview-") as directory:
        work = Path(directory)
        prepare(args, work)
        profile = args.profile or work
        profile.mkdir(mode=0o700, exist_ok=True)
        print("Opening an encrypted profile using Secret Service." if args.profile else
              "Preparing a temporary encrypted disk.", flush=True)
        with encrypted_volume(profile / "conversations.luks", persistent=bool(args.profile)) as volume:
            before = volume.initial
            first = run(args, work, volume, before == volume.seed, evidence)
            after = volume.read()
            if before != volume.seed:
                require(before == after, "Browsing changed the saved disk.")
            else:
                require(after != before, "Guest did not publish the sample.")
            if args.self_test:
                require(run(args, work, volume, False, evidence) == first and volume.read() == after,
                        "Cold reopening changed the reply, the first frame or the disk.")
                if args.receipt:
                    write_receipt(args.receipt, work, args.kvm, evidence, after)
                print("Passed guest save, keyboard selection, scrolling and cold reopen.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError, RuntimeError, subprocess.SubprocessError) as error:
        sys.exit(f"Native preview failed: {error}")
