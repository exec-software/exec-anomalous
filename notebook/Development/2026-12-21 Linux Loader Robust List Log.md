---
title: "Anomalous — Linux loader robust-list registration"
date: 2026-12-21
tags: [linux, elf, veil, registration, qemu]
status: measured
---

# Linux loader robust-list registration

[ADR 0202](../../docs/adr/0202-register-the-pinned-linux-loader-robust-list.md)
extends the [previous comparison](2026-12-21%20Antimatter%20Comparison%20Baseline%20Log.md#linux-loader-handoff).
The implementation at `8bf234a` includes the native conversation baseline.

## Reproduction

Select the [reviewed Linux files](../../readme.md#pinned-linux-regression-inputs).
The host libc package had changed, so this run used the retained executable,
interpreter and libc with all three hash checks intact. Run the following
at the implementation checkpoint, before rebuilding any inputs.

```sh
make linux-loader-entry-smoke
cargo xtask verify-linux-loader-entry-transcript build/qemu_linux_loader_entry_96M.log
cargo xtask verify-linux-loader-entry-transcript build/qemu_linux_loader_entry_320M.log
```

The first experimental boot returned from the new request and restored
resources, then failed final qualification. Its mapping check still ended
at scenario 15. Repeating the test with the common scenario limit passed.
The old failed trace is excluded from the results.

## Results

The 96 and 320 MiB guests each produced 684 records across 17 lifetimes
on both TCG and KVM. All four runs used the same boot image and inputs.
The previous 207 syscall boundaries and 191 caller replies matched the
earlier 16 lifetimes field for field at each memory size. The two guests
differed by 57,344 free frames. A clean build produced a fresh 16-byte
startup random value. The only change in each decoded transcript was the
source checksum in the 17 ready records.

The new lifetime recorded 21 calls, 20 returns, 935 native calls and
31 context queries. The TID word changed from zero at commit to one at
retirement. The robust-list head at `0x140001460` stayed self-linked with
offset −32 and no pending operation. The interpreter received zero at
sequence 20 and reached `rseq` at instruction `0x60014ff4`. The terminal
frame stayed unchanged. All three tasks retired and resource accounting
returned to its starting value.

The 741,038-byte TCG transcript exceeded the old 704 KiB ceiling. Only
the loader transcript budget grew, to 768 KiB. All 81 focused verifier
tests passed. Replaying altered guest logs rejected a changed register,
an inconsistent length, three matching but incorrect head samples,
a changed retirement TID and an omitted registration record.

## Next observation

On Linux, the same pinned interpreter and libc ran the pinned `true`
both normally and with `strace` returning `ENOSYS` for `rseq`. Both
processes exited with status zero. The interpreter handles that error by
storing −2 at FS offset `0x924`. A separate one-lifetime TCG experiment
returned the error and reached a four-page read-only `mprotect` request.
That experiment was excluded from the 17-lifetime registration results.
