---
title: "Anomalous — Native Antimatter renderer sessions"
date: 2026-12-15
tags: [nil, matrix, antimatter, renderer, native-abi]
status: active
---

# Native Antimatter renderer sessions

The renderer can open a bounded guest session and submit repeated setup
queries on one connection. Each accepted query runs the sealed profile-55
edition with fresh scoped handles. The controller keeps one read-only
drive owner and restores task and allocator state before answering. It
rejects replayed IDs before dispatch and closes after an explicit request
or eight frames.

Two unmodified Antimatter Linux WebView processes started against each
of two Anomalous guests. An isolated loopback relay forwarded the real
renderer `setup:get` calls to COM2. The pinned Linux application server
served the renderer assets and the remaining routes. The first guest
returned the exact 113-byte first-run body. The second returned the
exact 123-byte body from a disk written by the previous native completion
run while the Linux backend's setup file remained absent. Both guest
images and both setup disks stayed byte-for-byte unchanged.

Each guest handled four setup queries across its two WebView launches.
The relay delivered a response for each launch and also verified the two
later responses whose HTTP clients closed during WebView shutdown. Each
guest identified the drive once, read 20 sectors and closed cleanly
without writes or flushes.

## Qualification

All 32 repository targets passed. The bridge smoke covered 16 one-shot
boots and 12 negotiated sessions at 96 MiB and 320 MiB under TCG and
KVM. Independent replay verified 100 complete session replies, including
open, close, unsupported methods, malformed frames and stale IDs. Six
additional boots exercised all eight slots up to the largest request ID
with valid saved state, malformed saved state and control-only traffic.
The control-only sessions launched no task and never acquired the disk.

The host harness now applies the remaining boot deadline to each socket
read and write. All 500 host-tool tests and strict Clippy passed after
this change. The host NIL replay reproduced 2,861 earlier receipts and
matched all 45 Matrix corpus processes. VirtualBox coverage is pending
because the host denied access to its driver.

Run `make native-setup-bridge-smoke` with the pinned fixture directories in
`ANOMALOUS_NATIVE_SETUP_STATE_FIXTURES` and
`ANOMALOUS_SETUP_COMPLETION_FIXTURES` to exercise both bridge modes.
The live WebView run used a separate local relay and a private Linux
release in an isolated network namespace with only loopback enabled.

## Remaining startup work

The observed blank-profile appearance and desktop responses are 318
and 310 bytes. Both exceed the current 256-byte body limit. The larger
routes, their scoped authorities and in-guest WebView hosting are open.

[ADR 0221](../../docs/adr/0221-qualify-native-antimatter-renderer-sessions.md)
