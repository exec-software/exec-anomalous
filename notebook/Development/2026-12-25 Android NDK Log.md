---
title: "Anomalous — Android x86-64 NDK startup"
date: 2026-12-25
tags: [android, ndk, bionic, elf, x86-64, qemu]
status: measured
---

# Android x86-64 NDK startup

Two different programs answer two different questions. The first puts
NDK-compiled code in an Anomalous guest. The second establishes the real
Bionic startup target using a conventional Android executable. The
[reproduction guide](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) covers both.
[ADR 0212](../../docs/adr/0212-start-android-with-the-native-ndk.md)
records the limits.

## Guest execution

With Android NDK `30.0.16248370` and its x86-64 API 35 Clang driver, the
guest client had 8,174 bytes of RX data and 136 initialized bytes in an
8 KiB RW mapping. Its two-segment deployed ELF was 12,424 bytes. The
existing 96-byte manifest and the kernel remained unchanged.

QEMU TCG at 96 and 320 MiB ran the ordinary and queued-fault scenarios.
In each scenario a trace of the deployed code showed these blocks in order.

| Address | Observation |
| --- | --- |
| `0x401b34` | Enter the C function from the NDK-assembled entry at `0x400000`. |
| `0x401c48` | Compare the raw syscall result with `-ENOSYS`. |
| `0x401c4e` | Take the success path and prepare the arguments. |
| `0x401690` | Enter the Rust editor body. |

The addresses are observations of this build. The wrapper checks named
call targets. It does not require these offsets across compiler releases.
When counting TCG visits we excluded a block only when QEMU immediately
reported a stop before execution for the same block and guest address.

The normal route delivered seven surfaces and six input records with
matching acknowledgements. Both tasks exited. The fault route discarded
one queued surface and the peer exited. The guest reported matching
hashes and pixels and restored its resources. A separate host capture
verified the 384 × 24 editor strip. Replaying the same boot image with
KVM and the host CPU also passed both sizes. All four debug-exit runs
returned QEMU status 33. No Bionic code was linked into this client.

## Standard Android executable

The unmodified NDK link of [hello.c](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/hello.c)
requested `/system/bin/linker64`. The following inputs came from a local
build and the Android 16 API 36 Google APIs x86-64 SDK image, revision 7.
We checked the same four SHA-256 values inside a fresh emulator before
running the command. These hashes identify this experiment only.

| Image | Bytes | Planned 4 KiB pages | SHA-256 |
| --- | ---: | ---: | --- |
| `anomalous-hello` | 5,768 | 4 | `b64b3957f9c6d26aab841197af31f406a7a7eb17bf8ad6714f4a5fed94a5358f` |
| `linker64` | 2,062,624 | 418 | `781ba95a7bfb45a33147d2cb8b3f5d3ae541a955db431705d8ba0fb08c6c1052` |
| `libc.so` | 1,145,648 | 280 | `3cafb99b0a47ad0577cfea47cc62c306e8e60103c3a0a64bc38df1c10015ee87` |
| `libdl.so` | 50,760 | 7 | `bfc1c007b9ec9ec95c21c1d1a80caa89b2056da4eefd46e1b836d7968f275e83` |

The host plan placed the executable at bias `0x40000000`, the linker at
`0x60000000`, libc at `0x80000000` and libdl at `0xa0000000`. LOAD
alignment was 16 KiB. The planned entry was `0x60044000` with
`AT_ENTRY=0x40004600` and `RSP=0x7fff0000ff00`. The stack held one
argument, `/data/local/tmp/anomalous-hello`, an empty environment and the
eight core auxiliary entries. These are review addresses, independent of
the emulator's randomized runtime layout.

The stock emulator printed `Android on Anomalous` followed by a newline
and exited zero. Three additional runs under the emulator's `strace`
with an empty environment produced the same 21 bytes. Counting after
`execve` and including `exit_group`, we saw 881, 881 and 887 calls across
30 distinct syscall numbers. The sole write occurred at call 870, 870
and 876 respectively. The counts varied even for identical inputs.
Avoid requiring one fixed transcript for all Android boots.

Each run began with `arch_prctl(ARCH_SET_FS)`, `getpid`, `gettid`, a
12 KiB anonymous mapping and `set_tid_address`. Each later set FS again.
The first pointer was near the process stack, consistent with the
[temporary thread control block in Bionic](https://android.googlesource.com/platform/bionic/+/main/linker/linker_main.cpp#717).
The traces also opened `/linkerconfig/ld.config.txt`, `libnetd_client.so`,
`libc++.so` and `libm.so`. The explicit DT_NEEDED graph alone cannot
describe every file the process will request.

## Next execution gate

Keep the reference inputs pinned, review the linker's early mapping and
CPU requirements, then reach its first thread-pointer request inside
Anomalous. Verify ownership of the actual target and restore FS across
task switches and teardown. The existing Linux proof expects a different
call order and a dedicated TLS mapping. Neither assumption qualifies
the early Android stack pointer.

## Regression results, completed 2026-12-26

All 22 targets passed on the source at `663d35a`. The six build trees
matched across 1,170 non-Markdown files. The full `make check` log
matched all 419 recipe commands in order, including the new adapter's
35 tests and both host and freestanding Clippy checks. All 15 additional
targets in [the repository checklist](../../AGENTS.md) passed.

The six extra targets were both Android checks, the original Linux
application comparison and the three pinned Linux loader tests for
`true`, `echo` and `cat`. The Android and ordinary Linux editor images
were built separately. A second Android build reproduced the same boot
disk and public frame. The host inspector rejected each of the three
glibc programs as an Android program, rejected a final file one byte over
the aggregate input budget, and preserved an existing evidence directory.
