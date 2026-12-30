# ADR 0281 — Present queued RGB8 frames in aligned words

Accepted 2026-12-28 for the Q35 Uniscreen development image.

## Context

The [last paint pass](0280-use-gpu-packed-rgb-for-uniscreen.md) already
produces the RGB8 payload that the guest expects. After the supervisor
stages it, the generic presenter still writes and reads each byte of a
24-bit framebuffer separately. In a QEMU input trace, this interval
accounted for more time than rendering and staging combined.

## Decision

Keep publication in the [kernel presenter](../../kernel/src/display.rs).
It owns the validated Threshold mapping and the borrow of the private
frame. The [workspace runtime](../../kernel/src/arch/x86_64/workspace_runtime.rs)
selects the grouped transfer only after successful version 2 submission
to the [Q35 queue](0271-queue-booted-uniscreen-scenes.md). The queue
requires a single matching standard VGA device. The Ny service retains
the same display right and never receives an aperture address.

After normal preflight, require a full 1024 × 768 frame at the origin,
an equally sized 24-bit surface, eight-bit channels in RGB or BGR order
and word alignment of both the aperture and the pitch. Otherwise use
the generic presenter before making any writes. CPU rows and replay
always use the generic path.

Write four pixels as three volatile 32-bit words. Swap red and blue
per pixel for BGR. Leave row padding untouched. Finish the entire write
before reading back the words in a second pass. Any mismatch returns
the existing readback error and withholds the frame acknowledgement.

## Tradeoffs

The number of volatile accesses per pass falls from 2,359,296 to
589,824. Both passes still touch every visible byte. This specialization
relies on the linear VGA memory of the fixed QEMU profile. It establishes
no access-width guarantee for physical devices. Linux still owns the
Radeon and the monitor. Readback does not measure time to visible scanout.

## Verification

Run the host fixtures with the kernel library target explicitly selected.

```sh
cargo test --locked --package kernel --lib --features workspace_gpu_queue display::tests::queue_rgb8
```

Check both channel orders, unaligned source bytes, destination alignment,
row padding, guard bytes, alternate masks, partial frames and corruption
of the last visible byte. Follow the [queue and SDMA checks](../optional-runtime.md#booted-uniscreen-renderer)
with KVM and TCG. Compare whole scanouts with the CPU reference, including
CPU replay after a late reply or a withheld mapping release. For timing,
hold the host renderer fixed and compare identical input sequences from
QMP key submission to the guest frame acknowledgement. Capture the
screen after each acknowledgement, outside the timed interval.
