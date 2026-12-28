# ADR 0269 — Render the Uniscreen guest on a hosted Radeon

Accepted 2026-12-28 for opt-in Linux development.

## Context

[Guest discovery](0246-observe-the-preferred-display-timing.md) identifies a
display adapter and sometimes a preferred monitor timing. The boot path
has no isolated Radeon submission queue or native GPU recovery mechanism.
We can qualify a renderer with the actual desktop today while keeping the
[bounded CPU compositor](0245-render-lambda-in-bounded-rows.md) as the
guest's implementation and pixel reference.

## Decision

The three [Radeon targets](../optional-runtime.md#hosted-radeon-renderer)
verify the same source units and run the same image builder as
`uniscreen-image`. If the build succeeds, link its checked Ny/Matrix
object and pinned freestanding archive into a Linux process. Only trusted
checkout and build inputs are appropriate. The host runs the presenter
directly, outside the kernel and its isolation boundary.

- [Workspace service](https://github.com/exec-software/exec-anomalous-vessels-workspace-service/blob/baeda38b4f95ba81f7129bce348cab578eebd694/docs/adr/0001-share-uniscreen-raster-inputs.md)
  exposes clipped commands, the gradient table and unrounded glyph
  coverage to host builds. This reuses its Rust geometry and validation.
- [Vesper Radeon](https://github.com/exec-software/exec-anomalous-vesper-radeon/blob/5645d7d65d5d3bd5ed7fdd877f9ec1371f989840/docs/adr/0008-render-uniscreen-on-a-hosted-radeon.md)
  bins the commands in a Rust adapter using those types directly. Its
  private C bridge owns the Linux graphics context and translates input.
  Compute shaders rasterize and blend the shapes, apply the separable
  blur and composite the foreground. Interactive presentation stays on
  the GPU. Verification downloads the frame and compares every pixel.
- [Oculus](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/96e1ca5da30d1c3a639188a090b67b0c8aba70d6/docs/adr/0004-report-the-hosted-renderer.md)
  owns the UI in Ny and Matrix. Private display word 12 distinguishes
  hosted Radeon (1) from the explicit software reference (2). Native
  callers return zero and retain the PCI and EDID display. The public
  Dimension surface, rite ABI and guest imports are unchanged.

## Consequences

The hardware target requires a Radeon OpenGL context. The separate
reference target explicitly requires a software renderer. Neither target
passes the host adapter through to QEMU or changes the monitor mode.
The surface stays at 1024 × 768. The host reproduces logical input and
animation steps. Event timing and device ownership differ from the guest.

Native rendering still needs isolated resource ownership, submission,
completion, revocation and recovery. Direct display control also requires
a verified association between the boot surface, controller and connector.
The kernel continues to present CPU rows through Threshold.

## Verification

Run the [comparison commands](../optional-runtime.md#hosted-radeon-renderer).
Compare the staged, reversed, free and Canvas frames against QEMU after
the same number of input events. The session card displays that count.
Verify that forced software fails hardware mode, then use the interactive
run to test a drag, **S → Down → Down → Enter**, **Ctrl+K** and **M**.
Run the Djinn CLI and target tests to check source validation and failure
propagation when the image build fails.
