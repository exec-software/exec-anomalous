# ADR 0293 — Stage queued RGB8 directly in private memory

Accepted 2026-12-28 for the Q35 Uniscreen development image.

## Context

The [host renderer](0280-use-gpu-packed-rgb-for-uniscreen.md) publishes
589,824 atomic RGB8 words. The guest used its command scratch page to
hold each row before copying it into the private frame stage. That
second copy moved another 2.25 MiB per completed frame. The interval
between host publication and the guest's queue log also includes waking
the guest and writing the log, so it cannot establish the copy cost.

## Decision

Keep the supervisor as the sole guest reader of the
[shared queue](0271-queue-booted-uniscreen-scenes.md). The
[queue receiver](../../kernel/src/arch/x86_64/workspace_queue.rs)
acquires the matching completion, validates the receipt and selects the
fixed payload. The [private stage](../../kernel/src/display.rs) accepts
the exact word count only on an empty generation. It reads each shared
word once with the producer's atomic width and stores its little-endian
bytes in private RAM. No word alignment is required in the destination.
It marks the frame complete only after the last word.

Keep payload reads ahead of a second receipt check. If the generation,
slot or [command page](0276-verify-guest-gpu-addresses.md) changed,
the runtime discards and clears the snapshot before local replay.
Successful snapshots still require [full framebuffer readback](0281-present-queued-rgb8-in-aligned-words.md).
The command scratch page remains available for admitted requests and
CPU rows. No shared pixels or new permissions reach the workspace.

## Tradeoffs

The direct path removes one copy and 768 calls to the row admission
routine. It retains the private frame allocation, the atomic loads and
the complete clear on recycle. It cannot remove the guest's interrupt
wait or the cost of presenting the frame. The host is still trusted
to obey the one-outstanding-frame protocol.

## Verification

Run the queue library fixtures, including exact length, unaligned storage,
guard bytes, snapshot independence, mixed CPU rows and a changed command
page after the copy.

```sh
cargo test --locked --package kernel --lib --features workspace_gpu_queue queue
```

Follow the [QEMU checks](../optional-runtime.md#booted-uniscreen-renderer)
with KVM and TCG, including stale replies and CPU recovery. Compare
full-screen captures with the previous guest using the same renderer.
Measure the copy from the first successful receipt check to the start of
the second check, separately from waiting and serial output.
