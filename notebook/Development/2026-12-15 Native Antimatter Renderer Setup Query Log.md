---
title: "Anomalous — Native Antimatter renderer setup query"
date: 2026-12-15
tags: [nil, matrix, antimatter, renderer, native-abi]
status: active
---

# Native Antimatter renderer setup query

The pinned Linux desktop `--smoke` passed using the bundled renderer in
an isolated WebView session and disposable profile. Its local trace captured
the renderer's same-origin `POST /api/bridge` with the zero-argument
`setup:get` request and the exact 113-byte first-run response.

The native test client translates that request to the one-shot guest
bridge. The guest retains the request ID, runs the original profile-55
Matrix setup query, and returns the application's complete response on the
dedicated channel. The absent state returns 113 bytes and the completed
state returns 123. The read-only store reads five sectors and leaves the
entire disk image unchanged. The boot logs carry task and transfer evidence
independently of the binary reply on the request channel.

A launch lacking reply authority stops before any storage transfer.
Unsupported or malformed requests cause no task launch. Each test opens a
single scoped connection to a disposable VM and reaps the process after
the reply. The renderer's other startup methods and a guest WebView
provider remain open.

A separate cold replay used the exact generation-2 disks produced by the
previous native completion run. All four fresh boots, using 96 MiB and
320 MiB under TCG and KVM, returned the 123-byte Linux response and left
the disk image unchanged. Four additional boots with malformed saved setup
each returned an empty service error with the original request ID after
task retirement and preserved the disk.

## Qualification

All 32 repository targets passed on their first qualification run. The
bridge passed 16 boots at 96 MiB and 320 MiB under TCG and KVM, with seven
identical build artifacts across the acceleration modes. Independent
inspection matched the complete wire frames, fixed execution receipts and
whole media images. The measured vessel touched 865,552 bytes of the
1 MiB guarded stack. Its conservative bound was 865,592 bytes.

Earlier host proofs reproduced 2,861 exact receipts and all 45 Matrix
corpus processes matched. VirtualBox coverage remains open because the
host denied access to its driver.

`make native-setup-bridge-smoke` uses the pinned local fixtures from
`ANOMALOUS_NATIVE_SETUP_STATE_FIXTURES` and
`ANOMALOUS_SETUP_COMPLETION_FIXTURES`. Raw WebView traces, reply bodies and
VM media remain local.
[ADR 0177](../../docs/adr/0177-qualify-native-antimatter-renderer-setup-query.md)
