# ADR 0278 — Require CPU release before Radeon presentation

Accepted 2026-12-28 for both hosted Q35 SDMA profiles.

## Context

[Scoped GPU mappings](0275-scope-sdma-mappings-to-one-copy.md) allow
readback after the fence, intact context and GPU revocation checks.
The renderer still held both destination CPU pointers throughout the
session. Copying into private staging and returning the CPU mapping are
separate operations. A release can fail after all bytes have been copied.

## Decision

Pin the [Vesper Radeon transfer policy](https://github.com/exec-software/exec-anomalous-vesper-radeon/blob/f540cd99a2f6e102f728891a0b849b87ce9db52f/docs/adr/0015-drive-readback-lifetime-in-ny.md)
for both SDM1 and [SDM2](0276-verify-guest-gpu-addresses.md). Freestanding
Ny in the hosted renderer sequences the maps, submission, completion,
revocation and private staging. The Linux adapter validates each operation
against the selected slot and retains the handles. After all three GPU
unmaps succeed, map only the selected destination for CPU access and
release it immediately after staging.

Keep the previous shared pixels and receipt until CPU release succeeds.
If its outcome is uncertain, retire the renderer and leave the allocation
for process exit. The existing guest refusal path replays the same scene
on CPU. No new workspace callback, application right, queue field or
Dimension API is needed. The guest still owns its desk, command selection
and Threshold display. Linux still owns physical resources and scheduling.

## Tradeoffs

Short CPU mappings remove a persistent path to both destinations and
make the access order testable. Map, first-touch and unmap costs can
increase. A libdrm acknowledgement establishes a hosted lifecycle check.
A native driver still needs independent device isolation and recovery
qualification.

## Verification

Run the [Radeon checks](../optional-runtime.md#radeon-sdma-readback).
The hardware-independent checks cover policy traces, partial acquisitions,
missing CPU addresses and lost releases. On the reference 8060S, run both
SDMA smoke targets under KVM and TCG. The third test renderer withholds
the successful CPU release on guest scene two. Require the previous
receipt and payload to remain intact, five matching CPU scanouts and a
working Settings inlay. The ordinary renderer must match the CPU desktop,
reject the late reply and shut down cleanly.
