# ADR 0252 — Pack the guest outline table

Accepted 2026-12-27 for the existing Uniscreen row renderer.

## Context

The guest at `49ace94` used 385,024 of the 393,216 bytes available to
Threshold's flat kernel image. Extending Settings would consume most of
the remaining room. The contour table alone used 32,000 bytes of edges.
Keep the coverage, advances and full font license described in the
[outline asset notes](https://github.com/exec-software/exec-anomalous-vessels-workspace-service/blob/main/src/uniscreen_outlines.md).

## Decision

Keep the imported edges readable. Pack them at compile time in the
[row renderer](https://github.com/exec-software/exec-anomalous-vessels-workspace-service/blob/main/src/uniscreen_type.rs)
that already owns the immutable table under [ADR 0245](./0245-render-lambda-in-bounded-rows.md).
The new Rust code is confined to that adapter because it changes the
private storage and iteration of its own compiled asset. Moving that
iteration across the Ny boundary would expose the storage format to
the desktop and add calls in the inner scanline loop. Ny keeps the
existing drawing contract.

Start each glyph independently. Use a single word for a short edge
and two absolute endpoints when any delta exceeds its field. Check the
coordinate limits, ordering and packed length at build time. Read the
same sorted edges on demand, stopping below the current scanline.

## Consequences

The 4,000 edges occupy 18,252 bytes. In a build with only this change
the flat kernel fell to 372,736 bytes, recovering three 4 KiB pages.
Each painted row spends extra CPU time reconstructing endpoints. No
heap, runtime font loader, additional boot extent or interface is needed.
Changing the pinned font requires rechecking the packing bounds.

## Verification

Run the pinned FontTools regeneration check in the asset notes and
`./djinn run -- uniscreen-render-smoke`. The renderer tests compare every decoded
edge, advance and license byte against the source and paint the complete
printable ASCII set at sizes 8 through 96. Run `./djinn run -- uniscreen-image` to
inspect the boot extent and `./djinn run -- uniscreen-smoke` for QEMU scanout.
