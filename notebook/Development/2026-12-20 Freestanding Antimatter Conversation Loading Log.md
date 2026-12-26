---
title: "Anomalous — Freestanding Antimatter conversation loading"
date: 2026-12-20
tags: [nil, matrix, antimatter, renderer, native-abi]
status: active
---

# Freestanding Antimatter conversation loading

The stock Antimatter Next WebView displayed two pinned conversations
and a saved draft. A freestanding profile 60 process on Linux supplied
the conversation state. The guest supplied setup, appearance, desktop
settings and the sidebar. [ADR 0188](../../docs/adr/0188-qualify-freestanding-antimatter-conversation-loading.md)
records the qualification boundary.

## Reproducing the comparison

Use the same absolute `ANOMALOUS_CONVERSATION_PREFERENCES_FIXTURES`
directory as the [host proof](2026-12-20%20Antimatter%20Conversation%20Loading%20Log.md).
Run `make conversation-preferences-freestanding-proof` on Linux x86-64.
The verifier builds two children, keeps separate copies of their
executables and starts a fresh process for each input. Only the parent
receives the independent reference responses.

The pinned application revision was
`4fb1b37db9541263f059f74ee6d4ab9786c9c9d7`. Rebuilding the edition
reproduced the 53,315-byte textual program and 53,521-byte package.
The package SHA-256 was
`981b150b3d9a3f59fd77ef611c4413a146403fb56bab579f75f74dfacf591f89`.
Of 42 functions, 37 matched the release exactly, including seven from
the threads module.

Both probes agreed with the host on 24 pinned cases and a repeat of
the missing document. The repeated load returned 106 bytes after
two oversized replies. Eleven additional controls exercised input,
output, service and instruction limits. Ten incorrect authority ceilings
and a damaged package failed admission. The pipe rejected trailing
data, truncation, an empty package and a package one byte too large.

A padded 4,096-byte document returned all 2,048 bytes of the expected
response. A 4,097-byte input stopped at the pipe boundary. At 2,655
instructions the program had already staged a full response. The failed
execution recorded one write and published zero bytes. At 2,656 it
returned the exact body.

## Memory measurements

| Standalone configuration | Executable bytes | Arena used | Arena free | Stack touched |
| --- | ---: | ---: | ---: | ---: |
| Conversation | 169,152 | 1,153,184 | 157,536 | 865,008 |
| Conversation with sidebar support | 170,976 | 1,284,256 | 26,464 | 865,008 |

Each executable occupied 42 pages. Separate builds reproduced the
loadable segments. The 320-page arena includes 748,048 bytes for
validation, 330,736 for execution, two transfer pages and either
66,208 or 197,280 bytes for the package. The larger reservation did
not change the accepted package limit. At least 183,568 bytes of the
separate 256-page stack remained untouched in these runs. A guest
launch needs its own stack measurement.

## Independent Linux and window checks

Two Linux reads per case supplied reference responses for 52 inputs.
Each standalone configuration returned 28 exact bodies, two malformed
JSON results, 19 invalid snapshot results and two output refusals.
The remaining input exceeded the transfer page. Application failures
published no body. The Linux HTTP error text stayed outside the probes.

Each configuration ran six isolated windows. TCG and KVM both exercised
the absent document and a two-thread snapshot. Additional runs covered
a Unicode draft and a full 2,048-byte reply. Across the twelve windows
the relay delivered 52 guest replies and twelve standalone conversation
replies. The Linux backend accepted 60 automatic saves to disposable
profiles. No load fell back to the Linux backend.

In all four two-thread runs the renderer opened the first chat, selected
the second, switched back and returned to the second. The active thread
changed in the save requests and the draft stayed intact. The stock
composer disables editing without a configured inference source. The
offline preview checks draft restoration only. Each session restored
guest resources, revoked its grants and left the setup disk unchanged.
The launcher also passed separate headless and Wayland window checks.

## Guest regression and next step

Independent replay covered 152 boots, 920 reply frames and 904 retired
tasks across the four renderer suites on TCG and KVM. All three guest
images, loadable client and kernel segments, and normalized receipts
matched the prior checkpoint. The normal image also matched byte for
byte. The execution corpus matched 2,861 records and all 45 Matrix
invocations.

The four-method vessel uses 180,872 executable bytes. A private trial
link added the conversation decoder, scoped read and executor path.
It required 184,720 bytes, exceeding the 45-page limit by 400 bytes.
Sharing descriptor decoding and handle and grant checks across the
five method wrappers brought the trial to 183,360 bytes. It linked
with the original 45-page assertion and left 960 bytes free. Writable
memory stayed at 4,352 bytes. The two decoder implementations agreed
on 251,020 host comparisons. This was a sizing experiment with
provisional identifiers. It included no kernel dispatch or guest launch.

All 31 qualification targets passed, including 430 commands in
`make check`. The VirtualBox driver remained accessible only to root.
The next checkpoint needs to bind a conversation snapshot to the guest
task, check the linked stack and verify publication after retirement.
Native saves and the Linux ELF adapter remain paused.
