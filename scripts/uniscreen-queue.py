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
import socket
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
sdma_tag = b"SDM1"
sdma_va_tag = b"SDM2"
# Only the two value pairs and the transfer symbol can vary on Display.
# Hash these over the resized desk. Blur can affect the edges of dim text.
display_regions = ((228, 458, 380, 504), (431, 458, 593, 504), (500, 405, 525, 430))
display_paths = {
    "cpu": "8e5d5fe81c8a5f8eec4cbdd0c41ce703cb5d11b2921d71486ad9e98c77bdbdab",
    "radeon": "f02f09d8645a53cda3bb3893e3fa58838cd035044cdb6d41a5800028d8b17ebd",
    "reference": "b255610478c300cda6a26de15072b4799be41ed7f5083306b4fa96c2a0ebbcb9",
    "sdm1": "061aa46e1d2488e74ca42d8e406217b9756fe34c29c56ed7b5b6ab1cb5deb441",
    "sdm2": "c5a66842767b100b769cf77a8d7cd2b4f35ec0563827147f30d59aa8eeea89bf",
    # Loss occurs over Iris at phase 511. The later reopened page uses the field.
    "tide-cpu": "6e04d57fa36eb8e3dbfeae5e80934c210d805d18e7a936a522cf6743930bd7a2",
    "tide-retired": "442e94cfc82f9dff039ce72e0ef240b00d042045b32df7068308f1319ce770f0",
    "retired": "d19a65db21c8d30f1d858010426c56a0ab70ae4710c68e092c71ac51b00c8fac",
}


@contextmanager
def exec_anomalous_uniscreen_queue_memory():
    # Both children see only this session's fixed-size object. No disk pathname
    # is shared with the renderer and it gets no access to guest RAM or QMP.
    fd = os.memfd_create("uniscreen", os.MFD_CLOEXEC | os.MFD_ALLOW_SEALING)
    try:
        os.ftruncate(fd, queue_bytes)
        fcntl.fcntl(fd, fcntl.F_ADD_SEALS,
                    fcntl.F_SEAL_SHRINK | fcntl.F_SEAL_GROW | fcntl.F_SEAL_SEAL)
        yield fd
    finally:
        os.close(fd)


@contextmanager
def exec_anomalous_uniscreen_queue_renderer(binary, mode, *, wake=None):
    with exec_anomalous_uniscreen_queue_memory() as fd:
        env = dict(os.environ)
        reference = mode == "reference"
        if reference:
            env["LIBGL_ALWAYS_SOFTWARE"] = "1"
        if mode != "run":
            env["ANOMALOUS_RADEON_QUEUE_VERIFY"] = "1"
        else:
            env.pop("ANOMALOUS_RADEON_QUEUE_VERIFY", None)
        command = [binary.resolve(), "queue-reference" if reference else "queue", str(fd)]
        descriptors = (fd,)
        if wake is not None:
            command.extend(("--wake-fd", str(wake.fileno())))
            descriptors += (wake.fileno(),)
        process = subprocess.Popen(
            command, pass_fds=descriptors, stdin=subprocess.DEVNULL, env=env)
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
                    tag = os.pread(fd, 4, 28)
                    if tag != bytes(4) and (reference or tag not in (sdma_tag, sdma_va_tag)):
                        raise RuntimeError("incompatible transfer profile")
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


@contextmanager
def exec_anomalous_uniscreen_queue_session(binary, mode, *, timer_only=False):
    if timer_only:
        with exec_anomalous_uniscreen_queue_renderer(binary, mode) as queue:
            yield queue, None
        return
    # Neither child inherits the other end. No listener or filesystem path.
    sender, receiver = socket.socketpair()
    with sender, receiver, exec_anomalous_uniscreen_queue_renderer(
            binary, mode, wake=sender) as queue:
        sender.close()
        yield queue, receiver


