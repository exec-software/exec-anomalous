---
title: "Anomalous — Antimatter desktop preferences on the host"
date: 2026-12-16
tags: [nil, matrix, antimatter, renderer, native-abi]
status: active
---

# Antimatter desktop preferences on the host

Profile 58 executes the release-derived `desktop:get` program on the
host. All 16 desktop routines and two shared preference helpers match
the pinned Linux release. The storage leaf receives the caller's
snapshot. The application performs the normalization and builds the
response. The proof passes the expected Linux bytes only to the verifier.

The textual edition is 176,376 bytes. An independent envelope writer
reproduced the 176,577-byte package with service mask 1,025. The runtime
read the snapshot once and produced one complete matching response
in each case.

| Input | Instructions | Output bytes |
| --- | ---: | ---: |
| Absent | 844 | 310 |
| Saved, 365 bytes | 49,181 | 333 |
| Malformed, one byte | 427 | 310 |

The malformed case uses the same default as an absent file. A refused
read stops execution. Reusing the same admission and workspaces after
refusals reproduced the saved reply. A 4,096-step budget ran out after
the read and produced no bytes.

## What the saved case exercised

Two nested variants carry an optional text value inside a result.
The executor now checks both tags while retaining the existing inline
payload. The saved case also allocated 151 array descriptors and 518
elements, mostly small NILData responses. Profile 58 has 192 descriptors.
Clearing the workspace restores the earlier 128-descriptor limit.

The validator checks every read of a compiler logical temporary before
normalizing a mixed integer and Boolean value. A synthetic control with
an additional integer read was accepted before the fix. It could change
42 into 1. The corrected validator rejects the same program.

## Additional release cases

Repeated Linux requests and SDK controls in textual and binary v3
formats agreed on 22 further cases. The bounded Anomalous host path
matched all 20 replies that fit the session, including Unicode shortcut
normalization, invalid UTF-8, duplicate keys, numeric forms and a full
4,096-byte snapshot.

| Linux reply | Bounded host result | Published bytes |
| --- | --- | ---: |
| 519 bytes | Output limit after 17,513 steps | 0 |
| 4,344 bytes | Instruction limit at 65,536 steps | 0 |

A separate instrumented build raised only the step ceiling to 262,144
and recorded digests before output checks. Both candidate bodies matched
Linux. The larger one reached the write at step 210,354 and also exceeded
the native console's 4,096-byte single-write limit. These diagnostics
do not count as successful delivery.

## Native integration

Host validation and execution workspaces measure 1,299,608 and 355,680
bytes respectively. The current guest uses 816,080 and 329,192 bytes.
Even retaining the smaller workspaces, the desktop package and two
4 KiB transfer pages would need 1,330,041 bytes before alignment. The
existing 320-page arena holds 1,310,720 bytes.

The freestanding validator currently reserves 198,656 bytes for 256
block states of 776 bytes each. Counting block starts on each admitted
plan and independently inspecting the validator's resolved block table
gave the same result for every function.

| Query | Total blocks | Largest function in blocks |
| --- | ---: | ---: |
| Setup | 164 | 13 |
| Appearance | 89 | 11 |
| Desktop | 633 | 72 |

Two private sizing experiments reused the same block states across
functions. A 96-block table reproduced every desktop outcome but
rejected a previously valid 256-block function. A second prototype
kept the guest's 256 slots and reused the parser's reference and label
storage for validation. It passed all 283 host Flow tests and reproduced
the 25 desktop outcomes, including both refusals.

With desktop-sized declaration tables, the second prototype measured
748,048 bytes for the freestanding validation workspace. The existing
setup and appearance client then needed 156,728 executable and read-only
bytes. The normal release link rejected it at 155,648 bytes. A separate
size-optimized link fit at 154,540 bytes before adding any desktop
operations. That build changed the stack layout and has no guest
qualification. Neither prototype is enabled in this checkpoint.

A native port still needs a code budget, a new stack measurement and
bounded delivery for replies larger than a v2 frame. The WebView and
live desktop route remain Linux-hosted.

## Regression checks

All 20 repository targets passed, including the full check, the
required boot tests, the desktop and setup completion proofs and the native
renderer preference tests on TCG and KVM. The full check ran 283
Flow, 157 executor and 502 xtask tests, plus 674 default kernel
tests and 828 kernel tests with all features enabled.

The proof rejected each of the six fixtures after a one-byte change,
plus absent and relative fixture directories. Restoring the originals
reproduced the run. Earlier coverage matched 2,861 NIL receipts and
45 raw Matrix invocations.

For the existing guest setup and appearance routes, TCG and KVM agreed
across 16 boots at 96 and 320 MiB, 124 wire replies, 88 program tasks
and 36 application bodies. Eight unmodified Linux WebView launches
received both requested startup replies. The guest also answered eight
setup requests whose clients closed during shutdown. A further 32
control boots checked refusals, legacy sessions and state isolation.
VirtualBox was unavailable because the host denied driver access.

[ADR 0223](../../docs/adr/0223-qualify-host-antimatter-desktop-preferences.md)
