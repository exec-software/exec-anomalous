---
title: "Anomalous — Antimatter sidebar loading on the host"
date: 2026-12-16
tags: [nil, matrix, antimatter, renderer, native-abi]
status: active
---

# Antimatter sidebar loading on the host

The original WebView displayed the project hierarchy supplied by a
profile-59 execution. The host NIL runtime served `sidebar:load` while
the Anomalous guest served `setup:get`, `appearance:get` and `desktop:get`.
Linux still hosted the WebView, compositor, relay, assets and other
application services. The guest has no sidebar method yet.

## Which code ran

The pinned Antimatter Next server supplied the comparison. All nine
reachable sidebar functions and three text helpers matched its decoded
instructions and source lines. The Matrix entry point wraps a successful
result in the release's response envelope. It maps application errors to
three nonzero results without a body. A Ny adapter checks the storage
request and replaces the file read with one scoped snapshot import.
The production renderer and server binaries stayed unchanged.

The textual edition contains 53 functions, 70 constants and 1,928
instructions in 111,415 bytes. An independent writer reproduced the
111,616-byte package with service mask 2,049. The host workspaces
measure 1,299,608 bytes for validation and 355,680 for execution.

## Comparison with Linux

Two isolated requests per case checked response stability and unchanged
storage. Separate SDK runs with textual NIL and binary v3 compared the
application logic with the release. Only the textual edition was admitted
under profile 59. The host proof ran with a single provider read per
case and no expected reply in the provider.

| Document | Host result | Instructions | Bytes written |
| --- | --- | ---: | ---: |
| Absent | Success | 14,771 | 352 |
| Saved | Success | 21,537 | 474 |
| Nested projects with Unicode and whitespace | Success | 19,244 | 409 |
| Malformed JSON | 42 | 251 | 0 |
| Unsupported version | 43 | 1,110 | 0 |
| Project cycle | 44 | 21,840 | 0 |
| Exact reply limit | Success | 24,311 | 512 |
| One byte over the reply limit | Output limit | 24,380 | 0 |

Across these eight and 29 additional cases, the host delivered all
11 in-bound success bodies byte for byte. The 24 application refusals
matched the SDK return codes. Linux returned HTTP 422 with error text
for these requests. The proof does not reproduce those error envelopes.
A present empty file also returned 42. The application selected its
default only when the file was absent.

Two valid inputs generated 513- and 820-byte replies. A diagnostic
build recorded each candidate digest before the output check. Both
matched Linux. The unmodified bounded build made zero writes for each.
The 820-byte case reached its output check after 39,483 instructions.
It exercised a valid 180-unit identifier. The 181-unit control failed
application validation. Other controls covered missing parents, duplicate
identifiers and keys, invalid UTF-8, revision bounds and a full 4,096-byte
snapshot. The largest observed cumulative array usage across the 37
cases was 105 descriptors and 218 elements.

Reusing the same admission after a refused read, insufficient space or
exhausted fuel reproduced both the saved and default replies. A separate
replay alternated sidebar and desktop on one execution workspace.
Crossed providers and a provider reporting 4,097 bytes failed without a
write. Altering any of the twelve pinned input files stopped the proof
before case execution.

## Renderer and guest checks

The isolated relay routed the exact zero-argument sidebar request to a
fresh host process on each launch. Its standard input contained only the
sealed program, a presence indicator and the optional snapshot. The
relay forwarded the staged reply after checking a successful terminal
result and the service counts. None of the WebView's calls to these four methods
reached the Linux backend.

Four smoke launches covered both TCG and KVM with default and saved
settings. Two additional KVM launches kept the window open. All six
received their sidebar response and each of the three guest methods.
The guest completed 23 queries. The renderer received 19 of these
responses and closed four additional setup requests during smoke
shutdown. Two separate KVM window captures on a private nested display
showed the first-run setup dialog with the default sidebar and the
configured workspace with the three Unicode project names.

The existing appearance and desktop images passed 16 and 40 boots,
respectively, with 304 exact reply frames and 248 task receipts in
total. Rebuilding moved two groups of read-only string literals and
21 references per vessel. Accounting for those relocations reproduced
the complete executable segments. Writable segments, workspace sizes
and measured stack bounds were unchanged. The earlier 2,861 NIL probe
receipts and all 45 Matrix invocations also matched. All 418 commands
in `make check` and the other 23 qualification targets passed.

## Next qualification

Try the compact freestanding validator from ADR 0181. The sidebar has
424 blocks across the edition and at most 45 in a single function.
Using the measured desktop workspaces, the full sidebar package reserve
and two transfer pages would occupy 1,202,336 of the arena's 1,310,720
bytes. The resulting 108,384 bytes of headroom are an estimate. Measure
the actual freestanding build, its constructor stack and its output
before proposing a guest method. Keep the 512-byte bound explicit until
a larger response transport is qualified.

[ADR 0183](../../docs/adr/0183-qualify-host-antimatter-sidebar-loading.md) ·
[Execution readiness](../../docs/architecture/execution-readiness.md)
