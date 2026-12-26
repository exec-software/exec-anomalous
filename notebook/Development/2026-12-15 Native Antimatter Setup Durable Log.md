---
title: "Anomalous — Durable native Antimatter setup"
date: 2026-12-15
tags: [nil, matrix, antimatter, native-abi, setup, durability]
status: active
---

# Durable native Antimatter setup

One sealed profile-56 NIL edition runs the same `setup:complete`
paragraphs as the pinned Linux release. The smoke harness provisions a fresh
disposable IDE data image with either absent or saved-pending state. The
guest reads the five-sector extent and obtains the pinned Unix-millisecond
sample. The provider writes the inactive body, flushes, writes its commit
record and flushes again before the application sends its response.

The first-run case compares the complete 123-byte response and 102 saved
bytes. The saved-pending case compares 171 response bytes and 150 saved
bytes, including the preexisting settings. Each boot first attempts a
launch without the write grant and verifies that admission makes no setup
or clock service calls.

The harness stops and reaps QEMU before launching a new guest from the same
disk. The fresh guest receives the same edition and no setup snapshot or
clock sample. It reads the complete state from disk and returns the same
response. The harness checks identical whole-disk bytes after reopen and
unchanged guards outside the five granted sectors. Portable fault tests
exercise interruption at each write and flush boundary.

All 30 qualification targets passed. The 16 completion boots cover first
save and cold reopen for both input states at 96 and 320 MiB under TCG and
KVM. The five retained boot artifacts match across accelerators. The vessel
uses 156,608 RX bytes and 4,352 RW bytes. The maximum touched stack was
865,616 bytes, within the conservative 865,656-byte bound for the guarded
1 MiB stack. The previous native profiles retained their observed behavior.
The host replay matched all 45 Matrix invocations and 2,861 earlier probe
receipts. VirtualBox driver access was unavailable.

Run `make native-setup-completion-smoke` with the absolute pinned fixture
directory in `ANOMALOUS_SETUP_COMPLETION_FIXTURES`. The proof creates its
own boot copies and data images. Private inputs and captured bytes remain
local.
[ADR 0219](../../docs/adr/0219-qualify-durable-native-antimatter-setup.md)
