#!/usr/bin/env python3
# Copyright (C) MMVIII - MMXXVI Execute Software.  All rights reserved.
# SPDX-License-Identifier: MIT
"""Run the QEMU-only Uniscreen renderer and compare it with native CPU scanout."""
import argparse
from contextlib import ExitStack, contextmanager
import fcntl
from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
import re
import signal
import socket
import stat
import struct
import subprocess
import sys
import tempfile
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
    "tide-cpu": "7de4e92ddb5aad00beb4ab6ce5dcb4739609e0fd39705a1e8010c4c3d37699f1",
    "tide-retired": "ea0cb2ca030501a42476c4d0b25e3daad78c5287645e9bcbbe047a56ec74c7ba",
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


def exec_anomalous_uniscreen_canvas_valid(word):
    # CA v1. Bit zero is reserved. The remaining two-bit selectors each
    # have three assigned values. Every light, motion and phase value fits.
    return (word >> 16 == 0x4341 and word & 1 == 0
            and word & 0x3000 != 0x3000 and word & 0x0c00 != 0x0c00)


def exec_anomalous_uniscreen_profile_read(path, size, name):
    try:
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    except FileNotFoundError:
        return b""
    try:
        info = os.fstat(fd)
        if not stat.S_ISREG(info.st_mode) or info.st_uid != os.geteuid() or info.st_nlink != 1:
            raise ValueError(f"{name} profile must be your own regular file with one link")
        return os.read(fd, size + 1)
    finally:
        os.close(fd)


def exec_anomalous_uniscreen_canvas_load(path):
    data = exec_anomalous_uniscreen_profile_read(path, 4, "Canvas")
    word = int.from_bytes(data, "little")
    return word if len(data) == 4 and exec_anomalous_uniscreen_canvas_valid(word) else 0


desks_struct = struct.Struct("<4s4Q")
views_struct = struct.Struct("<4s24Q")


def exec_anomalous_uniscreen_desk_valid(left, right):
    # Live desks and saved views both retain free bounds under a split or stage.
    for bounds in (left, right):
        x, y, width, height = ((bounds >> shift) & 1023 for shift in (0, 10, 20, 30))
        if (x < 8 or y < 56 or width < 235 or height < 230
                or x + width > 1016 or y + height > 712):
            return False
    if left >> 58 or right >> 40 or (left >> 40) & 3 == (left >> 42) & 3:
        return False
    layout = (left >> 44) & 3
    home = (left >> 46) & 1
    edge = left >> 48
    return (layout == 0 and not home and not edge
            or layout == 1 and 267 <= edge <= 757
            or layout == 2 and 314 <= edge <= 462
            or layout == 3 and not edge)


def exec_anomalous_uniscreen_desks_valid(words):
    return (len(words) == 4 and exec_anomalous_uniscreen_desk_valid(*words[:2])
            and exec_anomalous_uniscreen_desk_valid(*words[2:]))


def exec_anomalous_uniscreen_desks_load(path):
    data = exec_anomalous_uniscreen_profile_read(path, desks_struct.size, "Desks")
    if len(data) == desks_struct.size and data.startswith(b"UDK1"):
        words = desks_struct.unpack(data)[1:]
        if exec_anomalous_uniscreen_desks_valid(words):
            return words
    return None


def exec_anomalous_uniscreen_views_name_valid(first, second):
    # Two banks of ten six-bit symbols. Require a nonempty name with
    # single interior spaces. Zeroes may only pad the end.
    if first >> 60 or second >> 60:
        return False
    packed = first | second << 60
    space = True
    while packed:
        token = packed & 63
        if token == 0 or token == 28 or token > 38 or (token == 27 and space):
            return False
        space = token == 27
        packed >>= 6
    return not space


def exec_anomalous_uniscreen_views_valid(words):
    if len(words) != 24:
        return False
    for index in range(0, 24, 4):
        left, right, name, tail = words[index:index + 4]
        if not (left or right or name or tail):
            continue
        if not exec_anomalous_uniscreen_desk_valid(left, right):
            return False
        if not exec_anomalous_uniscreen_views_name_valid(name, tail):
            return False
        # Each application's two children stay compact and distinct.
        # The last two slots are independent project roots.
        if index in (4, 12):
            first_name = tuple(words[index - 2:index])
            if first_name == (0, 0) or first_name == (name, tail):
                return False
    return True


