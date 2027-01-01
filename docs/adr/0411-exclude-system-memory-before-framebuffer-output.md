# 0411 Exclude system memory before framebuffer output

## Status

Proposed for the x86-64 kernel. This strengthens the bootstrap reservations
in [ADR 0012](0012-prove-bounded-bootstrap-memory-ownership.md). The version
and layout of the [Threshold handoff](../../specs/system/boot.md) are unchanged.

## Problem

A framebuffer with valid geometry can still overlap RAM. Reserving its
pages prevents future allocation but cannot make them device memory. The
early failure path could paint a diagnostic while rejecting a malformed
memory map, before establishing where those writes would land.

## Decision

Keep the serial port and fixed VGA text fallback available independently
of the advertised pixel buffer. Require a complete, validated copy of the
firmware map before even considering the buffer for diagnostic output.
Use the same [placement check](../../kernel/src/memory/mod.rs) for the
diagnostic and for allocator publication.

Check every byte in the half-open range starting at the advertised base
and extending through `pitch × height`, including final row padding. Reject
overflow, unbounded maps, any crossing of four GiB, and overlap with the
low MiB or linked kernel. Inspect the original descriptors before merging
or rounding. Skip disabled and zero-length records. Only a plain reserved
entry (kind 2, attributes 1) may overlap. A second enabled record for
volatile RAM, persistent memory, ACPI, defective memory or an unknown use
wins regardless of order. One byte is enough to refuse the handoff.

A conflict prevents allocator publication, boot drawing and interrupt
surface registration. Emit the fatal reason over serial first. After the
diagnostic routine returns, emit `boot.memory.diagnostic` with surface
`vga_text` or `framebuffer`. This records the completed output attempt.
It cannot guarantee that a monitor displayed the message.

## Tradeoffs

The extra pass examines at most 64 entries without allocating. A firmware
map can omit PCI windows or mark them reserved. Those descriptions do not
by themselves conflict with the inherited display. Neither establishes
PCI ownership. A firmware frontend that lends an ordinary RAM surface
will need an explicit ownership contract before this kernel can use it.
This change gives no new mapping, resize or application permission.

## Verification

Run `cargo test -p kernel --lib memory::tests`. Cover both ends of the
aperture, padding, exact adjacency, overflow, mixed descriptions, disabled
entries, unrecognized attributes and absent framebuffers.

Run `make threshold-aperture-smoke` with GNU binutils, Python 3 and QEMU
on Linux. Retain the [ordinary and two-display cases](0410-verify-the-inherited-display-aperture.md).
For the third boot, first reproduce the installed stage from its source.
In a private copy only, change the framebuffer base passed to the existing
kernel to a fixed address in the middle of 256 MiB of guest RAM. Keep the
kernel and disk sector locations unchanged. Compare the complete handoff
and require a single enabled volatile descriptor covering the test span.

Compare every byte of that span before launch and after the diagnostic
record. Require `framebuffer_conflict`, the fixed VGA fallback and no
allocator or ready event. The comparison checks final contents, not a bus
trace. The earlier kernel changed the span in this same fixture. No
physical display, guest disk or firmware configuration is modified.
