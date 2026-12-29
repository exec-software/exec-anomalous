# ADR 0276 — Verify guest GPU addresses before presentation

Accepted 2026-12-28 for the optional Q35 Uniscreen development image.

## Context

The [guest-selected copy](0274-direct-radeon-readback-from-the-guest.md)
uses logical addresses. Relocation in the renderer leaves the final GPU
addresses outside the freestanding driver's test coverage. A receipt
containing only the slot and sequence cannot distinguish two command
pages associated with the same claimed slot.

## Decision

Add SDM2 beside SDM1 in the existing queued image. The launcher requires
the exact profile selected by the operator. Keep both CPU and ordinary
queued rendering available. Preserve the display Rite and all public
application interfaces.

The supervisor recognises SDM2 in the renderer offer and passes selector
6 to the [workspace service](https://github.com/exec-software/exec-anomalous-vessels-workspace-service/blob/cdcad5e71f6188657f491a7b8ef2a38121e534cb/docs/adr/0004-carry-guest-gpu-virtual-ranges.md).
Allow the queued freestanding entry to query its mode through one
additional scalar callback. The inspected Ny object builds two complete
packets and translation records at startup. The service seals 40 words,
then supplies one packet and its three mappings on every scene chunk.
The 124-byte header preserves whole RGB triples after the first 40 bytes.
Each chunk holds up to 327 records. All 1,816 records fit in six calls.

Check each chunk against the expected sequence, alternating slot and
fixed layout. In the shared VRQ1 region the guest owns bytes 48 through
87 and 96 through 143. The host retains the sequence and slot receipt
at 88 through 95 and supplies the full submitted command-page address
at 144 through 151. Validate the request and receipt before and after
staging the RGB result. A successful SDM2 event includes the zero-based
`sdma_slot` and the numeric `sdma_ib` address. A mismatched receipt
retires the queue and replays on CPU without publishing the staged frame.

The [Vesper adapter](https://github.com/exec-software/exec-anomalous-vesper-radeon/blob/7fcb7d6d85ef61444229a679a00cf661d384969c/docs/adr/0013-translate-sdma-addresses-in-the-guest.md)
requires the exact GPU virtual reservation at 0x200000000. It compares
the private copy with its own plan, installs the guest bytes without
relocation and reports the command page after a completed fence, an
intact context and [three confirmed unmaps](0275-scope-sdma-mappings-to-one-copy.md).

## Tradeoffs

A fixed layout avoids mutable negotiation during boot and lets three
components check each other independently. Layout changes require
coordinated pins. An occupied range prevents SDM2 startup. SDM1 keeps
allocator-selected addresses and remains separately selectable.

The renderer is trusted. The receipt checks protocol consistency and
cannot establish what an untrusted host executed. Linux owns the GPU
page tables, IOMMU, allocation, submission and reset. OpenGL still draws
the scene and Threshold still presents it. No task gains a physical
mapping or access to a GPU handle.

## Verification

Follow the [SDM2 instructions](../optional-runtime.md#guest-gpu-addresses).
Run both SDMA profiles with KVM and TCG on the 8060S. Check both command
pages, withheld fence and revocation results, CPU replay and a late
completion. The hardware-free guest check must reject an incorrect page
even when the slot and generation match. The kernel tests also change
individual chunk bytes and shared words during staging. Keep the ordinary
queue, Mesa reference and CPU desktop checks green.
