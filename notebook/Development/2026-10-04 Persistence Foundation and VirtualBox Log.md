# Persistence foundation and VirtualBox — 2026-10-04

## Scope

Continue after ELF replacement checkpoint `79c3b41`. The user selected
VirtualBox for interactive testing while retaining QEMU for development, and
asked that OOM prevention and frequent commits/pushes continue.

The storage audit found no runtime block-device path. Threshold's BIOS reads
are confined to boot. Proposed [ADR 0060](../../docs/adr/0060-model-bounded-durable-document-recovery.md)
therefore starts the persistence slice with executable userspace recovery
policy over an explicit sector adapter. The current native/ELF clients remain
RAM-only. Native device access and a real cold-VM persistence proof are still
required before claiming guest filesystem durability.

The new safe `no_std` module grants one writer an exclusive five-sector
adapter. Formatting requires an all-zero disposable extent; recovery never
formats. Two canonical body/commit pairs retain exact bytes, content version,
mount epoch and sequence. A save publishes its candidate RAM state only after
body/flush/commit/flush. Unknown I/O quarantines the store. Mount commits a new
epoch before exposing handles, so old wire identities cannot survive a service
restart. CRC32C detects accidental corruption under the documented model; it
is neither authentication nor protection against rollback.

## VirtualBox host findings

VirtualBox `7.2.6_Ubuntur172322` is installed on kernel `7.0.0-34-generic`.
The earlier inference that root-only `/dev/vboxdrv` prevented startup was
incorrect. The installed udev rule deliberately makes that node root-only,
`/dev/vboxdrvu` is accessible, and the packaged launchers mediate driver access.
Actual startup succeeded without modifying permissions or using sudo. Old
frozen evidence remains unchanged; these actual probes supersede that readiness
inference. No QEMU VM was running during the VirtualBox probes.

`scripts/virtualbox-proof.py` creates a private `VBOX_USER_HOME`, UUID, copied
boot disk and VM config for each new output directory. It records command
results and process cgroups, uses bounded logs/waits, captures a PNG, and
confirms poweroff in cleanup. Existing user registrations and disks are never
adopted. A matching event triggers capture only; the receipt does not call that
semantic proof acceptance. Twelve mocked tests cover ownership, bounds, startup
and termination cleanup, final transcript truncation and error propagation.

Actual 512-MiB, one-CPU runs:

- Normal image reached `boot.ready`, the interrupt-backed shell and its prompt;
  the captured 1024×768 shell rendered correctly on visual inspection.
- Workspace image reached `workspace_service.ready` and frame sequence 1 with
  768 rows; its 1024×768 desktop capture rendered correctly on visual inspection.
- Native replacement image stopped at the preserved CPU admission guard with
  `application_cpu_amd_error_pointers`, before application execution. This is a
  failed application proof, not a pass or a graphics failure.

The guest advertises CPUID `0x80000008.EBX=0x24001000`, while the host reports
`0x791ef257`. Required bit 2 (`XSaveErPtr`) is absent in the guest. Official
[VirtualBox 7.2.6 source](https://github.com/VirtualBox/virtualbox/blob/v7.2.6/src/VBox/VMM/VMMR3/target-x86/CPUMR3CpuId-x86.cpp#L2374)
explicitly masks it out. Overrides/profile values are loaded before this
sanitizer, so selecting a host profile does not restore it. Upstream
[033c7fa9](https://github.com/VirtualBox/virtualbox/commit/033c7fa9bdfaf6b586642a1ca3d3c86c4a8154a9)
added passthrough; later
[c51dc79b](https://github.com/VirtualBox/virtualbox/commit/c51dc79b00f36b2fe289bc64c4d6dae30dd885ff)
commented it out while expanding other flags. A regression is plausible, but
the removal's intent was not established. No CPU spoof, forced capability or
kernel admission change was made. An upstream correction still needs exact
floating-point save/restore qualification before native/ELF acceptance here.

The runner's fresh service and VM processes were observed in the bounded
systemd cgroup. All tested VMs were confirmed powered off. The existing
`Anomalous Dev [Threshold]` registration was not used for these isolated probes.

## Validation in progress

Local receipts are under
`/home/nathan/Documents/Codex/2026-10-03/let/work/persistence-foundation/`.
Builds use two Cargo jobs and one test thread. Heavy commands and VMs are
serialized under `MemoryHigh=4G`, `MemoryMax=6G`, `MemorySwapMax=512M`; monitoring
aborts on a new host/scope OOM or less than 4 GiB available host memory.

The first focused compile found a test-only Rust tuple-struct shadowing error;
renaming the test observer fixed it. The first Clippy run found a test-only
explicit drop of a non-Drop value; a lexical scope now ends that borrow. Both
failed attempts are retained in the receipts. Production recovery semantics
were unchanged by these corrections.

The final qualification results and committed checkpoint are recorded below
after the full required regression run.

## Next native integration

Define a separately granted disposable data device and bounded read/write/flush
mechanism. Keep on-disk policy in userspace. Authorize the current task and
extent before any I/O, preflight complete copies, and quarantine uncertain
commands. Current IF-clear gates cannot use PIT ticks as a polling deadline.
The later proof must destroy both service and editor, then cold-boot a fresh VM
against the same retained data medium. VirtualBox's correct data LUN must have
`IgnoreFlush=0`; QEMU must preserve flush semantics and report I/O errors.
This remains separate from physical host-power-loss guarantees and a general
filesystem or full Antimatter/Electron port.
