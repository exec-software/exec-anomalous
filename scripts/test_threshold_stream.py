"""Exercise the on-disk Threshold loader, including its real-mode failures, in TCG."""

import argparse
from pathlib import Path
import struct
import subprocess
import tempfile
import time


maximum_file = 4 * 1024 * 1024
load_address = 0x100000


def fnv_1a(data):
    value = 0x811c9dc5
    for byte in data:
        value = ((value ^ byte) * 0x01000193) & 0xffffffff
    return value


def kernel(directory, size, bss_size):
    # Compare all relocated bytes (including this entry), zeroed BSS and the
    # guard immediately after BSS against an independent copy at 8 MiB.
    source = f"""
        movl ${load_address}, %esi
        movl $0x800000, %edi
        movl ${size + bss_size + 1}, %ecx
        cld
        repe cmpsb
        movl $0x11, %eax
        jne 1f
        movl $0x10, %eax
    1:  outl %eax, $0xf4
        hlt
    """
    subprocess.run(["as", "--64", "-o", "entry.o"], input=source.encode(), cwd=directory, check=True)
    subprocess.run(["objcopy", "-O", "binary", "-j", ".text", "entry.o", "entry"],
                   cwd=directory, check=True)
    # Distinct sectors make skipped, repeated and reordered transfers visible.
    data = bytearray().join(struct.pack("<I", 0xa5a50001 + i) * 128
                            for i in range((size + 511) // 512))
    entry = (directory / "entry").read_bytes()
    data[:len(entry)] = entry
    return data[:size]


def boot(directory, disk, size, *, bss_size=4096, corrupt=False, memory=None, error=None):
    data = kernel(directory, size, bss_size)
    start, = struct.unpack_from("<Q", disk, 512 + 56)
    sectors = (size + 511) // 512
    struct.pack_into("<III", disk, 512 + 64, size, memory or size + bss_size, sectors)
    struct.pack_into("<II", disk, 512 + 84, load_address, fnv_1a(data))
    struct.pack_into("<I", disk, 512 + 16, fnv_1a(disk[512 + 20:512 + 96]))
    (directory / "reference").write_bytes(data + bytes(bss_size) + b"\xa5")
    (directory / "poison").write_bytes(b"\xa5" * (bss_size + 1))
    if corrupt:
        data[-1] ^= 1
    # Nonzero sector padding must be excluded from both file and checksum.
    disk[start * 512:(start + sectors) * 512] = data.ljust(sectors * 512, b"\xcc")
    (directory / "disk.img").write_bytes(disk)
    command = [
        "qemu-system-x86_64", "-accel", "tcg", "-m", "16M", "-no-reboot",
        "-display", "none", "-serial", "none", "-nic", "none", "-monitor", "stdio",
        "-drive", "format=raw,file=disk.img,if=ide,snapshot=on",
        "-device", "isa-debug-exit,iobase=0xf4,iosize=4",
        "-device", "loader,file=reference,addr=0x800000,force-raw=on",
        "-device", f"loader,file=poison,addr={load_address + size},force-raw=on",
    ]
    # Read VGA text through the monitor. A timeout or a reset cannot count as
    # rejecting a malformed image, even if the kernel never ran.
    screen = directory / "vga"
    screen.unlink(missing_ok=True)
    with subprocess.Popen(command, cwd=directory, stdin=subprocess.PIPE,
                          stdout=subprocess.DEVNULL, bufsize=0) as vm:
        try:
            deadline = time.monotonic() + 30
            while vm.poll() is None and time.monotonic() < deadline:
                try:
                    vm.stdin.write(b"pmemsave 0xb8000 4000 vga\n")
                except BrokenPipeError:
                    vm.wait(timeout=5)
                    break
                time.sleep(0.05)
                if screen.exists():
                    text = screen.read_bytes()[::2]
                    if error and error in text:
                        return
                    failure = text.partition(b"Threshold: ")[2][:64].rstrip()
                    if failure == b"invalid manifest" or failure.endswith(b"failed"):
                        raise AssertionError(f"Unexpected Threshold failure: {failure!r}")
            if error or vm.returncode != 33:
                raise AssertionError(f"Expected {error or 'verified kernel'}, got exit {vm.returncode}")
        finally:
            if vm.poll() is None:
                vm.kill()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("image", type=Path)
    disk = bytearray(parser.parse_args().image.read_bytes())
    if disk[512:528] != struct.pack("<8sII", b"THRESHLD", 1, 96):
        raise ValueError("Expected a Threshold v1 disk image.")
    with tempfile.TemporaryDirectory() as temporary:
        directory = Path(temporary)
        partial = 384 * 1024 + 1
        # Without BSS the guard catches even one byte of copied sector padding.
        boot(directory, disk, partial, bss_size=0)
        boot(directory, disk, partial + 510)
        boot(directory, disk, partial, corrupt=True, error=b"Threshold: kernel load failed")
        boot(directory, disk, maximum_file)
        boot(directory, disk, maximum_file + 1, error=b"Threshold: invalid manifest")
        boot(directory, disk, partial, memory=24 * 1024 * 1024,
             error=b"Threshold: memory discovery failed")
    print("Threshold stream verified through 4 MiB, including partial sectors and three refusals.")


if __name__ == "__main__":
    main()
