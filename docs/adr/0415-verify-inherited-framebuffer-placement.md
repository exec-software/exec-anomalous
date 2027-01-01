# ADR 0415 — Verify inherited framebuffer placement before drawing

- Status — Proposed for the x86-64 kernel and host boot checks
- Date — 2027-01-01
- Related decision — [Bootstrap memory ownership](0012-prove-bounded-bootstrap-memory-ownership.md)

## Context

A structurally valid [Threshold handoff](../../specs/system/boot.md) can
point a framebuffer into RAM. Reserving its pages prevents allocation but
cannot make them display memory. Even a diagnostic drawn while rejecting
the memory map could overwrite those bytes. Sizing a live display BAR to
check the handoff could also take away the console.

## Decision

Use the same [placement check](../../kernel/src/memory/mod.rs) for early
diagnostics and allocator publication. Require a validated, copied E820
map first. Check the entire half-open range of `pitch × height` bytes,
including final row padding. Reject arithmetic overflow, an end above
four GiB or an overlap with the low MiB or linked kernel.

Examine the original descriptors before normalization, at most 64 entries.
Ignore disabled and empty entries. Only plain reserved memory (kind 2,
attributes 1) may overlap. A single byte of any other enabled description
prevents use, even if a second descriptor marks that byte reserved. Firmware
may also omit a PCI window from the map.

Report the fatal reason over COM1 first. If the advertised buffer is
unsafe or the map could not be copied, attempt the diagnostic on fixed
VGA text memory. Emit `boot.memory.diagnostic` after the draw routine
returns. Its `surface` field records the attempted output. A display in
graphics mode can hide VGA text.

Keep the independent aperture check in the existing Python and Djinn
host test workflow alongside the Threshold stream checks. Boot a private
q35 TCG guest without network, hardware passthrough or a host display.
After `boot.ready`, pause it and compare QMP’s assigned BARs with the
88-byte version-2 handoff at the checked stage-2 ELF symbol. Check the
geometry, disjoint color channels, exact base and complete containment in
the standard VGA 32-bit BAR0. QMP omits the PCI header type, so the test
fixes the type-zero model and checks its identity, slot and BAR layout.
Only the expected pair with a distinct secondary VGA assignment satisfies
the ambiguity control.

For the RAM conflict, reproduce the image’s loader bytes from source.
Assemble a private copy with one change immediately before the kernel
call. Point the framebuffer at the midpoint of the 256 MiB guest memory.
Keep the kernel and disk sector locations unchanged. Confirm the handoff
and a single enabled volatile RAM descriptor covering the span. Compare
all its bytes before launch and after the terminal diagnostic. QMP reads
only bounded ranges fixed by the fixture or the checked loader symbols.
No raw addresses or guest memory appear in the result.

## Tradeoffs

The map pass needs no allocation. It excludes conflicting system memory
but cannot identify who owns a PCI window. A future RAM-backed display
needs a separate ownership contract. The byte comparison checks final
contents and cannot detect transient writes that were reversed.

The emulator comparison establishes neither scanout ownership nor permission
to map or resize a BAR. A 64 GiB BAR0 as observed on the Radeon 8060S cannot
start at a positive aligned base in the BIOS frontend’s 32-bit address range.
That profile still needs a verified alias or a wider handoff and mapping,
plus evidence linking the active output to its PCI function.

## Verification

Run `cargo test --locked -p kernel --lib` for ownership, extent, overflow
and descriptor cases. On Linux with Python 3, QEMU and GNU binutils, run
`./djinn run -- threshold-aperture-smoke`. It runs the
[offline checks](../../scripts/test-threshold-aperture.py) and
[three boots](../../scripts/threshold-aperture.py). Require the single
display to fit, the dual display to be ambiguous and the RAM conflict to
stop with `framebuffer_conflict`, `vga_text` and unchanged RAM before any
allocator or ready event. The `threshold.aperture.fixture` summary must
keep `scanout_owner_verified` false.
