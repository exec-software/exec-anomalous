---
title: "Anomalous — Native NIL execution"
date: 2026-12-15
tags: [nil, native-abi, execution, manifest, console]
status: active
---

# Native NIL execution

The sealed, compiler-authored console package boots in a userspace
interpreter task. Its 379-byte NIL edition dispatches five instructions,
writes the expected 26-byte greeting in one acknowledged console call
and returns zero. The kernel revokes services and releases the task's
execution and source mappings before publishing the report.

At a two-instruction budget, the same edition commits the greeting
and reports `instruction_limit` on line 12. With a file-read-only
launch grant, the package reports `manifest_ceiling` with zero
dispatches and no console request. The sealed arithmetic fixture
dispatches 15 instructions, returns 42 and issues no console request.
The pinned SDK and independent host replay establish the expected
values and output bytes.

The artifact occupies 29,204 RX bytes in eight pages and 4,352 RW
bytes in two pages. The independent emitted-stack review estimates a
30,304-byte bound within the 32 KiB mapped stack. The highest guest
stack observation is 27,776 bytes, derived from the lowest nonzero
word in the originally cleared stack. The observed depth can miss
bytes that remain zero.

All 21 final repository and VM checks pass. The native execution
image and vessel match byte for byte between TCG and KVM at 96 and
320 MiB. The reports, output and cleanup evidence agree at both
memory sizes. The legacy manifest loader payload and semantic
receipts also match. Its boot image differs only in three diagnostic
source-line values and the two dependent integrity fields. The Ny
image and its transcript match byte for byte. VirtualBox driver
access was unavailable to the test account.

The next application-facing witness is the shared Antimatter Next
`setup:get` response. The Linux test verified the parsed first-run
response. Capture its exact response bytes for the comparison.

Reproduce the default-off proof with `make native-execution-smoke`.
The artifact, package pins, oracle reports and retained regression
logs are indexed in `work/program-native-executor-2026-12-15`.
[ADR 0215](../../docs/adr/0215-run-an-admitted-nil-edition-in-a-native-task.md)
