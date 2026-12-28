---
title: "GetKey x64 delivered after boot"
date: 2026-12-27
tags: [compatibility, windows, pe, x86-64, ny, qemu, kvm]
status: measured
---

# GetKey x64 delivered after boot

Built the [loader](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/main/README.md#build-once-and-launch-a-separate-file)
with `NY_RUNTIME_DIR` unset and `ANOMALOUS_GETKEY_EXE` pointing to a
missing file. The build used the pinned freestanding SDK. Supplied
[LTR Data's 2016 executable](2026-12-27%20GetKey%20x64.md) separately
and booted the saved disk in QEMU 8.2.2. The explicit key `A` echoed
unchanged and returned 97. The prompt supplied `x` and returned 120.
A third launch from a separately extracted loader bundle echoed `7` and
returned 55. All seven build artifacts retained their original hashes.

## What changed on disk

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| Loader disk | 16,777,216 | `1cece5510705fa09a632008733f6163127f713f1b598fbd9be0fa7d3bca9762d` |
| External `getkey.exe` | 9,864 | `2f27a4973bb8a036a1383daac8be8bb2f775d39da37da4e080ca6536e7432cea` |

Compared the loader disk with the [previous disk](2026-12-27%20GetKey%20guest%20loading.md)
using exact byte sequences. The previous disk held one copy each of the
file, its 154 code bytes and its 230 original read-only bytes. The new
disk held zero of each and one copy of the 32-byte file digest. The
7,842-byte planner and 8,168-byte empty template were byte-identical
between the two builds. The guest supplied the digest it computed from
the received file in each successful transcript.

## Same-disk checks

The five TCG cases and all 95 printable KVM cases used one disk and
96 or 320 MiB of RAM. Echo and exit agreed with Wine 9.0. Each success
recorded planner retirement and receive-buffer release before native
task entry. All 600 subsequent release records restored 24,139 or 81,483
free frames with no owned data or table frames, tasks, circles or mappings.

| Input on COM1 | Observed refusal | Traced planner transfers |
| --- | --- | ---: |
| Changed version | `ny_plan_frame_invalid` | 0 |
| Wrong length | `ny_plan_length_invalid` | 0 |
| Wrong trailer | `ny_plan_trailer_invalid` | 0 |
| Only 200 bytes of the file | `ny_plan_transfer_failed` | 0 |
| Unknown import | `ny_plan_declined` | 0 |
| Paired import swap | `ny_plan_policy_mismatch` | 7 |
| First instruction byte changed | `ny_plan_digest_mismatch` | 7 |

No refusal trace reached GetKey. A separate QEMU harness also sent
nothing, changed only the last byte of the file, or supplied byte 31
as the key after a valid transfer. Both TCG and KVM reported transfer
failure, digest mismatch and invalid key respectively. The last-byte
check exercises data outside both ranges copied to the peer.

With the original 25-million-poll UART budget, missing and truncated
files took about 314 and 316 seconds to fail on this KVM host. The
one-million-poll budget brought those runs to about 13 and 15 seconds,
including boot. On TCG both finished in under two seconds. Wall time
depends on host load and emulated I/O speed. The driver retains its
60-second timeout. The interactive setup profile keeps its original
budget.

The host rejected a changed executable before boot and detected an
edited symbol listing by comparing the copied assets with the manifest.
VirtualBox 7.0.16 failed its headless launcher privilege check before
guest startup. Only QEMU results are recorded here.

[ADR 0257](../../docs/adr/0257-deliver-a-windows-image-after-boot.md)
describes the bounded protocol and the remaining one-release limit.
