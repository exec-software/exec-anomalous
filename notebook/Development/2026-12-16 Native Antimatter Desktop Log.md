---
title: "Anomalous — Native Antimatter desktop queries"
date: 2026-12-16
tags: [nil, matrix, antimatter, renderer, native-abi]
status: active
---

# Native Antimatter desktop queries

The stock Antimatter Next WebView received `desktop:get`,
`appearance:get` and `setup:get` from one Anomalous session. The
release-derived profile-58 NIL program performed the desktop read,
normalization and response construction in a guest task. The host kept
the expected responses out of the guest.

## Application behavior

The 176,376-byte textual edition produced the same 176,577-byte package
as the host and freestanding proofs. Each task read it in 44 transfers.
For each admitted query a preceding task with the read authority
withheld stopped at admission without touching state or staging a reply.

| Desktop input | Instructions | Reply bytes | Outcome |
| --- | ---: | ---: | --- |
| Absent | 844 | 310 | Default settings |
| Saved | 49,181 | 333 | Saved settings |
| Malformed | 427 | 310 | Application fallback |
| Linux response of 519 bytes | 17,513 | 0 | Output limit |
| Linux response of 4,344 bytes | 65,536 | 0 | Instruction limit |

Each success matched the full Linux body. Both refusals returned an
empty service-failure frame, followed by successful appearance and
setup transactions on the same connection. Desktop-only sessions
reported zero device identifications and zero disk operations.
A missing edition counted as a recognized request with zero launches.

## Live renderer

The private relay forwarded the exact three zero-argument envelopes
to a single version-2 session per launch. It had no Linux fallback for
those methods. Four timed smoke launches and two regular KVM windows
delivered all three startup responses. Four additional setup replies
matched at the guest boundary after their HTTP clients had closed
during shutdown. The setup disk and both preference inputs were
unchanged.

| Timed smoke | Desktop COM2 round trip | HTTP response ready, including queue |
| --- | ---: | ---: |
| TCG, default | 284 ms | 533 ms |
| TCG, saved | 318 ms | 593 ms |
| KVM, default | 543 ms | 1,135 ms |
| KVM, saved | 586 ms | 1,149 ms |

These are individual observations on the qualification host. COM2
timing starts when the relay sends a request and ends on receipt of
the full frame. HTTP timing starts when the request enters the relay.
The bridge serializes queries. Neither measurement includes painting
the window.

Linux still ran the WebView, compositor, assets and other routes.
Across six launches it handled 220 additional bridge calls. Of these,
130 returned HTTP 200 and 90 returned HTTP 501. The release's unhandled
methods remain visible in this count. This proof covers the three
selected queries and makes no claim of full application startup on
Anomalous alone.

## Memory and retirement

The linked vessel has 175,464 executable bytes in 43 pages and 4,352
writable bytes in two pages. The release and stack-metadata builds
had byte-identical load segments. The 320-page arena has 26,464 bytes
left after allowing 197,280 bytes for the maximum package, two transfer
pages, 748,048 bytes for validation and 330,736 bytes for execution.

The largest observed watermark was 866,128 bytes on a guarded 1 MiB
stack. A separate analysis of the linked build placed the largest
phase at 866,160 bytes including the assembly allowance, leaving
182,416 bytes. The validation workspace constructor sets the peak.
The execution workspace constructor runs separately. These figures
depend on the linked artifact and compiler.

## Guest evidence

The same image ran on TCG and KVM at 96 MiB and 320 MiB. The desktop
smoke covered 40 disposable boots with 180 wire replies, 160 reported
task retirements and 72 application bodies. Eight of the boots ended
in expected provisioning failures. Corrupt package and state controls
emitted no response to the rejected query. Each corrupt package also
reported source release and restored allocator accounting.

A separate 48-boot run checked size and digest failures, unrelated
appearance input, present-empty desktop state, legacy one-shot and
session behavior and exhaustion of the eight-frame budget. The empty
file and absent state produced identical application defaults and
distinct kernel observations.

Four further boots filled every post-open slot with a saved-state
desktop query. Each session returned eight exact bodies and retired
16 tasks with fresh handles. Each ended at the frame limit without
opening the setup device. Stack use stayed at 866,128 bytes.

The earlier preferences image passed
16 boots with 124 wire replies, 88 task retirements and 36 application
bodies. VirtualBox driver access was denied on this host.

The first full check exposed 11 cases where other build profiles
could win selection when paired with the desktop flag. After updating
the feature selectors, all 23 targets passed on the corrected source.
The full check ran 418 commands, including 702 desktop kernel tests,
830 all-feature kernel tests and 506 build-tool tests. Both renderer
images retained their exact boot bytes across the selection fix.

Host replay matched 2,861 earlier NIL probe receipts and 45 Matrix
invocations. The normal image excluded the opt-in renderer.

## Repeating the proof

Run `make native-renderer-desktop-smoke` with absolute paths to four
private fixture directories.

| Environment variable | Inputs |
| --- | --- |
| `ANOMALOUS_NATIVE_RENDERER_DESKTOP_FIXTURES` | Desktop edition, default, saved and malformed Linux results, saved and malformed inputs, output and fuel controls |
| `ANOMALOUS_NATIVE_RENDERER_PREFERENCES_FIXTURES` | Appearance edition, saved input and Linux response |
| `ANOMALOUS_NATIVE_SETUP_STATE_FIXTURES` | Setup edition and first-run response |
| `ANOMALOUS_SETUP_COMPLETION_FIXTURES` | Setup completion inputs, committed bytes and saved response |

The smoke validates fixture lengths and SHA-256 pins before booting.
The live WebView, independent replay and supplemental checks use a
separate private Linux release harness.

## Next integration candidate

All six launches requested `sidebar:load`. A separate Linux control
returned 352 bytes with no file and 474 bytes from a 454-byte synthetic
saved document. Both fit the existing session. Check larger valid
documents before choosing a reply policy. The release's
`desktop:window-state` returns a fixed Linux response. A native
implementation should get the state from the compositor that owns
the window.

[ADR 0225](../../docs/adr/0225-qualify-native-antimatter-desktop-queries.md)
