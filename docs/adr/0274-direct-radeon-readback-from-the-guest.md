# ADR 0274 — Direct Radeon readback from the guest

Accepted 2026-12-28 for the opt-in Q35 development machine.

## Context

[ADR 0273](0273-use-radeon-sdma-for-queued-readback.md) qualified Ny
packet encoding on the host. The booted desktop could only submit a
scene. We want the workspace to choose a copy for each frame while the
host retains sole authority over the physical GPU. An expired or
misdirected response must never displace the guest's CPU replay.

## Decision

Build the [Vesper Ny entry](https://github.com/exec-software/exec-anomalous-vesper-radeon/blob/2c690c84f138aa74b5e3cf0b710b2b1172f96920/code/vesper/radeon/sdma_guest.ny)
as a separate freestanding object in the queue image. Check its imports
before and after renaming its entry with GNU objcopy. Check both strong
symbols in the linked workspace text and exclude them from the ordinary
desktop. Run the entry once in the unprivileged workspace before starting
the desktop, only when the supervisor selects this profile. The workspace
receives two complete eight-word COPY_LINEAR templates. The addresses in
these templates identify logical roles only.

Accept SDM1 only on a fresh Radeon queue. Private selector 5 requests
this path. The public renderer remains provider 3. No application gains
a new rite or a mapping. The [workspace service](https://github.com/exec-software/exec-anomalous-vessels-workspace-service/blob/4b659e36f6f4d3087cabcdf6a4dae44b138671d3/docs/adr/0003-select-logical-copy-slots.md)
chooses slot zero for sequence one, then alternates after each acknowledged
scene. It repeats the request on every chunk. A 76-byte header and at most
331 twelve-byte records keep the suffix after byte 40 divisible by three
and fit the existing display rite. Ordinary queued scenes retain the
40-byte header.

The supervisor checks the entire packet against the next sequence and
slot before accepting each chunk. It publishes one complete scene to the
[renderer](https://github.com/exec-software/exec-anomalous-vesper-radeon/blob/2c690c84f138aa74b5e3cf0b710b2b1172f96920/docs/adr/0011-bind-guest-sdma-requests-to-private-slots.md).
The renderer checks and relocates a private copy of the logical request,
compares it with its prebuilt command and submits only that command.
After fence completion it publishes pixels and a receipt containing the
sequence and one-based slot. The supervisor checks the packet and receipt
before staging RGB8 and again before presentation. A mismatch or timeout
retires the queue for this boot. The workspace replays the scene on CPU.

## Alternatives

Host-only selection keeps the older protocol but cannot exercise the
guest's command builder, sequencing and recovery. Direct submission from
shared memory would let a peer change a command after inspection. Device
assignment requires an independently qualified isolation and reset path.

## Consequences

The second destination and command page cost 3 MiB plus 4 KiB. Only one
frame can be outstanding. These slots share a GPU address space. The host
is still trusted to render the scene correctly. Linux amdgpu owns mappings,
firmware, scheduling, isolation and reset. Threshold retains scanout.
Physical device assignment and driver recovery on bare metal remain open.

## Verification

Run the [readback checks](../optional-runtime.md#radeon-sdma-readback).
The guest-only boot must detect a successful response naming the wrong
slot and reproduce two full CPU scanouts. On the 8060S, verify alternating
receipts, compare the desktop against CPU rendering, withhold a fence and
force a late completion. Repeat with KVM and TCG. Run the ordinary Radeon
and Mesa queue proofs plus the unqueued desktop checks. Run
`cargo test --locked --package kernel --lib --features workspace_gpu_queue`
for malformed chunks, sequence exhaustion and receipt changes during staging.
