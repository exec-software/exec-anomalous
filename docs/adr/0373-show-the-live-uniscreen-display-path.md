# ADR 0373 — Show the live Uniscreen display path

Accepted 2026-12-30 for the Uniscreen Display inlay.

## Context

Radeon can return a rendered scene over OpenGL, SDM1 or SDM2. The
[launcher](0369-select-hosted-radeon-readback-before-launch.md) can select
OpenGL after a clean profile refusal. A queue can also retire while the
inlay itself is being presented. PCI discovery, monitor timing and the
original launch request cannot tell the user which path remains active.

## Decision

Pin the [workspace service](../../vessels/workspace-service/docs/adr/0005-report-the-active-readback-path.md)
at v1-rc.6 and [Oculus](../../oculus/docs/adr/0006-show-the-active-display-path.md)
at v1-rc.2. Show the active desk as scaled geometry and trace three stages
through Settings → Display.

| Stage | Source |
| --- | --- |
| Renderer | Private workspace word 12 identifies the local, hosted or queued provider. |
| Transfer | Word 13 reflects the current queue, including a sealed SDMA profile or a retired queue. |
| Scanout | Threshold owns the guest framebuffer. Standalone hosted sessions leave scanout to the host. |

The existing Rust workspace bridge owns queue state. It exposes a scalar
through the existing display hook so the Ny guest need not infer state
from launch settings or keep a second history. Only the workspace can
mark retirement. The guest never receives GPU device access from these
words. The public SDK, queue protocol and kernel stay unchanged.

When the pending Display scene loses its renderer, the workspace replays
the immutable list on CPU. Oculus then paints the current status once.
A new CPU-only session starts with Direct transfer. An older workspace
that supplies a queue provider alone leaves transfer unreported.

## Consequences

Retirement while Display is open can cost one extra CPU frame. Idle
sessions need no polling. The preview contains bounds and focus, with no
desktop capture or additional input targets. The diagram describes the
path available to the presenter. Use the serial events to verify actual
work. Check the provider on `workspace.queue_ready`, the optional
`sdma_slot` and `sdma_ib` on `workspace.queue_complete`, and the reason
on `workspace.queue_retired`. A diagram alone cannot prove a physical copy.

## Verification

Run `uniscreen-smoke` through Djinn for the adapter, EDID and miniature
checks. Run `uniscreen-queue-smoke` and `uniscreen-queue-reference` with
KVM and TCG. Check transfer and renderer glyphs separately and require
identical CPU scanout elsewhere. Pause the host on entry to Display,
observe the fallback before any further input, then release the host.
Check the late reply, retained layout and fresh desktop.

Run `uniscreen-sdma-guest-smoke` for simulated receipts and withdrawal.
Use `uniscreen-sdma-smoke` and `uniscreen-sdma-va-smoke` on an eligible
host for the physical copy and corresponding transfer labels.
