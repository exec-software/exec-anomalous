---
title: "Anomalous — Native Antimatter appearance queries"
date: 2026-12-15
tags: [nil, matrix, antimatter, renderer, native-abi]
status: active
---

# Native Antimatter appearance queries

The Linux WebView now reads both appearance and setup from Anomalous
during startup. An isolated loopback relay forwards the original
requests over one COM2 connection. Linux still hosts the WebView, its
assets and the other application routes.

## Application and state

The profile-57 edition contains 19 functions and 391 instruction rows.
The preference reader, shape check and appearance handler match the
corresponding functions in the release. The storage leaf uses one
scoped read. The compiler produced 23,255 bytes of textual NIL and the
guest admitted a 23,459-byte package. Only the guest received the saved
snapshot during the live test. Expected replies stayed on the host.

| Appearance input | Guest result | Linux reference |
| --- | --- | --- |
| Missing | 318 bytes, application default | Identical body |
| Saved, 263 bytes | 284 bytes | Identical body |
| Malformed, one byte | Result 42, empty service error | HTTP 422, 54-byte error body |

The bridge deliberately omits the HTTP error body. A valid setup request
still succeeds after a failed appearance request. An appearance-only
session never acquires the setup disk. Host controls accepted exactly
512 bytes, refused 513 without partial output and rejected a second
snapshot read before calling the provider again.

## Startup timing

Early KVM smoke runs missed the WebView deadline, including a second
launch with saved settings. Sampling showed repeated page-table checks
for each machine word. The preferences image now validates the alias by
page for zero checks, installs verified code in blocks and reads bounded
firmware chunks with string I/O. The stock renderer timeout is unchanged.

In one instrumented KVM sequence, appearance went from 3.60 to 0.48
seconds and setup from 3.89 to 0.50 seconds. These are individual local
observations. The acceptance check uses the unmodified renderer.

## Qualification

All 34 targets passed, including normal-image exclusion. Across 16
version-2 boots at 96 MiB and 320 MiB on TCG and KVM, independent
replay checked 124 complete frames, 88 task retirements and 36 published
application bodies. The 88 tasks include a denied-grant control for
each of the 44 queries. The version-1 bridge retained all 100 session
replies across 12 boots and passed 16 one-shot boots.

The final WebView run launched the unmodified Linux renderer twice per
state and engine. All eight launches received both guest replies within
the stock smoke deadline. The relay also checked eight more setup replies
whose clients had closed during shutdown. All four sessions closed
cleanly with unchanged setup disks. An earlier run on the identical boot
image also passed.

Another 32 disposable boots exercised missing and damaged provisioning,
version-1 compatibility and the eight-frame budget. Host replay matched
2,861 prior NIL receipts and 45 Matrix invocations. The host denied
access to the VirtualBox driver, so this run covers QEMU only.

The loaded vessel has 154,496 bytes of code over 38 pages and 4,352
bytes of writable data over two pages. The measured build and the
packaged vessel have identical load segments. The conservative bound
for the analyzed stack phases is 1,023,968 bytes, leaving 24,608 bytes
in the 1 MiB stack. The largest observed stack watermark was 865,920
bytes. The workspaces occupy a separate 320-page arena.

Run `make native-renderer-preferences-smoke` with the pinned private
fixture directories in `ANOMALOUS_NATIVE_RENDERER_PREFERENCES_FIXTURES`,
`ANOMALOUS_NATIVE_SETUP_STATE_FIXTURES` and
`ANOMALOUS_SETUP_COMPLETION_FIXTURES`. The live WebView and independent
replay use the private Linux release and a separate local harness.

## Next startup route

The release-derived `desktop:get` program has 79 functions and 3,109
instruction rows. SDK controls reproduced the 310-byte default for
absent or malformed settings and the 333-byte saved response. The
textual edition is 176,376 bytes and binary v3 is 158,442 bytes. Both
exceed the current 64 KiB admission limit. The textual program also
has 130 constants and 299 labels. The native limits are 64 functions,
128 constants and 256 labels.

First run the unchanged edition on the host against all three captures.
Check the SDK's raw-byte character conversions and the required NILData
object and array operations. Measure the workspace before sizing the
guest. Even with today's tables, the two workspaces, two scratch pages
and the textual program would exceed the 320-page arena. Reusing
control-flow analysis storage per function is worth testing.

[ADR 0222](../../docs/adr/0222-qualify-native-antimatter-appearance-queries.md)
