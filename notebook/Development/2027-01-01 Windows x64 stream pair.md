---
title: "Windows x64 stream pair"
date: 2027-01-01
tags: [compatibility, windows, pe, x86-64, ny, qemu]
status: measured
---

# Windows x64 stream pair

The original LTR Data ROT13 ran twice in one Anomalous boot. In the
96 MiB guest the first process printed `Uryyb, Al!NOP` in four writes.
Its read limit fell from seven bytes to one. A blank line supplied EOF.
The process exited 0 and Anomalous restored all 24,119 initially free
frames before requesting the next selection. Both tasks and their
mappings were gone. The channel had retired and the application region
and transition stack had been wiped.

[Run the example](../../docs/djinn.md#run-two-rot13-streams-in-one-boot) · [ADR 0404](../../docs/adr/0404-run-two-independent-windows-streams.md)

## A fresh read limit

The guest accepted the original executable again. This time delivery
one contained sixteen bytes. After the first write the new process
accepted another sixteen bytes, then three, then one. Its output was
`0123456789NOPQrsMLKJIHGFEDCBAZYXAl!N`. It reached its own EOF, exited
0 and released its resources. The programs ran in sequence. The host
supplied both input histories separately.

The disk SHA-256 was
`e2eabf6b441b1d54eeff74a608ad70285022ccbe12eaad13559f06b6ba0edce7`.
Writes and bytes refer to each Windows process. Calls and commits
include the five other Ny runs in the same boot.

| Case | First writes | First bytes | Second writes | Second bytes | Calls | Commits |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Two streams | 4 | 13 | 4 | 36 | 48 | 42 |
| Empty stdin | 1 | 2 | 1 | 1 | 36 | 30 |
| Long input | 257 | 257 | 259 | 259 | 1,064 | 1,058 |
| Extended input | 4,097 | 34,832 | 4,098 | 34,833 | 16,422 | 16,416 |

The first three cases agreed under QEMU TCG and KVM after normalizing
the firmware memory region count. Empty stdin left just the two
initial chunks, `AB` and `Z`, which produced `NO` and `M`. The extended
case ran under KVM. In another 16 KVM boots the first process ended
at each read limit from 1 to 16. The second accepted two full chunks
each time and ended at the complementary limit from 16 down to 1.

## Refusals and replay

Eight TCG boots covered a reply above the one-byte limit, a
selection queued with EOF, two opening tags repeated at the second
prompt, a different executable, the wrong profile for the second
stream, and two malformed replies to the second process. Both late
refusals preserved the first process's completed work and released
the second process before reporting failure.

Across the first three cases the verifier rejected 793 altered
transcripts or input histories. These included exchanged histories,
missing releases and mismatched write counts. Recovery after an
interrupted stream with several committed writes remains open.
