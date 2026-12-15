---
title: "Anomalous — Native Program Clock"
date: 2026-12-14
tags: [nil, antimatter, native-abi, clock, capability, conformance]
status: active
---

# Native program clock

Operation 3 on the opt-in ANPG program gate reads the boot monotonic
timebase. The kernel converts PIT ticks to whole milliseconds using
the configured ratio. An authenticated task with the retained clock
grant receives a scalar result and its committed sequence. Every clock
reply is preceded by a comparison of the full saved frame with its
entry snapshot.

The granted task succeeds twice and receives seven shape or sequence
refusals. Its second reading is at least its first. The ungranted
task receives three denials, including after setting the clock bit in
its writable startup descriptor. Denials return zero reply values.
Both tasks release their grants and resources on exit. The clock
client fits 6,645 bytes in the existing two executable pages.

Unit tests exercise the live task binding, wrong incarnations,
sequence exhaustion, wrong timebase, saturation and out-of-range samples.
They also verify that correcting a failed request allows reuse of
its sequence.

All 22 qualification targets passed against 965 frozen non-Markdown
files. The same native program image passed with 96 and 320 MiB on
both QEMU TCG and KVM. Each accelerator also passed the missing,
short and corrupted edition-source refusals. The native manifest
image, mixed Ny/Matrix vessel image and vessel transcript matched
the previous checkpoint byte for byte. The VirtualBox driver was
present without read or write access for the current user.

The clock service is now available to the bounded native program
fixture. Connecting it to an admitted NIL interpreter task follows
the existing corpus gate. Three retained fault-handling corpus
editions still refuse raw validation and each emits 65 bytes in
the pinned SDK. Their reference outputs are saved for the next
typed fault dispatch and unwind slice.

The images, logs and source hashes are indexed in
`work/native-program-monotonic-clock-2026-12-14`.
[ADR 0158](../../docs/adr/0158-qualify-task-bound-native-monotonic-clock.md)
