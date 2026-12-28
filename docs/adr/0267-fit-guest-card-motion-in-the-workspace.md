# ADR 0267 — Fit guest card motion in the workspace

Accepted 2026-12-28 for the opt-in Uniscreen guest.

## Context

The [split desktop](0266-resize-uniscreen-splits.md) used 262,056 of
262,144 available executable bytes. Drawing intermediate card layouts
and adding a separate motion preference exceeded that limit. The desktop
already has the necessary layer opacity, clipping and bounded input waits.

## Decision

Keep the [presentation policy](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/031639f5ff277dd4e2142c97f3c2b26a6c5a0192/docs/adr/0003-settle-guest-card-layouts.md)
in Oculus. The Ny presenter draws six positions on a change of arrangement,
honours Card motion and lets input redirect or complete a move. Every
position goes through the existing [row compositor](0245-render-lambda-in-bounded-rows.md).

Use the [Uniscreen build adapter](../../tools/xtask/src/workspace_dev/uniscreen.rs)
to request both the direct object and the corresponding LLVM IR from the
pinned NIL assembler. That generation exposes IR but has no size mode.
Compile the IR with Clang 18 at `-Oz`, targeting x86-64 with the large
code model, general registers only, static addressing and no red zone.
Use the existing Rust artifact inspector here because it owns the pinned
tool invocations, exact import list and final ELF checks for this image.

Remove prior outputs before starting. Require the exact same imports on
both objects so that optimization cannot hide an extra dependency. Keep
the post-link checks for the entry, bridge, failure hook, scalar code,
segment permissions and limits. The kernel, ordinary workspace image,
rite vessel and SDK pins are unchanged.

## Consequences

The tested service uses 238,872 bytes, leaving 23,272 bytes in the
existing mapping. This path now requires `clang-18` on the build host.
Its executable is a host prerequisite outside the NIL manifest. Output
size can vary by tool build. A machine that only runs the disk image in
QEMU does not need Clang or the SDK. The settling curve matches Lambda's
geometry at the sampled points. Frame duration depends on the guest.

## Verification

Follow the [guest setup](../optional-runtime.md#uniscreen-guest), then run
`./djinn run -- uniscreen-card-smoke`, `./djinn run -- uniscreen-palette-smoke`
and `./djinn run -- uniscreen-smoke`. Compare the ten `cards-*` scanouts
from separate KVM and TCG capture directories. Check Home reversal,
quiescence and single-frame placement with motion off on both desks.
Check `wc -c build/uniscreen/workspace_service.bin` against the allocation.
Repeat the image build with `clang-18` absent from PATH. It must identify
the missing optimizer and leave no reusable `build/uniscreen/guest.o`.
Restore the tool and rebuild before launching the guest.
