# ADR 0369 — Select hosted Radeon readback before launch

Accepted 2026-12-29 for Linux development with the Q35 Uniscreen queue.

## Context

The host can paint an entire desktop on Radeon while the live PCI
subsystem word needed to authorize an SDMA copy is unavailable. Developers
need to distinguish a refused profile from a broken probe and from a
failure after work has begun.

## Decision

Pin Vesper Radeon v1-rc.11. Expose its [host preflight](../../vesper/radeon/docs/adr/0018-check-the-active-sdma-profile.md)
as `vesper-sdma-probe`. This Djinn target runs without a guest image or
QEMU. It inspects the EGL device and reports the live PCI words, SDMA
properties and reason for rejection. It never sends a copy.

`uniscreen-sdma-prefer-run` builds a fresh queue image and makes one
choice before launch. Successful preflight chooses SDM1. An explicit,
clean profile refusal selects ordinary OpenGL readback. Other errors stop
the launch. The selected renderer repeats its own checks. No failure once
selected can trigger a second renderer. The existing [CPU replay](0357-wake-the-queued-desktop.md)
path handles withdrawal of an active queue.

## Consequences

The opt-in launcher initializes EGL twice. No result becomes a reusable
permission. Strict SDM1 and SDM2 targets remain suitable for qualification.
The guest protocol, Settings renderer identity and display ownership stay
unchanged. The host still owns the GPU and monitor.

## Verification

Run `vesper-sdma-smoke`, `vesper-sdma-memory-smoke` and
`vesper-sdma-policy-smoke` through Djinn. Check the real
`vesper-sdma-probe` exit and exercise `uniscreen-sdma-prefer-run`.
On a missing live subsystem word, require zero copies, a clean refusal and
OpenGL selection. Check both strict modes refuse the same observation.
Compare the selected queue with CPU scanout on KVM and TCG. Confirm a
stalled renderer still retires and a late result cannot change the desk.
