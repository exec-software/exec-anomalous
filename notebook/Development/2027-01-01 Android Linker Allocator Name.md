---
title: "Anomalous — Bionic names its first allocator page"
date: 2027-01-01
tags: [android, ndk, bionic, elf, x86-64, qemu, memory]
status: measured
---

# Bionic names its first allocator page

On [Anomalous 2e114ea](https://github.com/exec-software/exec-anomalous/commit/2e114ea7e31a691ced0e252d9df7aad973d0593b)
the pinned Android 16 x86-64 linker writes to its first allocator page
and asks for a second. The guest retires the caller at that request.
Entry into the dynamic API 35 program is still ahead.

## How to tell the requests apart

The instruction and stack pointer repeat, so neither identifies which
allocation is pending. The last two words of each scheduler ticket
show how the launcher advanced.

| Sequence | System call instruction | Ticket pair | What happened |
| --- | --- | --- | --- |
| 23 | `0x600bc678` | 45, 46 | The first `mmap` returned `0x1c0000000`. |
| 24 | `0x600bbe18` | 47, 48 | The observer proposed 1. The kernel refused and then accepted 0 on retry. |
| 25 | `0x600bc678` | 49, 50 | The second `mmap` stayed pending. |

Both allocations requested `[0, 4096, 3, 0x22, 0xffffffff, 0]` with
`RSP=0x7fff0000e7f8`. In live debugger checks at 96 and 320 MiB,
the first page was zero on return from the naming call. The page had
nonzero bytes by the second allocation request. The name remained
`bionic_alloc_small_objects` including its NUL in the interpreter.
The adjacent addresses and signal stack guard remained inaccessible.
The registered thread word, RELRO and sealed globals survived the call.

## Reproduction

Use the [v11 fixture instructions](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/f7265c40ccaa48bd3a78aec7cb1586e76c68e266/README.md)
and run `./djinn run -- android-linker-smoke`. Check the last
`allocator_name_reply`, `held` and `passed` records. Launch 21 has
25 requests, 24 returns, 104 native operations and three retired tasks.

A clean checkout reproduced the guest disk, source input and observer
with debug information stripped. Each QEMU TCG boot had 578 records,
including 14 boot records. Across all 21 launches the guest reported
261 calls, 240 returns, 1,186 native operations and 63 retired tasks.
Both runs preserved the [earlier 512 Android records](2026-12-31%20Android%20Linker%20Allocator%20Page.md)
byte for byte. Free frame counts returned to 24,038 and 81,382.

| Measured input or output | SHA-256 |
| --- | --- |
| Guest disk | `c9a35f13c2ae2f6c094036e076f7853b3454ab0dc338f5821c6b34684595dd7d` |
| Android source | `a6068a9a0a635467269571de33e2758c76d6142f10c65d74a2d2dd76464ecbfd` |
| 564 Android records with original line endings | `5ab0c5af6b1e6b62ccb82e1bcfdcff24be75ef71fce5a04bbf41727b48b9ccb8` |

## Size constraints

The first build retained Linux file and mapping handlers in the
Android kernel. Its resident end was `0x20e000`. With explicit profile
selection it returned to `0x1f9000`, below the existing `0x200000`
ceiling. Shared request checks in the observer leave 74 of its 4,096
executable bytes free.

The observed log occupied 539,660 bytes, with a longest record of
1,881 bytes excluding line endings. Boot timing fields can change the
total. [ADR 0409](../../docs/adr/0409-name-bionics-first-allocator-page.md)
records the Android-only 576 KiB limit and 4 KiB record limit.
