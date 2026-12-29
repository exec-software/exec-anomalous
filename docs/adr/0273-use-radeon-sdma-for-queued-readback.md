# ADR 0273 — Use Radeon SDMA for queued readback

Accepted 2026-12-28 for the opt-in Linux renderer on the reference 8060S.

[ADR 0274](0274-direct-radeon-readback-from-the-guest.md) supersedes the
host-only selection of copy commands. Physical submission remains on Linux.

## Context

[ADR 0271](0271-queue-booted-uniscreen-scenes.md) lets a booted desktop
submit a scene to a separate renderer. OpenGL manages all hardware work.
To qualify our own GPU command encoding, we need to observe actual
memory transfers, completion and withdrawal on the 8060S while keeping
the working desktop and the physical display available.

## Decision

Use the same Q35 queue image, provider 3, scene format and guest deadline.
The new `uniscreen-sdma-run` and `uniscreen-sdma-smoke` targets select a
separate build of the [Vesper Radeon helper](https://github.com/exec-software/exec-anomalous-vesper-radeon/blob/032ba3a86eb8621505b849a65f8b267791f6f8e7/docs/adr/0010-submit-radeon-sdma-copies.md).
It imports a driver-allocated output into the existing GL compute path.
Freestanding Ny checks the board, SDMA revision and transfer ranges,
then builds the copy packet. The Linux adapter submits through amdgpu
and checks the matching fence and reset state before exposing the result.
Two distinct 3 MiB transfers must match in full before queue publication.

Only the trusted renderer handles GPU virtual addresses, buffer objects
and commands. Anomalous still sends scene records and receives RGB8.
If startup fails the launcher exits. If a transfer fails after startup
the helper retires and the existing guest replay path takes over.
Pending mappings stay with the exiting process for Linux to retire.

## Consequences

The guest ABI, display label, Threshold scanout and default CPU image
stay unchanged. No additional device authority reaches a desk or an
application. The standalone packet checks require no GPU. The SDMA
renderer requires additional Linux libraries and the exact supported
board. It still waits for compute, reads the destination on CPU and
packs the result. Latency and throughput need separate measurements.

Linux continues to own firmware, GPU memory isolation, scheduling,
reset and the physical monitor. A native Anomalous submission path
still needs dedicated hardware qualification for all of those resources.

## Verification

Follow the [SDMA checks](../optional-runtime.md#radeon-sdma-readback).
Run the boot proof with KVM and TCG. Compare the full guest scanouts
and force a late response to exercise replay. Repeat the conventional
`uniscreen-queue-smoke`, `uniscreen-queue-reference` and `uniscreen-smoke`
checks to cover the other build paths.
