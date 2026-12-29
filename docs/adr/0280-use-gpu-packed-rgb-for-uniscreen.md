# ADR 0280 — Use GPU-packed RGB for Uniscreen

Accepted 2026-12-28 for the hosted Uniscreen queue.

## Context

The [booted desktop](0271-queue-booted-uniscreen-scenes.md) consumes
top-first RGB8. Vesper formerly read back RGBA and copied each pixel into
a second private vector before publishing the frame. The renderer can
produce the exact queue layout during the final paint pass.

## Decision

Pin [Vesper Radeon v1-rc.9](https://github.com/exec-software/exec-anomalous-vesper-radeon/blob/63564c6f4fd8489300f4b27ad60824aeced293b6/docs/adr/0016-pack-queue-rgb-in-the-paint-shader.md).
In queued mode the final shader packs each group of four horizontal
pixels into three RGB words. A separate alpha plane stays private for
verification. Intermediate blur passes and the linked desktop retain
interleaved RGBA.

Keep the VRQ1 region, render provider, sequence numbers and
[SDMA addresses](0276-verify-guest-gpu-addresses.md) unchanged. Both
SDMA modes still copy 3 MiB. The host publishes only the 2.25 MiB RGB
prefix after the [release checks](0278-require-cpu-release-before-presentation.md).
The guest still validates the receipt, stages the frame and presents
through Threshold. CPU replay remains available. No new app permission,
Dimension API or guest driver access is needed.

## Tradeoffs

The renderer saves 2.25 MiB of private memory and a host conversion pass.
The final queued paint pass adds shared tile storage and a workgroup
barrier. The smaller shared payload does not reduce the SDMA transfer.
Linux retains the physical GPU and monitor.

## Verification

Follow the [queue instructions](../optional-runtime.md#booted-uniscreen-renderer).
Compare full QEMU scanouts on Radeon and Mesa. Run both SDMA smoke tests
on the reference device, including recovery after a missing fence or
mapping release. Check that the linked Radeon and Mesa scenes still
match CPU output, especially around blur. Time publication separately
from GPU rendering and readback. Keep CPU reference comparisons enabled
for correctness tests and disabled for interactive timing.
