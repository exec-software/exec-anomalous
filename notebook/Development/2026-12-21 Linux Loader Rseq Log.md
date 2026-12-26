---
title: "Anomalous — Linux loader rseq fallback"
date: 2026-12-21
tags: [linux, elf, veil, qemu, rseq]
status: measured
---

# Linux loader rseq fallback

[ADR 0203](../../docs/adr/0203-return-unavailable-for-the-loader-rseq-probe.md)
extends the [robust-list proof](2026-12-21%20Linux%20Loader%20Robust%20List%20Log.md).
The implementation is `d172782` on `codex/linux-loader-robust-list`.

## Replay

Use the [reviewed inputs](../../readme.md#pinned-linux-regression-inputs).
Run the verifier against the same build directory that produced the logs.
An independent checkout receives new startup random bytes.

```sh
make linux-loader-entry-smoke
cargo xtask verify-linux-loader-entry-transcript build/qemu_linux_loader_entry_96M.log
cargo xtask verify-linux-loader-entry-transcript build/qemu_linux_loader_entry_320M.log
```

## What a returned error proves

The last two lifetimes both record `0xffffffffffffffda` for request 21.
In scenario 16 the request never returns. In scenario 17 a scalar reply
with the same bits reaches the caller, and the interpreter goes on to
make another syscall. The caller frame changes only in RAX. The proof
requires the matching correlation, zero copied bytes and the same FS
base. It retires both registrations under the new held request.

The new lifetime records 22 calls, 21 returns, 939 native calls, 33
context queries and three retired tasks. For each memory size and engine, the
228 syscall boundaries and 211 replies from the first 17 lifetimes
matched the registration checkpoint field for field.

| QEMU engine | Guest RAM | Records per boot | Bytes per log | Verified outcome |
| --- | --- | ---: | ---: | --- |
| TCG | 96 and 320 MiB | 748 | 813,044 | 21 replies, request 22 held |
| KVM | 96 and 320 MiB | 748 | 813,045 | 21 replies, request 22 held |

The four guests used the same image and firmware inputs. Each pair
differed by 57,344 free frames. All four transcripts passed independent
verification. With fresh startup random bytes, an independent TCG build
changed only the source checksums and the final anonymous-memory checksum
in scenario 17. Rebuilding there with the original 16 bytes via
`ANOMALOUS_LINUX_LOADER_RANDOM` reproduced both entire logs byte for byte.

The per-loader ceilings are 768 records and 832 KiB. The userspace
veil ends at `0x407fd9`, leaving 39 bytes in the current eight-page code
region. Check the linked size before adding further policy.

All 84 focused verifier tests passed. Six edits to a real transcript
were rejected. They substituted a suspended call, a consistent success
result, a stale correlation, a changed unused register, a different
protection mask and a spurious copy. The measured register tuple
belongs to this one binary. The veil applies policy only to the actual
arguments.

## Regression checks

The full `make check` run completed all 450 commands in order and exited
successfully. The independent boot runs passed the 15 required targets
and 23 additional regressions. The native Antimatter reader and fixed
three-page replay both passed `make native-renderer-comparison-smoke`
with the provisioned Matrix packages.

## Next request

The unchanged interpreter issued syscall 10 at `0x60025db9` with
`mprotect(0x100200000, 0x4000, PROT_READ)`. It requested a read-only
range of four pages. The [GNU linker documentation](https://sourceware.org/binutils/docs/ld/Options.html)
describes the purpose of the ELF `PT_GNU_RELRO` segment. In the pinned
libc, that segment starts at virtual offset `0x200c60` with a size of
`0x33a0`. Rounding the start down to a page boundary and adding the
sequence-11 mapping base gives the exact request.

| Guest address range, end exclusive | Current owner and requested effect |
| --- | --- |
| `0x100200000..0x100204000` | First four private libc pages from sequence 14. Remove write access while retaining their relocated contents. |
| `0x100204000..0x100206000` | Last two pages from the same mapping. Keep them writable. |
| Starting at `0x100206000` | Sequence-15 zero-backed mapping. Keep its ownership and permissions intact. |

No permission change occurs in this checkpoint. The next step needs to
verify the live backing, preserve the adjacent leaves and translation
state, and observe the result before resuming the loader.