def exec_anomalous_uniscreen_views_load(path):
    data = exec_anomalous_uniscreen_profile_read(path, views_struct.size, "Views")
    if len(data) == views_struct.size and data.startswith(b"UVW1"):
        words = views_struct.unpack(data)[1:]
        if exec_anomalous_uniscreen_views_valid(words):
            return words
    return None


# Match the complete, consecutive COM1 records written by the supervisor.
# A truncated line, duplicate field or unrelated JSON cannot acknowledge Apply.
canvas_frame = re.compile(
    rb'\{"schema":1,"event":"workspace_service\.frame_presented","level":"info",'
    rb'"sequence":([1-9][0-9]{0,19}),"rows":768,"width":1024,"height":768\}\r?\n')
canvas_applied = re.compile(
    rb'\{"schema":1,"event":"workspace\.canvas_applied","level":"info",'
    rb'"sequence":([1-9][0-9]{0,19}),"profile":([1-9][0-9]{0,9})\}\r?\n')


desks_applied = re.compile(
    rb'\{"schema":1,"event":"workspace\.desks_applied","level":"info",'
    rb'"sequence":([1-9][0-9]{0,19}),"desks":\[([1-9][0-9]{0,17}),([1-9][0-9]{0,12}),'
    rb'([1-9][0-9]{0,17}),([1-9][0-9]{0,12})\]\}\r?\n')


views_applied = re.compile(
    rb'\{"schema":1,"event":"workspace\.views_applied","level":"info",'
    rb'"sequence":([1-9][0-9]{0,19}),"views":\['
    + b','.join([rb'(0|[1-9][0-9]{0,18})'] * 24) + rb'\]\}\r?\n')


def exec_anomalous_uniscreen_profiles_read(log):
    canvas = desks = views = pending = None
    # Allow for the bounded header and 24 integer fields of up to 19 digits.
    line_limit = 640
    with log.open("rb") as stream:
        while line := stream.readline(line_limit):
            if not line.endswith(b"\n"):
                # Never parse a suffix of an overlong serial line.
                while line and not line.endswith(b"\n"):
                    line = stream.readline(line_limit)
                pending = None
                continue
            if any(error in line for error in (
                    b'"level":"fatal"', b'"reason":"user_fault"', b'"reason":"frame_readback"',
                    b'"reason":"controlled_fault"', b'"reason":"watchdog"')):
                return None, None, None
            frame = canvas_frame.fullmatch(line)
            if frame:
                pending = frame[1] if int(frame[1]) < 1 << 64 else None
                after_canvas = after_desks = False
                continue
            if pending is None:
                continue
            # A frame may have any subset of Canvas, Desks and Views, once
            # each, in that order. A gap or mismatch ends this frame's records.
            applied = canvas_applied.fullmatch(line)
            if not after_canvas and not after_desks and applied and applied[1] == pending:
                word = int(applied[2])
                if exec_anomalous_uniscreen_canvas_valid(word):
                    canvas = word
                    after_canvas = True
                    continue
            pair = desks_applied.fullmatch(line)
            if not after_desks and pair and pair[1] == pending:
                words = tuple(map(int, pair.groups()[1:]))
                if exec_anomalous_uniscreen_desks_valid(words):
                    desks = words
                    after_desks = True
                    continue
            library = views_applied.fullmatch(line)
            if library and library[1] == pending:
                words = tuple(map(int, library.groups()[1:]))
                if exec_anomalous_uniscreen_views_valid(words):
                    views = words
            pending = None
    return canvas, desks, views


def exec_anomalous_uniscreen_profiles_latest(log):
    return exec_anomalous_uniscreen_profiles_read(log)[:2]


def exec_anomalous_uniscreen_views_latest(log):
    return exec_anomalous_uniscreen_profiles_read(log)[2]


def exec_anomalous_uniscreen_canvas_latest(log):
    return exec_anomalous_uniscreen_profiles_latest(log)[0]


