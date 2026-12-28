# ADR 0245 — Render Lambda in bounded rows

Accepted 2026-12-27 for the opt-in Uniscreen guest.

## Context

The first vector build could present an interactive desktop, but its
fixed-width type, bar geometry and colours differed visibly from
Antimatter. The guest has a checked RGB8 row transport and fixed memory
budgets. Settings needs to soften the underlying cards while keeping
its foreground controls sharp.

## Decision

Use the running Antimatter components as the visual reference at the
guest's native resolution. Keep scene construction, input regions, the
command list, shortcut overrides and per-desk history in Ny. Keep split
geometry in Matrix. Select the same theme roles and compact tool spacing
as Lambda. Give the OS its own desk tabs and system actions.

Retain the existing Rust row adapter for geometry, outline coverage,
gradients and filtering. This code owns the lifetime of the checked
workspace buffers and the one complete row handed to the transport.
Placing the filter there keeps the rows and their scratch storage private
to that adapter. Ny chooses the blur boundary and opacity. The adapter
receives no action IDs or desktop state. Its named private imports are
checked when the guest is linked. No NIL SDK or public Dimension ABI
change is required.

Use [a pinned Noto Sans subset](https://github.com/exec-software/exec-anomalous-vessels-workspace-service/blob/main/src/uniscreen_outlines.md).
Accumulate advances in 1/64 pixels and round only at glyph placement.
Integrate eight vertical samples with horizontal span coverage. Compute
the radial shading, dither and vignette from scene parameters. The
palette dims the desk. Settings and other full inlays use a separable
approximation to a 3-pixel backdrop blur. Keep eleven half-width RGB
rows (16,896 bytes) and composite the foreground at full resolution.

Keep the 1,792-primitive and 24-explicit-layer limits. Select the existing
linker section collection option for Uniscreen to remove unreachable
kernel sections. Keep Threshold's 384 KiB staging limit, post-link
inspection and the other image profiles unchanged.

## Consequences

The compositor needs no additional full-screen backing store. Filtering
costs CPU time when an inlay is open. Text currently covers printable
ASCII, with integer origins and no shaping or hinting. Browser text and
edge coverage can differ. The canvas redraws on input by default.
[ADR 0247](0247-advance-the-canvas-on-idle-wakes.md) adds optional motion. GPU execution,
new display modes and editable guest connections remain separate work.

## Verification

Run `./djinn run -- uniscreen-render-smoke` and `./djinn run -- uniscreen-smoke` with
`ANOMALOUS_QEMU_ACCEL=kvm` and `tcg` where available. The latter
checks both the serial acknowledgements and the actual VGA scanout.
Use the [development guide](../development-guide.md) to capture and
compare Antimatter with the guest at 1×. The
[measurement notes](../../notebook/Development/2026-12-27%20Lambda%20Rendering.md)
distinguish shared regions from OS-specific content.
