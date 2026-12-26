---
title: "Anomalous — Freestanding Antimatter sidebar loading"
date: 2026-12-16
tags: [nil, matrix, antimatter, renderer, native-abi]
status: active
---

# Freestanding Antimatter sidebar loading

The unchanged profile-59 edition now executes in a freestanding
`x86_64-unknown-none` binary. A Linux test process supplies the pipes.
The original WebView displayed the application's project tree while
an Anomalous guest handled setup, appearance and desktop queries.

## A project tree that fit the reply but failed to load

Three six-project examples failed before the console write. The old
128-descriptor limit counted every temporary array for the whole run.
An instrumented host build measured 133 descriptors for the flat list
and 138 for either ordering of the chain. All three used fewer than
300 of the 1,024 available elements.

Using the existing 192 desktop slots for scoped sidebar execution
fixed all three cases without growing the workspace. The reverse-order
chain is now pinned in both proofs. With the same private directory
in `ANOMALOUS_SIDEBAR_PREFERENCES_FIXTURES`, run
`make sidebar-preferences-proof` and
`make sidebar-preferences-freestanding-proof`. The fixture set now
includes `reversed-6.snapshot.json` and `reversed-6.response.body`.
Changing any of the 14 files individually caused the proof to fail.

| Input | Instructions | Descriptors | Linux bytes | Published bytes |
| --- | ---: | ---: | ---: | ---: |
| Six flat projects | 20,980 | 133 | 481 | 481 |
| Six in a chain | 23,650 | 138 | 476 | 476 |
| Six in reverse order | 24,490 | 138 | 476 | 476 |
| Seven in a chain | 27,546 | 156 | 530 | 0 |
| Eight in reverse order | 33,702 | 174 | 584 | 0 |
| Three-level display example | 22,297 | 84 | 512 | 512 |

Two independent Linux requests for each example returned identical
bodies. The candidate digests measured before the host output check
matched those bodies, including the two larger replies. Both bounded
runtimes refused the larger replies without invoking the sink. The
number of projects alone cannot predict whether a reply will fit.

## Memory and admission

The 111,415-byte textual edition packages to 111,616 bytes. Reserving
the largest package, including the full intent allowance, gives the
following budget.

| Reservation | Bytes |
| --- | ---: |
| Maximum package | 115,360 |
| Snapshot and response transfer pages | 8,192 |
| Validation workspace | 748,048 |
| Execution workspace | 330,736 |
| Total | 1,202,336 |
| Available in 320 pages | 1,310,720 |
| Remaining | 108,384 |

The release uses 169,952 bytes in 42 executable pages. The release
and stack-metadata builds have identical loadable segments. Live
mappings separate the writable arena and stack with an unmapped guard
page and contain no writable executable pages. The deepest changed
stack word was 865,008 bytes into a 1 MiB stack, leaving 183,568 bytes.
The validation constructor call chain accounts for the same depth.
The execution constructor chain accounts for 344,080 bytes. These
observations cover the measured builds and paths only.

The original 424-block edition still returned the default body after
padding to 112 KiB or adding 24 blocks in a separate function. One
more byte or block failed admission before effects. Synthetic packages
also checked 256 versus 257 blocks in one function and 64 versus 65
functions. The smaller value in each pair ran successfully.

## Publication and comparison

The repository proofs cover 20 cases each. The saved document returns
474 bytes in 21,537 instructions. At 21,536 instructions the program
had already made one console call. The probe reported the call and
withheld the staged body. A 4,096-byte snapshot ran normally. The
host provider refused 4,097 bytes and the standalone reader rejected
the oversized frame without a receipt. The 512-byte reply succeeded
and the 513-byte reply published nothing.

Separate comparisons exercised 63 cases in each of three builds,
including the release, stack-metadata and independently built proof
executables. The 37 original examples, 14 additional controls and six
project examples produced consistent receipts. Six malformed frames
exited with status 2 and no bytes. Application results 42, 43 and 44
retained the distinctions between malformed input, unsupported
documents and invalid projects. Linux HTTP error bodies remain outside
the comparison.

## WebView and guest regressions

All six isolated WebView launches received the expected sidebar
response from the standalone program. The same sessions delivered
19 guest responses. Four additional setup requests completed after
their clients had disconnected during smoke-test shutdown. In two
further window captures, selecting the leaf of a three-level project
tree highlighted the project and updated its ancestors' counts.
The tree came from an exact 512-byte response. Linux hosted the
WebView, compositor, relay and remaining application routes.

The previous two-method and three-method guest images remained
byte-identical. Across TCG and KVM at 96 MiB and 320 MiB, independent
checks covered 56 boots, 304 wire replies and 248 tasks. Earlier
profiles matched 2,861 NIL receipts and all 45 raw Matrix invocations.

All 25 validation targets passed. The 421 commands in `make check`
included 674 default, 702 desktop and 830 all-feature kernel tests,
507 xtask tests and the new freestanding Clippy checks.

## Guest link experiment

The three-method renderer uses 175,464 of its 176,128 executable
bytes. Enabling the sidebar library features alone made the linker
reject that 43-page limit. In an isolated copy with a larger measurement
ceiling, the control build reproduced both original loadable segments
byte for byte. With the library features enabled, the executable
segment grew by 3,480 bytes to 178,944 bytes, or 44 pages. The writable
segment stayed at 4,352 bytes. The release and stack-metadata builds
agreed. This experiment added no route or service and never booted.
The repository still enforces the original guest limit.

## Next measurement

Link the renderer with the sidebar edition loader, snapshot service
and dispatch path. Measure the combined image and the task stack before
choosing a guest page budget. The standalone executable includes test
transport and lacks the guest's service code. A fourth method still
needs mixed-session tests, retirement evidence and explicit handling
of valid replies larger than 512 bytes.

[ADR 0227](../../docs/adr/0227-qualify-freestanding-antimatter-sidebar-loading.md)
