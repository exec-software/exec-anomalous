# 0406 Hold both Radeon apertures through recovery

## Status

Proposed for x86-64. The proof runs the pinned Ny driver in a dedicated
q35 image with an in-memory PCI device. There is no physical resize path.

## Problem

A valid size proposal cannot reserve space on a bridge or establish that
a GPU stopped issuing DMA. A lost response can follow a completed write.
Reusing either address range too early can send a client to the wrong
device. A passing hosted policy test also says little about the exact
instruction stream linked into an interrupt-masked kernel.

## Decision

Keep the [transaction policy](../../vesper/radeon/docs/adr/0026-retain-both-apertures-through-recovery.md)
in Vesper. Put [parent and child reservations](../../kernel/src/arch/x86_64/pci/aperture.rs)
in the PCI owner. Link the actual scalar Ny entry, the matching freestanding
runtime and a fixed test device only for `make radeon-owner-smoke`. Use
the private synchronous ABI. No application gets a configuration offset,
bus address, register writer, approval issuer or DMA operation.

The owner must hold exclusive control of one bridge window, its entire
reserved map and one live BAR0 binding. Its durable lifetime must outlast
the driver. A new owner may only be created after independent reconciliation
of that map and retirement of the prior incarnation and all approvals.
Recreating the ledger to clear an unknown result is forbidden. An
untrusted caller cannot instantiate this owner.

1. Check the reference 8060S identity, function and parent identity,
   generation, size mask, current allocation and parent bounds. Check
   every known reservation. Reject unknown or colliding extents. The
   caller supplies an independently verified bus window within the
   platform's physical address limit. The ledger also caps it at 52 bits.
2. Consume a separately held one-shot approval for the exact parent,
   binding, original and target ranges and requested length. Burn its
   increasing serial before considering geometry. Only the smallest
   supported growth qualifies. Allow growth in place or disjoint
   relocation entirely inside that parent.
3. Hold both ranges through every effect. The ledger contributes only
   the three reservation guards. The device owner supplies independent
   evidence for exclusive use, detached and idle display, idle DMA,
   blocked submissions, no mappings, DMA fencing, masked interrupts and
   an independent recovery display. Initial memory decode is on with
   INTx disabled and bus mastering and I/O decode off.
4. Drain prior effects and verify the same authorization, lease and
   hardware at each observation. Compare the frozen snapshot again under
   exclusion immediately before each action. An unacknowledged forward
   action can only lead to recovery or quarantine. A partially programmed
   endpoint is recoverable only immediately after apply, with decode off
   and every field drawn from a reserved endpoint. Require exact states
   after enable, rollback-disable and restoration. Never retry a failed
   recovery or seal.
5. Match the Ny receipt, the owner's sealed decision and a final live
   sample before freeing either reservation. A missing result, stale
   binding, lost seal or mismatch leaves both charged and the device
   fenced. No timeout or second invocation releases that claim.

## Tradeoffs

The implementation intentionally refuses ambiguous or incompletely
described hardware. It handles a single endpoint under a stable parent.
A general allocator still needs bridge hierarchy and platform address
constraints. The in-memory fixture supplies the external guards and
emulates changes. It cannot qualify hardware register order, engine
quiescence, reset, IOMMU isolation, fallback scanout or physical recovery.
A hardware adapter must independently provide each of those before any
physical write. The diagnostic never resizes the boot framebuffer.

A Linux reading of supported sizes, assigned length and visible memory
can inform a user. Without a separate programmed size and a live owner,
it cannot enter this path. Hosted Dimension observations grant no resize
authority. Normal boots retain the existing display path.

## Verification

- Run `cargo test -p kernel --lib --features radeon_owner_test` and
  `cargo test -p xtask radeon_owner_smoke`. The host cases cover overlap,
  smaller supported sizes, replay, changed identity, stale observations,
  every guard bit, partial updates, lost results and contradictory receipts.
- Initialize `vesper/radeon` v19 at `d10af34d8865a5e30ea8314f0bae1ccc73a51c29`.
  Use a Linux LLVM NIL SDK, GNU binutils and QEMU. Run
  `NIL_SDK=/absolute/sdk make radeon-owner-smoke` with each qualified build.
  SDKs `7666887` and `75d2384` use Clang 18 on generated IR. SDK
  `b2df91e487a04f53954e4f931f782c3f812486b4` uses the assembler's
  `--general-regs-only` profile directly. See [Vesper ADR 0028](../../vesper/radeon/docs/adr/0028-select-the-nil-scalar-assembler-profile.md).
  The [builder](../../tools/xtask/src/radeon_owner_smoke.rs) requires
  an exact pair of SHA-256 digests for the object and runtime archive.
  Each build route produces different bytes. Mixing known digests would
  accept untested combinations, so both cross-pairs fail before linking.
  Any new pair needs another boot and explicit review. The builder
  checks that the three interface symbols are absent from the normal
  image and present exactly once in the proof, then checks the final
  executable disassembly for vector and floating-point state use.
- Require one verified event in the complete q35 transcript. The first
  seven cases cover one commit, four restorations (lost disable, lost
  apply, partial apply, lost enable) and two quarantines (lost final
  seals). The final [three register cases](0407-check-each-radeon-configuration-effect.md)
  use the same entry and ledger.
  Verify effect counts, original and target availability and refusal of
  new work after quarantine. The cases destroy separate simulated
  machines only after checking retained reservations.
