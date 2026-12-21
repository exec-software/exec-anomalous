---
title: "Anomalous — Native Antimatter conversation loading"
date: 2026-12-20
tags: [nil, matrix, antimatter, renderer, native-abi]
status: active
---

# Native Antimatter conversation loading

The unmodified Antimatter Next WebView opened two pinned chats and
restored a draft from the Anomalous guest. Setup, appearance, desktop,
sidebar and conversations all came from one version-3 session. Linux
hosted the WebView and relay and handled saves in a temporary profile.
The test used synthetic state, no workspace and no inference provider.
[ADR 0189](../../docs/adr/0189-qualify-native-antimatter-conversation-loading.md)
defines the scope and the reproduction command.

## From the release to one task

The application revision was
`4fb1b37db9541263f059f74ee6d4ab9786c9c9d7`. The guest ran the same
53,315-byte textual NIL edition as the
[standalone reader](2026-12-20%20Freestanding%20Antimatter%20Conversation%20Loading%20Log.md).
The package occupied 53,521 bytes and had SHA-256
`981b150b3d9a3f59fd77ef611c4413a146403fb56bab579f75f74dfacf591f89`.

Each method-5 query used two fresh tasks. Both copied the package in
14 reads. Under the narrow ceiling, admission stopped without accessing
the snapshot. Under the full ceiling the reader used one snapshot
operation. Only a successful return staged a reply. The proof checked
both execution reports, scope revocation and frame recovery before
accepting the renderer response.

| Selected case | Instructions | NIL result | Published bytes |
| --- | ---: | --- | ---: |
| Absent | 2,659 | 0 | 106 |
| Present empty | 231 | 42 | 0 |
| Unsupported version | 818 | 43 | 0 |
| Two threads | 2,656 | 0 | 440 |
| Full 4,096-byte input and 2,048-byte reply | 2,656 | 0 | 2,048 |
| Reply would require 2,049 bytes | 2,652 | Output limit | 0 |

## Guest evidence

The new suite ran 31 boots at each combination of TCG or KVM and
96 or 320 MiB. Each combination covered the 24 host cases, a padded
input, two earlier sessions, missing edition, missing negotiation and
two changed inputs of the original length.

- The 124 boots produced 552 request frames and 544 replies. Eight
  altered package or snapshot controls stopped before a query reply.
  All setup disks stayed unchanged.
- All 536 tasks retired. There were 268 expected admission refusals
  and 216 exact application replies across the five methods.
- Of 128 permitted conversation runs, 76 matched Linux success bytes,
  12 reported malformed JSON, 28 rejected the snapshot and 12 exceeded
  the output limit. The failures returned correlated empty bodies.
- Both emulators agreed on the logical records. Independent decoding
  checked the wire frames, execution reports and grants. It also
  rejected 14 changes to the evidence, including a reused handle,
  a substituted sidebar grant and a missing retirement record.

Eight additional session tests filled the eight-frame budget on both
emulators. They repeated a maximum-size response eight times, alternated
it with other methods, mixed oversized replies with successful reads,
and supplied the conversation firmware to the earlier four-method image.
The earlier image returned unsupported for method 5 without launching a
conversation task. The other methods kept working.

## Resource checks

Sharing ANPG decoding and grant checks across typed launch descriptors
kept the new executable within 45 pages. The descriptor comparison
matched 251,020 constructor and decoding cases. Stack metadata builds
had the same loadable bytes as ordinary release builds.

| Image | Executable bytes | Mapped code pages | Stack touched | Conservative stack bound |
| --- | ---: | ---: | ---: | ---: |
| Setup bridge | 148,048 | 37 | 865,568 | 865,600 |
| Appearance | 154,384 | 38 | 865,792 | 865,824 |
| Desktop | 174,688 | 43 | 865,536 | 865,568 |
| Sidebar | 179,768 | 45 | 865,520 | 865,552 |
| Conversation | 183,360 | 45 | 865,536 | 865,568 |

The five-method image has 960 executable bytes free and 183,008 bytes
of stack headroom under the measured bound. Writable data remains
4,352 bytes. The actual conversation launch uses 1,140,504 bytes of
the 1,310,720-byte arena. Reserving the largest desktop package leaves
26,464 bytes free. The older sidebar vessel now occupies 44 pages of
its 45-page mapping.

The earlier setup, appearance, desktop, sidebar and extended reply
suites covered 180 boots, 1,036 reply frames and 968 retired tasks.
Wire bytes, disk images and logical task outcomes matched their earlier
references. The normal boot image remained byte-identical.

All 35 validation targets passed, including 435 commands in
`make check`. The earlier NIL execution checks matched 2,861 records
and all 45 Matrix invocations. The VirtualBox driver was accessible
only to root. All live guest results here use QEMU.

## What the WebView can reopen

Eight isolated windows exercised absent state, two pinned chats, a
Unicode draft and the 2,048-byte boundary under TCG and KVM. Two more
started with only a matching revision and no threads or drafts in the
Linux store. The guest still returned both chats and the draft. The
active thread in the save requests followed three switches and the
draft stayed intact. These ten runs delivered 52 guest replies and
56 successful Linux autosaves. The launcher also passed on a separate
Wayland display.

Eight further runs captured the resulting Linux saves and read each one
back twice. The compact and shared standalone readers accepted six of
these saved documents. Creating a second chat from the full-size example
grew the saved document to 2,266 bytes on both emulators. Linux returned
2,287 bytes on the next load. Both readers refused that size and
published zero bytes. A successful Linux save can therefore produce
state beyond the guest's current reply limit.

A private build tested a second conversation budget of 3,072 bytes.
Both saved examples returned the exact 2,287 Linux bytes. A padded
4,096-byte input could return 3,072 bytes, and 3,073 bytes failed
without output. The trial vessel linked at 183,496 executable bytes
with 824 bytes free. These were standalone and link measurements.
The guest protocol still limits a conversation reply to 2,048 bytes.

The next step is to decide how to serve larger replies and check
reopenability before committing any write. The current scratch offset
leaves 3,072 bytes on the transfer page. A full page of output needs
a different placement. Even that would leave some valid snapshots
without room for their response envelope. Durable writes also require
separate authority, revision reconciliation and recovery tests.
Linux ELF work remains paused.
