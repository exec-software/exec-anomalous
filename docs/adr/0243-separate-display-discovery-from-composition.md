# ADR 0243 — Separate display discovery from composition

Accepted 2026-12-27 for the opt-in Uniscreen guest.

## Decision

Use **Vesper** as the driver area and **familiar** for a driver vessel
under [ADR 0172](0172-adopt-the-gigarepo-layout-and-the-grimoire-term.md).
Each driver uses the Execute Starter Kit in an independent repository
`exec-anomalous-vesper-<project>`. Pin the reviewed revision at
`vesper/<project>`. The first is [Vesper Radeon](https://github.com/exec-software/exec-anomalous-vesper-radeon),
the AMD display driver targeting the Radeon 8060S.

[Oculus](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md) owns composition. The Ny presenter orders
the scene, clips, input regions and group opacity. The existing ring-3
service replays the vector commands and submits RGB8 rows to the checked
workspace transport. Keep the existing fixed output through Threshold.

## Discovery contract

[ADR 0246](0246-observe-the-preferred-display-timing.md) subsequently
assigned the upper halves of the first four scalars to timing data.
The six PCI words below remain in the low halves.

Only the Uniscreen image builder selects `workspace_display_probe`.
At service entry, the single x86-64 boot processor samples segment zero
through the PCI configuration address selector with interrupts masked.
It saves and restores the selector and reads the data port. No configuration
data is written. This mechanism requires exclusive access to the selector.
Revisit it before adding another user or a second processor.

The kernel counts type-zero display functions and rechecks the identity
of the first match. It passes six zero-extended scalars in the SysV integer
argument registers. In order they are identity, memory-decode bit, class
and revision, header-type byte in place, subsystem identity, and state.
States are absent (0), one candidate (1), multiple (2) or failed validation
(3). Only state 1 carries device data. This bounded scan does not enumerate
other PCI segments or establish a connection to the boot framebuffer.

The service exposes the words privately to the freestanding Ny classifier.
Vesper Radeon distinguishes the reference board from variants, disabled memory
decode and virtual adapters. A missing or ambiguous observation leaves
ownership unresolved. All results preserve the current display path.
The first implementation links the classifier into the workspace service.
An independent, privileged driver process remains future work.

## Consequences

This is a private build contract. It adds no public rite, Dimension API,
driver grant, BAR mapping, DMA, connector programming or accelerator queue.
The Linux sysfs collector is a separate development tool. Its output never
enters a guest image.

A future handoff needs proof of the active output, a bounded mapping with
revocation, validated timings and a recovery path back to the inherited
mode. Require DMA isolation before allowing device-initiated memory access.
The proposed [HAG compute work](0179-bring-hag-onto-anomalous-as-a-governed-device-capability.md)
has a separate authority boundary.
