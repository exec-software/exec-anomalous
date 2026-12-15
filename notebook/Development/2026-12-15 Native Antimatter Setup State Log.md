---
title: "Anomalous — Native Antimatter setup state"
date: 2026-12-15
tags: [nil, matrix, antimatter, native-abi, setup]
status: active
---

# Native Antimatter setup state

The pinned Linux release returned a 113-byte first-run response and a
171-byte saved-state response for `setup:get`. It kept the first profile's
`setup.json` absent and left the second profile's file bytes and metadata
intact. A single profile-55 package compiles the same shared application
paragraphs and uses the task's retained setup snapshot. The raw response
bodies from the guest match both Linux captures byte for byte.

| Provisioned state | Snapshot result | NIL result | Console bytes |
| --- | --- | --- | --- |
| Absent | Absent | 0 | 113 |
| Saved setup | 150 bytes | 0 | 171 |
| Malformed JSON | 1 byte | 42 | 0 |
| Present and empty | 0 bytes | 42 | 0 |
| Snapshot grant withheld | Admission refused | — | 0 |
| Console grant withheld | Admission refused | — | 0 |

The four executing cases use 1,686, 1,690, 200 and 200 instructions,
respectively. The two refused cases dispatch zero instructions, perform
zero snapshot reads and emit no console output. A separate host control
passes a non-UTF-8 snapshot to the application JSON parser and observes
the same typed failure. Six task reports and the allocation receipts
show grant withdrawal, source release and restored resource counts in
each boot.

The new image passed QEMU with TCG and KVM at 96 and 320 MiB. The vessel
uses 146,808 RX bytes and 4,352 RW bytes. Each guest touched 865,600 bytes
of its stack. The emitted frame and instruction review conservatively
bounds stack usage at 1,038,072 bytes within the 1 MiB mapping.
VirtualBox driver access returned permission denied.

All 25 repository and VM checks passed. The five retained setup-state
artifacts matched byte for byte across accelerators. Earlier native
profiles reproduced their terminal receipts, and the Ny image and
transcript reproduced their earlier bytes. The host replay matched all
45 Matrix invocations and 2,861 earlier probe receipts.

Set `ANOMALOUS_NATIVE_SETUP_STATE_FIXTURES` to the absolute directory
containing the pinned compiler edition, both Linux response captures,
and the saved and malformed setup inputs. `make native-setup-state-smoke`
uses those private inputs to build and verify the default-off guest.
[ADR 0174](../../docs/adr/0174-qualify-scoped-native-antimatter-setup-state.md)