def exec_anomalous_uniscreen_queue_boot(fd, interactive=False, *, wake=None):
    devices = ()
    descriptors = (fd,)
    if wake is not None:
        # Use an explicit index. The regular serial log must stay on COM1.
        devices = ("-chardev", f"socket,id=wake,fd={wake.fileno()}",
                   "-device", "isa-serial,index=1,iobase=0x2f8,irq=3,chardev=wake",
                   "-fw_cfg", "name=opt/anomalous/uniscreen-wake,string=com2")
        descriptors += (wake.fileno(),)
    return uniscreen.boot(
        image, "-object",
        f"memory-backend-file,id=scene,mem-path=/proc/self/fd/{fd},size={queue_bytes},share=on",
        "-device", "ivshmem-plain,memdev=scene,addr=08.0", *devices, pass_fds=descriptors,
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
        if name in ("tide-dark", "tide-light"):
            uniscreen.exec_anomalous_uniscreen_tide_pixels(pixels, light=name == "tide-light")
        if name.startswith("tune-"):
            uniscreen.exec_anomalous_uniscreen_tune_pixels(pixels, name[5:])
        if name == "tide-replayed":
            uniscreen.exec_anomalous_uniscreen_tune_pixels(pixels, "iris-last")
        display_open = name in ("display", "at-loss", "retired-display")
        if display_open:
            path = source
            if queue is not None:
                if name != "display":
                    path = "retired"
                elif source == "radeon":
                    tag = os.pread(queue[1], 4, 28)
                    path = {bytes(4): "radeon", sdma_tag: "sdm1", sdma_va_tag: "sdm2"}[tag]
            if name == "at-loss":
                path = "tide-" + path
            mask = bytes(pixels[(y * 1024 + x) * 3] >= 128
                         for left, top, right, bottom in display_regions
                         for y in range(top, bottom) for x in range(left, right))
            if sha256(mask).hexdigest() != display_paths[path]:
                raise RuntimeError(f"expected {path} display path in {name}")
        if queue is None:
            cpu[name] = pixels
            return
        expected = cpu[name]
        if display_open:
            expected = bytearray(expected)
            for left, top, right, bottom in display_regions:
                for y in range(top, bottom):
                    start = (y * 1024 + left) * 3
                    end = (y * 1024 + right) * 3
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
    # Select the opaque canvas behind the resized cards. Include the
    # blurred inlay, both palettes and a full CPU replay of this shader.
    for key in ("c", "down", "down", "down", "ret"):
        vm.key(key)
    capture("tide-applied", (792, 356, 0xC44E3A))
    vm.key("esc")
    capture("tide-dark")
    vm.key("t")
    capture("tide-light")
    vm.key("t")
    # Keep the resized layout and change to a nonzero phase. These samples
    # span the preview and both applied colours before forcing retirement.
    for key in ("c", "up", "ret", "down"):
        vm.key(key)
    capture("tune-lagoon")
    vm.key("ret")
    vm.key("t")
    capture("tune-lagoon-light")
    for key in ("c", "up", "ret", "down", "ret"):
        vm.key(key)
    capture("tune-iris-light")
    for key in ("t", "c", "up", "ret", "left", "ret"):
        vm.key(key)
    capture("tune-iris-last")
    # Lose the renderer on the frame that opens Display. The rejected
    # scene replays on CPU, then the inlay must update without more input.
    for key in ("s", "down", "down"):
        vm.key(key)
    completed = vm.count
    if queue is not None:
        process, fd, _ = queue
        vm.wait('"event":"workspace.queue_complete"', completed)
        with exec_anomalous_uniscreen_queue_renderer_pause(process):
            vm.key("ret", frames=2)
            vm.wait('"event":"workspace.queue_retired"')
            capture("at-loss")
        exec_anomalous_uniscreen_queue_late_reply(fd, completed)
    else:
        vm.key("ret")
        capture("at-loss")
    vm.key("esc")
    capture("tide-replayed")
    for key in ("c", "down", "down", "ret", "esc"):
        vm.key(key)
    vm.key("tab")
    capture("recovered", (518, 31, 0xAA4635))
    vm.key("tab")
    capture("retained", (381, 501, 0xB74C39))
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


def exec_anomalous_uniscreen_queue_sdma_request(sequence, va):
    slot = (sequence - 1) & 1
    if va:
        dst = 0x302000 + slot * 0x301000
        ib = 0x904000 + slot * 0x2000
        packet = (sequence, slot, 1, 0x2fffff, 0, 0x1000, 2, dst, 2, 0)
        mappings = (0x1000, 2, 0x300000, 1, dst, 2, 0x300000, 2, ib, 2, 4096, 1)
        return packet, mappings
    return (sequence, slot, 1, 0x2fffff, 0, 0x10000000, 0,
            0x20000000 + slot * 0x400000, 0, 0), ()


def exec_anomalous_uniscreen_queue_check(vm, source, cpu, queue=None, *, wake=False):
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
    process, fd, provider = queue
    tag = os.pread(fd, 4, 28)
    va = tag == sdma_va_tag
    sdma = va or tag == sdma_tag
    if process.poll() is not None:
        raise RuntimeError("renderer died during withdrawal test")
    lifecycle = [item for item in events if item["event"] != frame]
    if lifecycle[0]["provider"] != provider or lifecycle[-1]["reason"] != "timeout":
        raise RuntimeError(f"unexpected queue endpoints {lifecycle[0]} ... {lifecycle[-1]}")
    # Earlier images omit both fields and still support --timer-only.
    interrupts = sum(item.get("woke", False) for item in lifecycle[1:-1])
    if lifecycle[0].get("irq3", False) != wake or bool(interrupts) != wake:
        raise RuntimeError(f"unexpected IRQ3 state {lifecycle[0]}, {interrupts} wakes")
    print(f"COM2 woke {interrupts} of {completed} completed waits")
    for index, item in enumerate(lifecycle[1:-1], 1):
        if item["sequence"] != index or not 1 <= item["chunks"] <= 6:
            raise RuntimeError(f"unexpected queue completion {index} {item}")
        slot = (index - 1) & 1 if sdma else None
        if item.get("sdma_slot") != slot:
            raise RuntimeError(f"wrong readback slot at {index}")
        ib = 0x200904000 + slot * 0x2000 if va else None
        if item.get("sdma_ib") != ib:
            raise RuntimeError(f"wrong command page at {index}")
    if sdma:
        # The renderer finishes the paused request, but that receipt may
        # neither reactivate the queue nor reach a new desktop session.
        sequence = completed + 1
        slot = completed & 1
        packet, mappings = exec_anomalous_uniscreen_queue_sdma_request(sequence, va)
        if struct.unpack("<12I", os.pread(fd, 48, 48)) != packet + (sequence, slot + 1):
            raise RuntimeError("unexpected final transfer or receipt")
        if va:
            if struct.unpack("<14I", os.pread(fd, 56, 96)) != mappings + mappings[8:10]:
                raise RuntimeError("unexpected final GPU mapping or command page")
            print(f"Verified {completed} guest GPU command addresses and the late reply")
        print(f"Guest selected alternating SDMA slots for {completed} frames")
    print(f"{source} completed {completed} frames, repainted Display on CPU, "
          f"ignored a late reply and verified {len(cpu)} scanouts")


def exec_anomalous_uniscreen_queue_guest_check():
    # Use a real boot and the display rite. A packet-only fixture cannot
    # detect a mismatch in the workspace image, mailbox or call admission.
    def scanouts(vm, label):
        vm.frame()
        first = vm.screen(label + "-desk", uniscreen.first_card, uniscreen.workspace_tab)
        vm.key("tab")
        second = vm.screen(label + "-tab", (518, 31, 0xAA4635))
        vm.key("q", frames=0)
        vm.wait('"reason":"task_exit"')
        vm.wait('"resources_restored":true')
        return first, second

    with uniscreen.boot(image) as vm:
        expected = scanouts(vm, "cpu")

    def request(vm, fd, sequence, va):
        deadline = time.monotonic() + 40
        while os.pread(fd, 4, 16) != struct.pack("<I", sequence):
            if vm.process.poll() is not None or time.monotonic() >= deadline:
                raise RuntimeError(f"missing guest SDMA request {sequence}")
            time.sleep(0.001)
        packet, mappings = exec_anomalous_uniscreen_queue_sdma_request(sequence, va)
        if struct.unpack("<10I", os.pread(fd, 40, 48)) != packet:
            raise RuntimeError(f"unexpected guest SDMA request {sequence}")
        if va and struct.unpack("<12I", os.pread(fd, 48, 96)) != mappings:
            raise RuntimeError(f"unexpected guest GPU mappings {sequence}")
        return packet[1], mappings[8:10]

    def refuse(fd, va):
        tag = sdma_va_tag if va else sdma_tag
        label = "wrong-page" if va else "wrong-slot"
        # Claim success with a bad receipt. Fill the reply with
        # conspicuous pixels so any partial presentation changes the scanout.
        os.pwrite(fd, bytes([0xa5]) * (1024 * 768 * 3), 32768)
        os.pwrite(fd, tag, 28)
        os.pwrite(fd, struct.pack("<4I", queue_signature, 1, queue_bytes, 3), 0)
        with exec_anomalous_uniscreen_queue_boot(fd) as vm:
            request(vm, fd, 1, va)
            # SDM2 has a correct generation and slot but returns the other
            # command page. A slot-only check would accept the bogus pixels.
            if va:
                os.pwrite(fd, struct.pack("<Q", 0x200906000), 144)
            os.pwrite(fd, struct.pack("<2I", 1, 1 if va else 2), 88)
            os.pwrite(fd, struct.pack("<I", 1), 24)
            os.pwrite(fd, struct.pack("<I", 1), 20)
            actual = scanouts(vm, label)
            events = [json.loads(line) for line in vm.log.read_text().splitlines()
                      if '"event":"workspace.queue_' in line]
            if ([item["event"] for item in events] != ["workspace.queue_ready",
                                                       "workspace.queue_retired"]
                    or events[0]["irq3"] or events[-1]["reason"] != "sdma_receipt"
                    or os.pread(fd, 4, 16) != struct.pack("<I", 1)):
                raise RuntimeError(f"incorrect SDMA withdrawal {events}")
            if actual != expected:
                raise RuntimeError(f"{label} replay differs from CPU scanout")

    def hints(vm, fd, sender, va):
        # Put the silent request first. QEMU can hold a duplicate in its
        # socket backend until a later receive, even after a FIFO reset.
        for sequence, pixels in enumerate(expected, 1):
            if sequence == 2:
                vm.key("tab", frames=0)
            slot, page = request(vm, fd, sequence, va)
            if sequence == 2:
                # The request is visible before the guest arms the UART.
                # Exercise both a pre-arm flush and a duplicate in flight.
                for _ in range(3):
                    sender.sendall(b"\x01\x01")
                    time.sleep(0.015)
                    if vm.presented() != sequence - 1:
                        raise RuntimeError("a wake byte presented an unfinished frame")
            os.pwrite(fd, pixels, 32768)
            os.pwrite(fd, struct.pack("<2I", sequence, slot + 1), 88)
            if va:
                os.pwrite(fd, struct.pack("<2I", *page), 144)
            os.pwrite(fd, struct.pack("<I", 1), 24)
            os.pwrite(fd, struct.pack("<I", sequence), 20)
            vm.frame()
            if vm.screen(f"wake-sdm{2 if va else 1}-{sequence}") != pixels:
                raise RuntimeError(f"wrong scanout after wake test {sequence}")
        vm.key("q", frames=0)
        vm.wait('"resources_restored":true')
        events = [json.loads(line) for line in vm.log.read_text().splitlines()
                  if '"event":"workspace.queue_' in line]
        # All early bytes may legitimately be lost before arm. The real
        # renderer smoke test separately requires observed RX interrupts.
        if ([e["event"] for e in events] != ["workspace.queue_ready",
                                             "workspace.queue_complete",
                                             "workspace.queue_complete"]
                or not events[0]["irq3"] or events[1]["woke"]):
            raise RuntimeError(f"unexpected completion wake sequence {events}")

    for va in (False, True):
        sender, receiver = socket.socketpair()
        with sender, receiver, exec_anomalous_uniscreen_queue_memory() as fd:
            os.pwrite(fd, sdma_va_tag if va else sdma_tag, 28)
            os.pwrite(fd, struct.pack("<4I", queue_signature, 1, queue_bytes, 3), 0)
            with exec_anomalous_uniscreen_queue_boot(fd, wake=receiver) as vm:
                hints(vm, fd, sender, va)
        with exec_anomalous_uniscreen_queue_memory() as fd:
            refuse(fd, va)
    print("SDM1 and SDM2 completed with silent, premature and duplicate hints")
    print("Guest SDMA requests verified, wrong slot and wrong command page rejected, CPU scans matched")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("run", "smoke", "reference", "guest-check"),
                        help="open GTK, test Radeon or Mesa, or check the guest without a GPU")
    parser.add_argument("binary", type=Path, nargs="?", help="path to the Linux Vesper Radeon queue-host")
    required = parser.add_mutually_exclusive_group()
    required.add_argument("--require-sdma", action="store_true",
                          help="require the logical SDM1 copy profile")
    required.add_argument("--require-sdma-va", action="store_true",
                          help="require SDM2 with guest GPU addresses")
    parser.add_argument("--timer-only", action="store_true",
                        help="omit the optional completion channel and use the original host CLI")
    args = parser.parse_args()
    if not image.is_file():
        parser.error(f"missing guest image {image}")
    if args.mode == "guest-check":
        if args.binary or args.require_sdma or args.require_sdma_va or args.timer_only:
            parser.error("guest-check takes no renderer or options")
        exec_anomalous_uniscreen_queue_guest_check()
        return 0
    if not args.binary:
        parser.error("a queue-host binary is required")
    with exec_anomalous_uniscreen_queue_session(
            args.binary, args.mode, timer_only=args.timer_only) as (queue, wake):
        _, fd, provider = queue
        if args.require_sdma and os.pread(fd, 4, 28) != sdma_tag:
            raise RuntimeError("the renderer did not offer guest-directed Radeon copies")
        if args.require_sdma_va and os.pread(fd, 4, 28) != sdma_va_tag:
            raise RuntimeError("the renderer did not offer guest GPU addresses")
        if args.mode == "run":
            print("Close the QEMU window to stop. The guest keeps its CPU renderer if the queue retires.",
                  flush=True)
            with exec_anomalous_uniscreen_queue_boot(fd, interactive=True, wake=wake) as vm:
                return vm.process.wait()
        cpu = {}
        with uniscreen.boot(image) as vm:
            exec_anomalous_uniscreen_queue_check(vm, "cpu", cpu)
        with exec_anomalous_uniscreen_queue_boot(fd, wake=wake) as vm:
            source = "radeon" if provider == 3 else "reference"
            exec_anomalous_uniscreen_queue_check(vm, source, cpu, queue, wake=wake is not None)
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
