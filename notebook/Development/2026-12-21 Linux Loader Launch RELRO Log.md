---
title: "Anomalous — Linux loader executable and interpreter RELRO"
date: 2026-12-21
tags: [linux, elf, veil, qemu, memory, relro]
status: measured
---

# Linux loader executable and interpreter RELRO

[ADR 0205](../../docs/adr/0205-protect-the-launched-linux-images.md)
extends the [libc checkpoint](2026-12-21%20Linux%20Loader%20Libc%20RELRO%20Log.md).
The public branch `codex/linux-loader-executable-relro` holds the first
change in `1b62b2e` and `58968b9`. The branch
`codex/linux-loader-interpreter-relro` includes both commits and adds
`992f1cb` and `5009a51`.

## Three consecutive read-only requests

The pinned interpreter received zero for each of these calls. All three
reductions were live together on the same caller root in scenario 20.
Every range below has an exclusive upper bound.

| Sequence | Owner | Read-only after the reply | Still writable |
| --- | --- | --- | --- |
| 22 | Private libc | `0x100200000..0x100204000` | `0x100204000..0x100206000` |
| 23 | Original executable | `0x40005000..0x40006000` | `0x40006000..0x40007000` |
| 24 | Original interpreter | `0x60036000..0x60038000` | `0x60038000..0x6003a000` |

The executable's `PT_GNU_RELRO` covers offsets `0x5c90..0x6000`.
The interpreter's covers `0x36360..0x38000`. Rounding each start down
and adding the corresponding load bias gives the observed requests.
The owner preserved the relocated prefixes and kept all twelve data
frames distinct and non-executable.

Scenario 18 still holds the executable request. Scenario 19 commits
it and stops at the interpreter request after 957 native calls and
37 context queries. Scenario 20 commits both and stops after 966 native
calls and 39 context queries. The supervisor retires all three tasks
and restores the original launch tree in each case.

## What the writable pages taught us

The first interpreter run failed a byte comparison after resumption.
A diagnostic run isolated four changed bytes at offsets `0x258..0x25c`
of the fourth page. This page lies outside the protection request.
The final test compares all 16,384 bytes while the caller is suspended,
on both sides of the permission change. After resumption it compares
the 8,192 protected bytes and rechecks all four translation paths.
The event reports both lengths. Its three checksums cover the same
protected prefix. The actual comparison uses bytes, including the part
of the first page before the ELF segment starts.

The mapping tests interrupt installation and withdrawal on each leaf.
They exercise both possible outcomes of an incomplete store and a
failed readback. While a change is unresolved the owner cannot admit
the mapping. Restoration preserves Accessed and Dirty history and
withdraws the interpreter before the executable.

## Replay

Use the [reviewed Linux inputs](../../readme.md#pinned-linux-regression-inputs).
Use the same 16-byte `ANOMALOUS_LINUX_LOADER_RANDOM` file to compare
builds and verify each transcript against its matching artifacts.

```sh
make linux-loader-entry-smoke
cargo xtask verify-linux-loader-entry-transcript build/qemu_linux_loader_entry_96M.log
cargo xtask verify-linux-loader-entry-transcript build/qemu_linux_loader_entry_320M.log
```

On the executable checkpoint a second build reproduced the TCG logs
byte for byte. On the interpreter checkpoint all 958 records matched
between the two builds at each RAM size except the interpreter's three
digest fields. Those three values agreed within each run. The boot
images, loadable veil segments, source blobs, startup stacks, plans and
random bytes matched between the builds of each checkpoint.

The executable checkpoint preserved all 273 earlier syscall observations
and 254 replies. The interpreter checkpoint preserved all 297 observations
and 277 replies from its predecessor. Each comparison uses the preceding
build on the same engine with the same RAM size.

The executable verifier refused 26 altered transcripts at each TCG
memory size. The interpreter verifier refused 43 at each size, including
coordinated register edits, reused physical frames, changed permissions,
premature restoration, incorrect comparison lengths and a different
valid syscall site in libc. The final focused runs passed 178 protocol
tests, 137 mapping tests and 96 loader verifier tests.

The all-feature kernel and xtask suites passed at each checkpoint.
The executable build ran 870 kernel and 541 xtask tests. The interpreter
build ran 874 and 545 respectively. Both passed the 15 required targets
and 23 additional regressions. The separate write and zero-fill mapping
smokes passed.
The native Antimatter comparison passed for both conversation schemas,
including keyboard selection, scrolling, continuation, refused saves
and exact three-page cold reopen.

## Guest measurements

Each pair used one boot image and the same two input blobs. TCG ran
with the Nehalem model and KVM used the host CPU. Both RAM pairs
differed by 57,344 free frames. All syscall observations, replies,
terminal copies, containment records, outcomes and RELRO translation
paths agree between engines at the same RAM size. The live libc and
interpreter digests can differ between engines.

| Last reply | Engine | RAM in MiB | Records per boot | Bytes in each trace |
| --- | --- | --- | ---: | --- |
| 23 | TCG | 96 and 320 | 885 | 968,128 |
| 23 | KVM | 96 and 320 | 885 | 968,129 |
| 24 | TCG | 96 | 958 | 1,051,117 |
| 24 | TCG | 320 | 958 | 1,051,114 |
| 24 | KVM | 96 and 320 | 958 | 1,051,115 |

## Next request

Libc executes `syscall` at `0x10011d492`, with FS still at
`0x140001180`. The pending request is
`prlimit64(0, RLIMIT_STACK, NULL, 0x7fff0000faa0)`. The output address
is eight bytes above the observed stack pointer. The null third
argument requests no update. Continue by checking the output range on
the retained caller stack and binding the reply to this exact request.
No stack-limit value has been returned. Entry into the main executable
and Linux exit remain unobserved.

The transcript uses 958 of 960 records. Its size limit is 1,040 KiB.
The linked veil ends its executable segment at `0x407e39`, leaving
455 bytes within the current eight pages. Recheck both budgets before
adding another scenario.
