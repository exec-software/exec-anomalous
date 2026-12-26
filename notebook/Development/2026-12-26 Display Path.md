# Display path, 2026-12-26

## What Settings can report today

Oculus presents the [Uniscreen](../../docs/adr/0185-compose-the-uniscreen-from-desks.md)
in one nested SDL window. In `exec-nil-framework-display`,
`native/src/linux_provider.c` exposes one output at index zero. “Output 1”
names that slot. Its pixel dimensions describe the window. The nested
provider also reports a scale and the current display mode’s integer Hz
converted to millihertz. Oculus reads the rate on open, output change and
resume. Zero means unknown. The interface supplies no connector name,
monitor model, GPU identity, available modes or mode-setting operation.

## A route to AMD display support

1. Keep the [kernel-owned framebuffer](../../docs/adr/0024-prove-bounded-user-space-display-presentation.md)
   as a recovery path. First test a read-only output inventory against
   fixtures for missing or malformed display data, disconnect and resume.
   Distinguish the adapter, connector, supported modes and current scanout
   from the dimensions of a hosted window.
2. Qualify one documented AMD adapter and connector on dedicated test
   hardware. Before enabling writes, establish device ownership, bounded
   register access, DMA isolation, interrupt delivery and completion
   timeouts. Exercise a single scanout buffer and reversible mode change
   with an independent recovery console. Verify rollback on disconnect,
   timeout and failed resume before offering mode changes in Settings.
3. Qualify acceleration separately. The framework’s Linux KMS provider
   requires a guest `virtio_gpu` device. The `exec-hag` README records
   Linux AMDGPU compute tests on device `0x1586` (GC 11.5.1). Neither
   demonstrates native AMD scanout.
   [ADR 0045](../../docs/adr/0045-select-native-antimatter-ny-and-hag-direction.md)
   scopes HAG to compute. [ADR 0179](../../docs/adr/0179-bring-hag-onto-anomalous-as-a-governed-device-capability.md)
   proposes the device authority and isolation work.

This is a planning note. No physical device was probed or reconfigured.
