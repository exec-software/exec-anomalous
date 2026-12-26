---
title: "Anomalous — Freestanding Antimatter desktop query"
date: 2026-12-16
tags: [nil, matrix, antimatter, renderer, native-abi]
status: active
---

# Freestanding Antimatter desktop query

The profile-58 validator and executor now run the unchanged desktop
query when compiled for `x86_64-unknown-none`. The qualification binary
runs in an isolated Linux process. The application receives one scoped
snapshot and produces its own response. The parent holds the reference
bodies. The live desktop route and WebView remain on Linux.

## Memory

The 79 functions have 633 basic blocks in total. The largest function
has 72. The freestanding validator reuses block storage between functions
and reuses the parser's label and reference space during analysis. It
can still handle a single function containing 256 blocks.

| Reservation | Bytes |
| --- | ---: |
| Maximum packaged edition, including the full intent allowance | 197,280 |
| Snapshot and reply transfer pages | 8,192 |
| Validation workspace | 748,048 |
| Execution workspace | 330,736 |
| Total | 1,284,256 |
| Available in the 320-page arena | 1,310,720 |
| Remaining | 26,464 |

The exact package is 176,577 bytes. Reserving the maximum avoids
reliance on that particular length. Validation begins with a denied
admission and reuses the same storage for the requested ceiling.

The stack high-water mark was 865,008 bytes on the dedicated 1 MiB
stack. This leaves 183,568 bytes above the observed use. The release
and stack-metadata builds had identical loadable segments. The entry
frame, validation constructor, empty-function constructor, copy routine
and four return addresses account for the same 865,008 bytes. This
measurement covers the tested build and paths only.

## Behavior

The freestanding execution matched the host instruction counts, source
lines, provider reads, output calls and bytes on all 25 inputs. Of these,
23 produced the exact Linux body. The remaining two reproduced the
bounded refusals.

| State or reference reply | Instructions | Published bytes | Outcome |
| --- | ---: | ---: | --- |
| Absent | 844 | 310 | Default settings |
| Saved | 49,181 | 333 | Saved settings |
| Malformed | 427 | 310 | Default settings |
| 519-byte reply | 17,513 | 0 | Output limit |
| 4,344-byte reply | 65,536 | 0 | Instruction limit |

Seventeen further controls covered incomplete or oversized inputs,
incorrect grants, changed package bytes, provider refusal, fuel and
output limits. Synthetic editions exercised 256 versus 257 blocks in a
single function, 640 versus 641 across functions and 80 versus 81
functions. Each boundary value ran. Each excess failed before effects.

## Regression evidence

All 21 repository targets passed. The full check completed all 413
commands, including 674 default and 828 all-feature kernel tests.
Earlier programs matched 2,861 NIL probe receipts and 45 raw Matrix
invocations. The host passed 285 Flow tests, 157 default executor tests,
166 executor tests with conformance enabled and 504 xtask tests.

The existing setup and appearance guest ran on TCG and KVM at 96 MiB
and 320 MiB. The independent comparison covered 16 boots, 88 tasks,
124 wire replies and 36 application bodies. Eight Linux WebView launches
each received both startup replies. Eight additional setup requests had
closed clients during shutdown. Another 32 control boots passed.
VirtualBox driver access was denied on this host.

## Guest integration

The standalone release uses 166,344 bytes of executable and read-only
space, or 41 pages. Optimizing the final link for minimum size reduced
that to 164,192 bytes, still 41 pages. Both reproduced the same outcomes.
The current renderer reserves 38 pages. Its existing setup and appearance
client measured 154,168 bytes, with 24,728 bytes remaining under the
conservative named-phase stack bound.

The next build needs to measure the integrated guest client with native
edition loading, the desktop read grant and staged replies. The standalone
transport will be absent and the native service code will contribute its
own costs. The 41-page observation cannot set that budget by itself.
Replies above 512 bytes and the larger instruction requirement remain
open.

[ADR 0224](../../docs/adr/0224-qualify-freestanding-antimatter-desktop-preferences.md)