def exec_anomalous_uniscreen_profiles_save(canvas_profile, canvas, log, desks_profile=None, desks=None,
                                          views_profile=None, views=None):
    word, pair, library = exec_anomalous_uniscreen_profiles_read(log)
    if canvas_profile is not None and word is not None and word != canvas:
        exec_anomalous_uniscreen_profile_write(
            canvas_profile, canvas, word.to_bytes(4, "little"), exec_anomalous_uniscreen_canvas_load, "Canvas")
    if desks_profile is not None and pair is not None and pair != desks:
        exec_anomalous_uniscreen_profile_write(
            desks_profile, desks, desks_struct.pack(b"UDK1", *pair), exec_anomalous_uniscreen_desks_load, "Desks")
    if views_profile is not None and library is not None and library != views:
        exec_anomalous_uniscreen_profile_write(
            views_profile, views, views_struct.pack(b"UVW1", *library), exec_anomalous_uniscreen_views_load, "Views")


def exec_anomalous_uniscreen_profile_write(path, seed, payload, load, name):
    # The user owns the destination. Neither the guest nor the renderer
    # supplies a path. Finish a private sibling before atomic replacement.
    path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    output = tempfile.NamedTemporaryFile(dir=path.parent, prefix=f".{name.lower()}-", delete=False)
    try:
        with output:
            output.write(payload)
            output.flush()
            os.fsync(output.fileno())
        # Serialize compare-and-replace across launchers, including the
        # first save when there is no destination inode to lock.
        parent = os.open(path.parent, os.O_RDONLY | os.O_DIRECTORY)
        try:
            fcntl.flock(parent, fcntl.LOCK_EX)
            if load(path) != seed:
                raise RuntimeError(f"{name} profile changed during this session")
            if not seed and path.exists():
                raise RuntimeError(f"refusing to replace an unrecognized {name} profile")
            os.replace(output.name, path)
        finally:
            os.close(parent)
    except BaseException:
        Path(output.name).unlink(missing_ok=True)
        raise


