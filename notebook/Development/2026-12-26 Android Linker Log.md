---
title: "Anomalous — Android 16 linker entry"
date: 2026-12-26
tags: [android, ndk, bionic, elf, x86-64, qemu]
status: measured
---

# Android 16 linker entry

The API 35 command and Android 16 `linker64` matched the two files used
in the [stock emulator runs](2026-12-25%20Android%20NDK%20Log.md). The
new guest boot reached Bionic's first `arch_prctl(ARCH_SET_FS)` and
stopped there. The application entry point has yet to execute in Anomalous.

[Run it locally](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) ·
[Decision](../../docs/adr/0213-observe-the-android-linker-first-call.md)

## Launch

The 5,768-byte PIE, 2,062,624-byte interpreter and 256-byte initialized
stack tail formed one 2,068,648-byte import. The input needed 506 source
frames. Its SHA-256 was
`a6068a9a0a635467269571de33e2758c76d6142f10c65d74a2d2dd76464ecbfd`.
The 64 KiB stack matched the separate host plan byte for byte. The nine
regions mapped four program, 418 interpreter and 16 stack pages. The
native observer and peer shared a build with 848 initialized RX bytes and
168 initialized RW bytes. No library file source was supplied.

## First call

The QEMU TCG Nehalem runs at 96 and 320 MiB produced the same request
and saved registers. The addresses below belong to the fixed launch
layout. The stock emulator used randomized addresses.

| Observation | Value |
| --- | --- |
| Initial RIP, RSP | `0x60044000`, `0x7fff0000ff00` |
| Program entry from `AT_ENTRY` | `0x40004600` |
| `syscall` instruction | `0x600bd455`, bytes `0f 05` |
| Return RIP and RCX | `0x600bd457` |
| RSP and R11 | `0x7fff0000fac8`, `0x246` |
| Number, operation | `158`, `0x1002` |
| Requested FS base | `0x7fff0000fe28` |
| Remaining arguments, incoming FS base | All zero |

A second check used QEMU execution logging with block chaining disabled.
It filtered the program text and the linker's executable addresses. The
first block began at the linker entry, and the last at `0x600bd450`,
the wrapper containing the observed instruction. No program entry block
appeared. This check accompanied the local test kit.

The native observer read one 80-byte invocation. All 22 saved frame
words remained unchanged. There were five native calls, zero committed
replies and zero returns to the foreign caller. The peer completed.
All three tasks retired. The allocator recovered 980 data pages, 28
table frames and 22 leases. Free frames increased by 57,344 between
the two RAM sizes.

## Refusals

Four separate 96 MiB guest boots tested provisioning. Omitting the
source or supplying it under the ordinary Linux name reported
`linux_source_missing`. Truncating it by one byte reported
`linux_source_size`. Changing one byte without changing the length
reported `linux_source_hash`. Each stopped before a foreign call and
returned QEMU status 35. The positive runs returned status 33.

The host tests change each byte of the request and both saved frames.
They also change the same preserved register in both copies, alter
the syscall instruction while updating the source checksum and reject
missing, duplicated or extended evidence.

## Temporary thread control block

For two additional boots, a local QEMU debugger stopped on a hardware
breakpoint at `0x600bd455` before executing the syscall. Both RAM sizes
showed user selector `0x33`, FS base zero, RDI `0x1002` and RSI
`0x7fff0000fe28`. We read three words relative to RSI.

| Offset | Value | Location |
| --- | --- | --- |
| `0` | `0x7fff0000fe28` | Self pointer on the initial stack |
| `8` | `0x6019d088` | Within the linker mapping |
| `0x40` | `0x60015058` | Within the linker mapping |

After detaching, both boots completed the same transcript verification.
The debugger read is a separate observation. The automatic guest test
compares the request and registers and does not inspect the block.

## Next experiment

The requested address is 216 bytes below the initial RSP and only
eight-byte aligned. Establish the bounds and ownership of Bionic's
temporary thread control block within the writable stack. Test restoration
on dispatch and teardown before letting Bionic resume to `getpid`. The
later glibc thread-pointer policy assumes a different mapping.

## Regression results

All 23 targets passed for `d907fce`. The six build trees matched across
1,173 non-Markdown files. The full `make check` log contained all 422
recipe commands in order, including 802 kernel tests with the Android
feature, 890 with all features and 576 xtask tests.

The other 15 [repository checks](../../AGENTS.md) passed, including
normal-image exclusion. The seven additional targets were the three
Android checks, the Linux application comparison and the Linux loader
boots for `true`, `echo` and `cat`. The Android linker boots used QEMU
TCG and an explicit `fw_cfg` file. The VirtualBox script tests ran as
part of `make check`. No VirtualBox linker boot was attempted.

Two independent builds of the Android image produced the same disk
bytes, deployed observer, source, plan, initial stack and serial logs.
The observer ELF files matched after stripping debug information. The
only report difference was the digest of that unstripped ELF.
