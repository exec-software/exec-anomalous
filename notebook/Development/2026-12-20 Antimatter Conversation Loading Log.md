---
title: "Anomalous — Antimatter conversation loading"
date: 2026-12-20
tags: [nil, matrix, antimatter, renderer, native-abi]
status: active
---

# Antimatter conversation loading

The stock Antimatter Next WebView displayed a saved conversation from
the Anomalous host NIL runtime. The same window received its project
tree, desktop settings, appearance and setup from a four-method guest.
[ADR 0187](../../docs/adr/0187-qualify-host-antimatter-conversation-loading.md)
defines the separate host grant. The guest still exposes four methods.

## Application and compiler checks

The reference application was revision
`4fb1b37db9541263f059f74ee6d4ab9786c9c9d7`. The NIL SDK was
`4dad0512dfd3fa4e351f2816196cb48956f5442e`. The test entry uses the
application's load logic and success envelope. A single optional
snapshot replaces the filesystem read. The entry point, console wrapper,
two state functions and snapshot adapter account for the five changed
functions. The other 37 matched the release, including seven functions
from the threads module.

The SDK produced 53,315 bytes of textual NIL and 48,287 bytes of binary
NIL. With the scoped import unbound, the stock interpreter refused both.
With a separate fixed read for each of 24 synthetic inputs, each form
returned 16 exact Linux bodies and eight expected errors. Profile 60
admits the textual edition. Independent packaging matched all 53,521
bytes. The plan contained 42 functions, 35 constants and 868 instructions.
Separate admission checks accepted 65,536 source bytes and 64 functions
and rejected the next byte or function.

## Host execution

Run `make conversation-preferences-proof` with the private fixture
directory in `ANOMALOUS_CONVERSATION_PREFERENCES_FIXTURES`. The proof
pins the edition, package, inputs and responses. It reuses one admitted
plan and workspace across all cases and repeats the absent case after
two oversized responses. The provider receives only the snapshot.

| Outcome | Pinned cases | Additional cases | Published bytes |
| --- | ---: | ---: | --- |
| Successful load | 14 | 13 | Exact Linux response |
| Malformed JSON, result 42 | 2 | 0 | None |
| Invalid snapshot, result 43 | 6 | 13 | None |
| Response over 2,048 bytes | 2 | 0 | None |
| Input over 4,096 bytes | 0 | 1 | None |

A separate host executable repeated all 51 cases twice against paired
Linux reads from disposable profiles. The absent input produced 106
bytes and took 2,659 instructions, the longest observed path. A present
empty string returned 42. A missing revision used zero for validation
and stayed absent from the response. The largest accepted revision was
9,007,199,254,740,990. A 4,096-byte whitespace-padded document produced
71 bytes. One more byte stopped at the provider. Two valid Linux replies
of 2,049 and 4,117 bytes exceeded the output limit.

Wrong grants, altered packages, the legacy entry point, missing or
mismatched providers, refused reads and invalid UTF-8 produced no
response. The full-size reply took 2,656 instructions. At 2,655
instructions the sink had acknowledged a staged write. The failed
execution preserved the write count and discarded the candidate body.
The next run returned all 2,048 bytes. The host workspaces measured
1,299,608 bytes for validation and 355,680 bytes for execution.

## What the WebView showed

Eight isolated windows delivered 34 guest replies and eight host
conversation replies. Both TCG and KVM ran the sample and first-run
cases. Additional windows covered a four-message thread, two threads,
a Unicode title and draft, and an exact 2,048-byte reply. The sample
showed four messages under the project tree supplied by the guest.
Each session closed with the setup disk unchanged and task grants
revoked. A separate launcher check covered a private Wayland display.

Three observations changed the test harness.

- The WebView saves automatically. An empty Linux save store rejected
  the revision of an already populated snapshot. Seeding a separate
  disposable store with the matching synthetic state allowed all 25
  automatic saves to succeed. The relay still sent every load exclusively
  to profile 60. Closing the preview discards changes.
- The release loader accepts strings as draft values. The renderer
  expects an object with text and attachments. Two such strings gave
  exact response bytes and blank windows. Routing the reads directly
  to Linux reproduced both failures when the renderer trimmed missing
  text. Keep these as load compatibility cases. For visible windows use
  typed drafts, check for renderer errors and inspect the image as well
  as the wire bytes.
- A long screenshot delay exhausted the test guest's bounded serial poll.
  The window harness now pauses QEMU between completed exchanges and
  resumes it before the next request. The guest timeout is unchanged.

Linux hosts the WebView, relay and save path. The preview has no
configured workspace or inference provider. The private synthetic data,
programs, captures and launcher stay outside the public repository.

## Existing guests and next step

Independent decoding of the appearance, desktop, sidebar and version-3
reply suites on TCG and KVM covered 152 boots, 920 reply frames and
904 retired tasks. The four-method image grew by 16 executable bytes
to 180,872 bytes in 45 pages. All three images retained their page
counts, writable segments and measured stack bounds. The normal boot
image was byte-identical to the previous checkpoint. Earlier host checks
matched 2,861 execution records and all 45 Matrix corpus invocations.
All 30 targets passed, including 426 commands in `make check`. The
VirtualBox driver was inaccessible to this user.

A private sizing experiment enabled the reader in copies of the
freestanding libraries and ran the standalone test process on Linux.
Both configurations matched the host on 24 pinned cases and 11 controls.
The compact validator used 748,048 bytes and execution used 330,736.
Reserving the maximum conversation package and two transfer pages left
157,536 bytes of the 320-page arena. With sidebar support and the larger
desktop package reservation, 26,464 bytes remained. The highest observed
stack use was 865,008 bytes in either configuration.

The shared configuration also matched all 50 host outcomes with inputs
within the snapshot limit. The standalone transport refused the
4,097-byte input with exit code 2 and no reply. Four further WebView
launches used the standalone process for
the sample, absent state, typed Unicode draft and full-size reply.
Linux pipes carried the test requests. These measurements cover a
standalone executable. The integrated guest's code and worst-case stack
still need measurement.

Next, make that freestanding comparison reproducible in the repository.
The guest still needs a separate snapshot grant, edition delivery, a
method policy and evidence of task retirement before publication. Native
saving and persistent conversation storage remain open. Linux ELF work
is paused at `92599dcdf9720e95fe0031102ce71abbc8e5275c`.