@contextmanager
def exec_anomalous_uniscreen_queue_boot(fd, interactive=False, *, wake=None, canvas_profile=None,
                                       desks_profile=None, views_profile=None):
    paths = [path.resolve() for path in (canvas_profile, desks_profile, views_profile) if path is not None]
    if len(set(paths)) != len(paths):
        raise ValueError("Canvas, Desks and Views require distinct profile paths")
    devices = descriptors = ()
    if fd is not None:
        devices = ("-object", f"memory-backend-file,id=scene,mem-path=/proc/self/fd/{fd},"
                   f"size={queue_bytes},share=on", "-device", "ivshmem-plain,memdev=scene,addr=08.0")
        descriptors = (fd,)
    if wake is not None:
        # Use an explicit index. The regular serial log must stay on COM1.
        devices += ("-chardev", f"socket,id=wake,fd={wake.fileno()}",
                    "-device", "isa-serial,index=1,iobase=0x2f8,irq=3,chardev=wake",
                    "-fw_cfg", "name=opt/anomalous/uniscreen-wake,string=com2")
        descriptors += (wake.fileno(),)
    with ExitStack() as stack:
        canvas = desks = views = None
        seeds = {}
        if canvas_profile is not None:
            canvas = exec_anomalous_uniscreen_canvas_load(canvas_profile)
            seeds["canvas"] = canvas.to_bytes(4, "little")
        if desks_profile is not None:
            desks = exec_anomalous_uniscreen_desks_load(desks_profile)
            if desks is not None:
                seeds["desks"] = desks_struct.pack(b"UDK1", *desks)
        if views_profile is not None:
            views = exec_anomalous_uniscreen_views_load(views_profile)
            if views is not None:
                seeds["views"] = views_struct.pack(b"UVW1", *views)
        for name, payload in seeds.items():
            source = os.memfd_create(name, os.MFD_CLOEXEC | os.MFD_ALLOW_SEALING)
            stack.callback(os.close, source)
            if os.pwrite(source, payload, 0) != len(payload):
                raise OSError(f"incomplete {name} seed")
            fcntl.fcntl(source, fcntl.F_ADD_SEALS, fcntl.F_SEAL_WRITE | fcntl.F_SEAL_SHRINK
                        | fcntl.F_SEAL_GROW | fcntl.F_SEAL_SEAL)
            devices += ("-fw_cfg", f"name=opt/anomalous/uniscreen-{name},file=/proc/self/fd/{source}")
            descriptors += (source,)
        with uniscreen.boot(image, *devices, pass_fds=descriptors,
                             display="gtk" if interactive else "none") as vm:
            yield vm
            if vm.process.poll() == 0 and paths:
                exec_anomalous_uniscreen_profiles_save(
                    canvas_profile, canvas, vm.log, desks_profile, desks, views_profile, views)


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
            # Keep the ink mask stable over both card outlines on the brighter Tide field.
            threshold = 133 if name == "at-loss" else 128
            mask = bytes(pixels[(y * 1024 + x) * 3] >= threshold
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
    uniscreen.exec_anomalous_uniscreen_reactor_search(vm, capture)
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
    # Particle field and Ember tide share a phase. Restore phase zero
    # so the background on the unchanged half matches the initial frame.
    for key in ("c", "up", "ret", "home", "ret", "c", "down", "down", "ret", "esc"):
        vm.key(key)
    vm.key("q", frames=0)
    vm.wait('"reason":"task_exit"')
    vm.wait('"resources_restored":true')
    # Relaunch restores the resized card without inheriting the retired
    # queue. Keep its renderer alive while the new service starts.
    vm.wait("bootstrap_shell.prompt")
    for key in "desktop":
        vm.key(key, frames=0)
    vm.key("ret")
    vm.wait('"kind":"desktop","status":"ok"')
    capture("restarted", uniscreen.workspace_tab, uniscreen.first_card, (381, 501, 0xB74B39))
    # The full restarted GPU and CPU images are compared in capture().
    # The untouched Session card and backdrop also match their first boot.
    for y in range(768):
        row = slice((y * 1024 + 512) * 3, (y + 1) * 1024 * 3)
        if cpu["restarted"][row] != cpu["desktop"][row]:
            raise RuntimeError(f"relaunch changed the unedited half of row {y}")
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


def exec_anomalous_uniscreen_canvas_check(queue=None, wake=None):
    def close(vm):
        vm.command("quit")
        if vm.process.wait(timeout=10) != 0:
            raise RuntimeError("QEMU did not close cleanly")

    with tempfile.TemporaryDirectory(prefix="uniscreen-canvas-") as directory:
        profile = Path(directory) / "Canvas"
        fd = queue[1] if queue else None
        with exec_anomalous_uniscreen_queue_boot(fd, wake=wake, canvas_profile=profile) as vm:
            vm.frame()
            for key in ("c", "up", "ret", "down", "down", "end"):
                vm.key(key)
            uniscreen.exec_anomalous_uniscreen_tune_pixels(vm.screen("canvas-draft"), "iris-last")
            if exec_anomalous_uniscreen_canvas_latest(vm.log) is not None:
                raise RuntimeError("preview committed before Apply")
            # Force the exact Apply presentation through queue denial and
            # CPU replay. A late completion cannot publish a second edit.
            if queue:
                completed = vm.count
                vm.wait('"event":"workspace.queue_complete"', completed)
                with exec_anomalous_uniscreen_queue_renderer_pause(queue[0]):
                    vm.key("ret")
                    vm.wait('"event":"workspace.queue_retired"')
                exec_anomalous_uniscreen_queue_late_reply(fd, completed)
            else:
                vm.key("ret")
            vm.wait("workspace.canvas_applied")
            uniscreen.exec_anomalous_uniscreen_tune_pixels(vm.screen("canvas-applied"), "iris-last")
            for key in ("c", "up", "ret", "home", "up", "esc", "esc"):
                vm.key(key)
            if vm.log.read_bytes().count(b"workspace.canvas_applied") != 1:
                raise RuntimeError("cancel or replay changed the applied profile")
            vm.key("q", frames=0)
            vm.wait('"resources_restored":true')
            vm.wait("bootstrap_shell.prompt")
            for key in "desktop":
                vm.key(key, frames=0)
            vm.key("ret")
            vm.wait('"kind":"desktop","status":"ok"')
            relaunched = vm.screen("canvas-relaunched", quiet=True)
            uniscreen.exec_anomalous_uniscreen_tune_pixels(relaunched, "iris-last")
            close(vm)
        if exec_anomalous_uniscreen_canvas_load(profile) != 0x43412bfe:
            raise RuntimeError("clean close lost the selected profile")
        before = profile.stat()
        with exec_anomalous_uniscreen_queue_boot(None, canvas_profile=profile) as vm:
            vm.frame()
            original = vm.screen("canvas-restored", quiet=True)
            uniscreen.exec_anomalous_uniscreen_tune_pixels(original, "iris-last")
            if original != relaunched:
                raise RuntimeError("cold boot differed from the relaunched desktop")
            if exec_anomalous_uniscreen_canvas_latest(vm.log) is not None:
                raise RuntimeError("relaunch emitted an edit")
            close(vm)
        if not os.path.samestat(before, profile.stat()):
            raise RuntimeError("idle session replaced its profile")
    print("Canvas Apply, cancel, clean close, cold boot and service relaunch passed")


def exec_anomalous_uniscreen_desks_check(queue=None, wake=None):
    def close(vm):
        vm.command("quit")
        if vm.process.wait(timeout=10) != 0:
            raise RuntimeError("QEMU did not close cleanly")

    def bounds(x, y, width, height):
        return x | y << 10 | width << 20 | height << 30

    workspace = (bounds(62, 195, 320, 310) | 1 << 42, bounds(532, 195, 430, 398))
    inputs = (bounds(62, 195, 430, 398) | 2 << 40 | 3 << 42 | 1 << 47,
              bounds(532, 195, 440, 398))
    small = (381, 501, 0xB74B39)
    applied = b'"event":"workspace.desks_applied"'

    def verify(vm, count, expected):
        if count:
            vm.wait(applied.decode(), count)
        # QEMU can flush the event name before the last decimal field.
        # Wait for its newline without accepting a truncated record.
        deadline = time.monotonic() + 5
        while True:
            serial = vm.log.read_bytes()
            edits = serial.count(applied)
            if serial.rfind(applied) <= serial.rfind(b"\n") or time.monotonic() >= deadline:
                break
            time.sleep(0.01)
        actual = exec_anomalous_uniscreen_profiles_latest(vm.log)[1]
        if edits != count or actual != expected:
            raise RuntimeError(f"expected {count} desk edits ending at {expected}, got {edits} at {actual}")

    with tempfile.TemporaryDirectory(prefix="uniscreen-desks-") as directory:
        path = Path(directory) / "Desks"
        fd = queue[1] if queue else None
        with exec_anomalous_uniscreen_queue_boot(fd, wake=wake, desks_profile=path) as vm:
            vm.frame()
            move, click = uniscreen.exec_anomalous_uniscreen_pointer(vm)
            move(480, 581)
            vm.button(True)
            move(370, 493)
            vm.screen("desks-preview", (381, 501, 0xB84C39))
            verify(vm, 0, None)
            if queue:
                completed = vm.count
                vm.wait('"event":"workspace.queue_complete"', completed)
                with exec_anomalous_uniscreen_queue_renderer_pause(queue[0]):
                    vm.button(False)
                    vm.wait('"event":"workspace.queue_retired"')
                exec_anomalous_uniscreen_queue_late_reply(fd, completed)
            else:
                vm.button(False)
            move(512, 384)
            vm.screen("desks-resized", small)
            defaults = (inputs[0] ^ (1 << 47), workspace[1])
            verify(vm, 1, workspace + defaults)
            # Switching during a drag cancels its preview, including a delayed release.
            move(370, 493)
            vm.button(True)
            move(461, 566)
            vm.key("tab")
            vm.button(False)
            move(512, 384)
            vm.key("right")
            verify(vm, 1, workspace + defaults)
            vm.key("shift", "right", frames=2)
            verify(vm, 2, workspace + inputs)
            vm.key("ctrl", "z", frames=2)
            verify(vm, 3, workspace + (inputs[0], workspace[1]))
            vm.key("ctrl", "y", frames=2)
            verify(vm, 4, workspace + inputs)
            click(239, 16)
            vm.frame(uniscreen.card_frames - 1)
            vm.key("shift", "right", frames=2)
            vm.key("h", frames=uniscreen.card_frames)
            move(512, 384)
            held = workspace + (inputs[0] | 1 << 44 | 1 << 46 | 522 << 48, inputs[1])
            verify(vm, 7, held)
            vm.key("q", frames=0)
            vm.wait('"resources_restored":true')
            vm.wait("bootstrap_shell.prompt")
            for key in "desktop":
                vm.key(key, frames=0)
            vm.key("ret")
            vm.wait('"kind":"desktop","status":"ok"')
            first = vm.screen("desks-relaunched", uniscreen.workspace_tab, small, quiet=True)
            vm.key("tab")
            second = vm.screen("desks-input", (518, 31, 0xAA4635), quiet=True)
            verify(vm, 7, held)
            close(vm)
        if exec_anomalous_uniscreen_desks_load(path) != held:
            raise RuntimeError("desktop did not save both desks on clean close")
        before = path.stat()
        with exec_anomalous_uniscreen_queue_boot(None, desks_profile=path) as vm:
            vm.frame()
            if vm.screen("desks-restored", small, quiet=True) != first:
                raise RuntimeError("cold boot changed Workspace")
            vm.key("tab")
            if vm.screen("desks-input-restored", quiet=True) != second:
                raise RuntimeError("cold boot changed Input")
            vm.key("ctrl", "z", frames=2)
            verify(vm, 0, None)
            close(vm)
        if not os.path.samestat(before, path.stat()):
            raise RuntimeError("idle restart replaced the desk profile")
        with exec_anomalous_uniscreen_queue_boot(None, desks_profile=path) as vm:
            vm.frame()
            vm.key("tab")
            vm.key("h", frames=uniscreen.card_frames)
            vm.screen("desks-divider", quiet=True)
            verify(vm, 1, workspace + (held[2] ^ (1 << 46), held[3]))
            close(vm)
    print("Desk resize, cancelled drag, undo, redo, shell relaunch, cold boot and held split passed")


def exec_anomalous_uniscreen_views_check(queue=None, wake=None):
    def close(vm):
        vm.command("quit")
        if vm.process.wait(timeout=10) != 0:
            raise RuntimeError("QEMU did not close cleanly")

    def keys(vm, *codes):
        for key in codes:
            vm.key(key)

    def recall(vm, label):
        keys(vm, "r", *"atlas", "spc", "2")
        vm.screen(label + "-search", uniscreen.reactor_result)
        vm.key("ret")
        pixels = vm.screen(label, (113, 221, 0xBDBAB6), uniscreen.session_caption, quiet=True)
        latest = exec_anomalous_uniscreen_profiles_latest(vm.log)[1]
        if not latest or latest[:2] != mixed:
            raise RuntimeError(f"{label} did not recall the mixed pair")
        return pixels

    # A saved Workspace initially holds Geometry and Session. Replace it
    # with Pointer and Session, then restore the live desk to its default.
    left = 62 | 195 << 10 | 430 << 20 | 398 << 30 | 1 << 42
    right = 532 | 195 << 10 | 430 << 20 | 398 << 30
    mixed = (left | 2 << 40, right)
    atlas = 1 | 20 << 6 | 12 << 12 | 1 << 18 | 19 << 24
    atlas_two = atlas | 27 << 30 | 31 << 36
    # Seed an Input child named Lab and an independent Workspace project
    # named Core. Neither may change when the Workspace child is replaced.
    lab = 12 | 1 << 6 | 2 << 12
    core = 3 | 15 << 6 | 18 << 12 | 5 << 18
    inputs = (left | 2 << 40 | 3 << 42, right, lab, 0)
    project = (left, right, core, 0)
    empty = (0,) * 4
    siblings = empty + inputs + empty + project + empty
    seed = views_struct.pack(b"UVW1", *empty, *siblings)
    expected = (*mixed, atlas_two, 0) + siblings
    applied = "workspace.views_applied"
    with tempfile.TemporaryDirectory(prefix="uniscreen-views-") as directory:
        path = Path(directory) / "Views"
        path.write_bytes(seed)
        fd = queue[1] if queue else None
        with exec_anomalous_uniscreen_queue_boot(fd, wake=wake, views_profile=path) as vm:
            vm.frame()
            keys(vm, "r", "right", "down", "down", "down", "ret", *"atlas", "ret", "esc")
            if exec_anomalous_uniscreen_views_latest(vm.log) != (left, right, atlas, 0) + siblings:
                raise RuntimeError("saved view did not capture the original desk")
            keys(vm, "r", *"poi", "ret", "r", *"atlas")
            vm.key("ctrl", "ret", frames=2)
            keys(vm, "spc", "2")
            vm.screen("views-draft", quiet=True)
            if vm.log.read_text().count(applied) != 1:
                raise RuntimeError("draft changed the published library")
            if queue:
                completed = vm.count
                vm.wait('"event":"workspace.queue_complete"', completed)
                with exec_anomalous_uniscreen_queue_renderer_pause(queue[0]):
                    vm.key("ret")
                    vm.wait('"event":"workspace.queue_retired"')
                exec_anomalous_uniscreen_queue_late_reply(fd, completed)
            else:
                vm.key("ret")
            keys(vm, "esc", "r", "right", "down", "ret")
            if exec_anomalous_uniscreen_views_latest(vm.log) != expected or path.read_bytes() != seed:
                raise RuntimeError("replacement lost the mixed view or wrote before clean close")
            vm.key("q", frames=0)
            vm.wait('"resources_restored":true')
            vm.wait("bootstrap_shell.prompt")
            for key in "desktop":
                vm.key(key, frames=0)
            vm.key("ret")
            vm.wait('"kind":"desktop","status":"ok"')
            first = recall(vm, "views-relaunched")
            if vm.log.read_text().count(applied) != 2:
                raise RuntimeError("replay, restore or recall changed the view library")
            close(vm)
        if exec_anomalous_uniscreen_views_load(path) != expected:
            raise RuntimeError("clean close lost the named view")
        before = path.stat()
        with exec_anomalous_uniscreen_queue_boot(None, views_profile=path) as vm:
            vm.frame()
            if recall(vm, "views-restored") != first:
                raise RuntimeError("cold boot changed the recalled composition")
            # The named project is itself a destination. Its child may
            # select a different instrument without changing either name.
            for key, label, pair in (("0", "project", project[:2]), ("1", "child", mixed)):
                vm.key("ctrl", key, frames=7)
                vm.screen("views-" + label, quiet=True)
                if exec_anomalous_uniscreen_profiles_latest(vm.log)[1][:2] != pair:
                    raise RuntimeError(f"workbench {label} restored the wrong composition")
            if applied in vm.log.read_text():
                raise RuntimeError("recall emitted a view edit")
            close(vm)
        if not os.path.samestat(before, path.stat()):
            raise RuntimeError("recall replaced the saved library")

        with exec_anomalous_uniscreen_queue_boot(None, views_profile=path) as vm:
            vm.frame()
            # Save the default layout as a second child. Cancel removal
            # once, then verify compaction and preservation of both owners.
            keys(vm, "r", "right", *("down",) * 4, "ret", *"art", "ret", "esc")
            art = (left, right, 1 | 18 << 6 | 20 << 12, 0)
            both = expected[:4] + art + expected[8:]
            if exec_anomalous_uniscreen_views_latest(vm.log) != both:
                raise RuntimeError("saving the second child disturbed another slot")
            vm.key("ctrl", "1", frames=7)
            vm.key("ctrl", "2", frames=7)
            if exec_anomalous_uniscreen_profiles_latest(vm.log)[1][:2] != art[:2]:
                raise RuntimeError("second child did not restore the original instruments")
            for answer in ("esc", "y"):
                keys(vm, "r", *"core", "spc", *"atlas")
                vm.key("ctrl", "ret", frames=2)
                keys(vm, "delete", answer, "esc")
                remaining = both if answer == "esc" else art + siblings
                if exec_anomalous_uniscreen_views_latest(vm.log) != remaining:
                    raise RuntimeError(f"unexpected collection after removal choice {answer}")
            if vm.log.read_text().count(applied) != 2:
                raise RuntimeError("navigation or cancelled removal edited the library")
            close(vm)
        if exec_anomalous_uniscreen_views_load(path) != art + siblings:
            raise RuntimeError("deleting the first child failed to promote its sibling")
    print("Reactor save, replace, relaunch, cold boot, workbench navigation and removal passed")


# The guest owns guide contents. A host launch can request one fixed
# function key, never a path, a command or a sequence of text input.
tutor_keys = {"library": "f1", "card-settings": "f2", "display": "f3",
              "shortcuts": "f4", "workbench": "f5"}


def exec_anomalous_uniscreen_queue_run(vm, tutor):
    if tutor is not None:
        key = tutor_keys[tutor]
        vm.frame()
        vm.key(key)
    return vm.process.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("run", "smoke", "reference", "guest-check",
                                         "canvas-check", "desks-check", "views-check"),
                        help="open GTK, test Radeon or Mesa, or check the guest, Canvas, Desks or Views")
    parser.add_argument("binary", type=Path, nargs="?", help="path to the Linux Vesper Radeon queue-host (omit for a CPU run)")
    required = parser.add_mutually_exclusive_group()
    required.add_argument("--require-sdma", action="store_true",
                          help="require the logical SDM1 copy profile")
    required.add_argument("--require-sdma-va", action="store_true",
                          help="require SDM2 with guest GPU addresses")
    parser.add_argument("--timer-only", action="store_true",
                        help="omit the optional completion channel and use the original host CLI")
    parser.add_argument("--canvas-profile", type=Path, metavar="PATH",
                        help="restore and save Canvas choices on clean window close (run only, "
                             "omit the renderer binary for CPU)")
    parser.add_argument("--desks-profile", type=Path, metavar="PATH",
                        help="restore both card arrangements and save committed edits on clean close (run only)")
    parser.add_argument("--views-profile", type=Path, metavar="PATH",
                        help="restore named Reactor views and save confirmed edits on clean close (run only)")
    parser.add_argument("--tutor", choices=tutor_keys,
                        help="open one Tutor guide after the desktop presents its first frame (run only)")
    args = parser.parse_args()
    if args.tutor is not None and args.mode != "run":
        parser.error("--tutor requires run")
    if args.views_profile is not None and args.mode != "run":
        parser.error("--views-profile requires run")
    if args.desks_profile is not None and args.mode != "run":
        parser.error("--desks-profile requires run")
    if args.canvas_profile is not None and args.mode != "run":
        parser.error("--canvas-profile requires run")
    if not image.is_file():
        parser.error(f"missing guest image {image}")
    if args.mode == "guest-check":
        if args.binary or args.require_sdma or args.require_sdma_va or args.timer_only:
            parser.error("guest-check takes no renderer or options")
        exec_anomalous_uniscreen_queue_guest_check()
        return 0
    profile_check = {"views-check": exec_anomalous_uniscreen_views_check,
                     "desks-check": exec_anomalous_uniscreen_desks_check,
                     "canvas-check": exec_anomalous_uniscreen_canvas_check}.get(args.mode)
    if profile_check and not args.binary:
        if args.require_sdma or args.require_sdma_va or args.timer_only:
            parser.error("renderer options require a queue-host binary")
        profile_check()
        return 0
    if not args.binary:
        if args.mode == "run" and not (args.require_sdma or args.require_sdma_va or args.timer_only):
            print("Close the QEMU window to stop. The guest is using its CPU renderer.", flush=True)
            with exec_anomalous_uniscreen_queue_boot(
                    None, interactive=True, canvas_profile=args.canvas_profile,
                    desks_profile=args.desks_profile, views_profile=args.views_profile) as vm:
                return exec_anomalous_uniscreen_queue_run(vm, args.tutor)
        parser.error("a queue-host binary is required")
    with exec_anomalous_uniscreen_queue_session(
            args.binary, args.mode, timer_only=args.timer_only) as (queue, wake):
        _, fd, provider = queue
        if args.require_sdma and os.pread(fd, 4, 28) != sdma_tag:
            raise RuntimeError("the renderer did not offer guest-directed Radeon copies")
        if args.require_sdma_va and os.pread(fd, 4, 28) != sdma_va_tag:
            raise RuntimeError("the renderer did not offer guest GPU addresses")
        if profile_check:
            profile_check(queue, wake)
            return 0
        if args.mode == "run":
            print("Close the QEMU window to stop. The guest keeps its CPU renderer if the queue retires.",
                  flush=True)
            with exec_anomalous_uniscreen_queue_boot(
                    fd, interactive=True, wake=wake, canvas_profile=args.canvas_profile,
                    desks_profile=args.desks_profile, views_profile=args.views_profile) as vm:
                return exec_anomalous_uniscreen_queue_run(vm, args.tutor)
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
