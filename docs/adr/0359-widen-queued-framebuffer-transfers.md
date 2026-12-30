# ADR 0359 — Widen queued framebuffer transfers

Accepted 2026-12-29 for the x86-64 Q35 Uniscreen development image.

## Context

The [queued presenter](0281-present-queued-rgb8-in-aligned-words.md) writes
and reads back 2,359,296 visible bytes per frame. Its three 32-bit accesses
per four pixels amount to 589,824 accesses in each pass. It also swaps
red and blue in a loop for each group on the standard VGA surface.
Measurements after [completion wake](0357-wake-the-queued-desktop.md)
put most of the remaining guest time between staging and acknowledgement.

## Decision

Keep the [private snapshot and receipt checks](0293-stage-queued-rgb8-directly.md)
and the existing full-frame admission rules. Only successful queue submissions
on the fixed Q35 linear VGA surface enter this path. No task receives the
framebuffer mapping.

The [kernel presenter](../../kernel/src/display.rs) takes eight RGB8 pixels
at a time. Each 24-byte group fits three 64-bit words. In BGR order, masks
select every third byte and shifts carry the two split pixels across the
word boundaries. The source can start at any byte. Nothing is read past
the last pixel of the group.

If the base and pitch are both eight-byte aligned, use three volatile 64-bit
accesses per group. If either is only four-byte aligned, transfer the same
bytes in six volatile 32-bit accesses. Other layouts, partial patches and
CPU replay retain the ordinary presenter.

Finish the entire write before starting readback. Check every visible word
against the private source before counting or acknowledging the frame.
Row padding stays untouched. Both workspace supervisors use the existing
fault teardown on a mismatch and report `frame_readback` in the withdrawal
record. Other rejected calls retain their existing classification. No
address, device contents or caller input enters that reason.

## Consequences and alternatives

The wide path needs 294,912 volatile accesses per pass. It preserves the
volume of data checked. Skipping unchanged rows would require trusted
evidence of their contents. Vector transfers would require explicit kernel
ownership of additional processor state. This change needs neither.
It assumes the linear memory of QEMU standard VGA and makes no claim about
access widths supported by physical PCI devices. The host still owns the
Radeon and the monitor.

## Verification

Run the kernel fixtures explicitly, then [boot the queue](../optional-runtime.md#booted-uniscreen-renderer)
with KVM and TCG.

```sh
cargo test --locked --package kernel --lib --features workspace_gpu_queue display::tests::queue_rgb8
./djinn run -- uniscreen-queue-smoke
./djinn run -- uniscreen-sdma-guest-smoke
```

Check all 192 single-bit inputs in RGB and BGR order, misaligned sources,
independent pitch and base alignment, guard bytes, row padding, partial
patches and corruption in each byte of a group and at the end of the frame.
Compare full guest captures with CPU replay. For timing, alternate old and
new guests on the same renderer, send the same keys, and take the captures
outside each timed interval. Guest acknowledgement includes readback and
logging. Physical scanout latency is outside the measurement.
