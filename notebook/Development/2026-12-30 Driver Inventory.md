# Driver inventory

## DMA and controller recovery on 2027-01-01

[ADR 0400](../../docs/adr/0400-fence-dma-ownership-through-ahci-recovery.md)
adds a separate q35 feature and `make dma-recovery-smoke`. The test uses a
second ICH9 on slot 5 with no drives. The receive engine runs against one
page. Release fails both while running and after a stop request with the
confirmation withheld. A second observation proves the stop and buffer
detachment before the scrub and ledger return. The control boots exercise
an occupied port, missing controller, missing PAT and missing host opt-in.
Only host models inject stuck or disappearing hardware.

The boot controller stays outside that grant. No AHCI commands or Virtio
queues have been qualified. A future command-engine proof must own command
lists, tables and data pages together, distinguish completion from a lost
outcome and demonstrate bounded recovery on a disposable device. Physical
DMA still requires a confinement and platform qualification decision.

## Handoff on 2026-12-31

The q35 boot diagnostic now checks these results independently of a
successful exit. See [0397](../../docs/adr/0397-probe-storage-and-virtio-without-activation.md)
and [0398](../../docs/adr/0398-read-hpet-capabilities-before-calibration.md).

| Area | Measured or tested | Remaining work |
| --- | --- | --- |
| Firmware and time | ACPI topology, APIC identity and route calculation. HPET capabilities and absence. Stopped-counter cutoff in host tests. | Live TSC calibration, interrupt handoff and fallback under load. |
| Device memory | Inherited PAT check, temporary supervisor-only UC page, bounded dword reads and high-half unmap. | Hardware alias and memory-type qualification, ownership beyond the bootstrap CPU. |
| AHCI | ICH9 BAR5 and six implemented ports. An empty CD-ROM drive has a link. A disposable disk changes only port 4. | Firmware ownership, fenced command memory, IDENTIFY, timeout and reset recovery before any sector proof. |
| Virtio | Entropy, balloon, block, network and console PCI structures. GPU identified and access declined on the display class. | Reset and feature negotiation, DMA ownership through completion or reset, real per-device I/O and Ny Vesper drivers. |
| Existing devices | PS/2 input and a separate fixed ATA PIO proof already exist. | xHCI, NVMe and RTC remain open on this branch. |

The earlier report passed with both attached Virtio devices failing capability
parsing. Its device list is unsuitable as an activation checklist. The new
smoke explicitly checks successful discoveries and the expected display
refusal. The live proof is diagnostic only. No DAK storage or timer grant is
available through it.

For the pinned Linux loader check below, supply the already reviewed
interpreter and libc through `ANOMALOUS_LINUX_LOADER_INTERPRETER` and
`ANOMALOUS_LINUX_LOADER_LIBC` when the installed files have changed.
The hashes in the loader fixture remain authoritative.

## Original audit on 2026-12-30

An audit of what Anomalous can actually drive, what is missing, and the order
the gaps have to be closed in. Taken on 2026-12-30 against
`port/gigarepo-canon-specs` at `b1f6bdc5`.

The finding that shapes everything below: **there is no driver framework.**
Every device path in the tree is a bounded, feature-private proof that was
built to close one gate and was explicitly scoped to establish no general
mechanism. A virtio driver is not one missing file; it is missing all five of
its prerequisites. See [ADR 0390](../../docs/adr/0390-enumerate-pci-devices-and-size-their-regions.md)
for the boundary that unblocks the rest.

## Devices at the original audit

| Device | Where | What it really is |
| --- | --- | --- |
| Boot disk | [`stage_1.S`](../../boot/threshold/x86_64/stage_1.S) | BIOS `int 13h` LBA reads. Real mode only; unavailable after long mode. |
| Framebuffer | [`stage_2.S`](../../boot/threshold/x86_64/stage_2.S), [`framebuffer.rs`](../../kernel/src/console/framebuffer.rs) | VBE mode `0x118` set at boot, inherited linear framebuffer. No mode setting after boot. |
| Serial | [`serial.rs`](../../kernel/src/console/serial.rs) | 16550 transmit for diagnostics. 81 lines. |
| Interrupts | [`interrupts.rs`](../../kernel/src/arch/x86_64/interrupts.rs) | 8259 PIC, 16 vectors. Only IRQ0 and IRQ1 unmasked; the slave is fully masked. |
| Timer | same file | 8254 PIT channel 0, divisor 11,932, about 100 Hz. |
| Keyboard and pointer | [`ps2_keyboard.rs`](../../kernel/src/input/ps2_keyboard.rs), [`ps2_pointer.rs`](../../kernel/src/arch/x86_64/ps2_pointer.rs) | A real i8042 driver with IRQ1/IRQ12 delivery and a polled path. The most complete driver in the tree. |
| Storage | [`native_storage_device.rs`](../../kernel/src/arch/x86_64/native_storage_device.rs) | Legacy ATA **PIO** on a hand-provisioned ISA channel at `0x170`, LBA28, a five-sector extent. [ADR 0063](../../docs/adr/0063-prove-native-durable-document-storage.md) scopes out AHCI, virtio, DMA, interrupt-driven I/O and general PCI by name. |
| PCI | [`display_pci.rs`](../../kernel/src/arch/x86_64/display_pci.rs) | A read-only scan of class 03 only, five dwords, no BARs, no configuration writes. 146 lines. |
| Display adapter identity | [`vesper/radeon`](https://github.com/exec-software/exec-anomalous-vesper-radeon) | A pure classifier over those five dwords. Grants no hardware access. |
| Display timing | [`vesper/edid`](https://github.com/exec-software/exec-anomalous-vesper-edid) | EDID preferred-timing parse. |

`familiar/` is an empty directory. No familiar has been built.

## Missing platform layer

Zero references across `kernel/`, `boot/` and `crates/`: ACPI, RSDP, MADT,
local APIC, IOAPIC, MSI, MSI-X, HPET, TSC, CMOS/RTC, IOMMU, VT-d, application
processor startup, DMA, firmware power or reset.

Five things must exist before any PCI device driver can be written:

1. **General PCI enumeration.** All classes, BAR sizing and decode, and
   capability-list traversal. virtio's entire configuration surface lives in
   PCI capabilities, so a driver without capability walking cannot find its
   own registers. `display_pci.rs` reads five fixed offsets of class 03 and
   deliberately exposes no BAR.
2. **Device-region mapping authority.** A way to hand a driver a BAR as a
   mapped, attributed, revocable region. Nothing in `address_space.rs` or
   `owned_mapping.rs` maps device memory, and nothing sets a cache policy
   suitable for MMIO.
3. **A physically addressed allocator with DMA authority.** Virtqueues are
   shared rings of guest-physical addresses. `kernel/src/memory/` has no
   allocator that returns a physical address a device may write to, and no
   rule for what a device is permitted to reach.
4. **Interrupt routing past sixteen lines.** IOAPIC or MSI-X. On the PIC with
   the slave masked, a PCI interrupt cannot be received at all.
5. **A device-capability model.** [ADR 0179](../../docs/adr/0179-bring-hag-onto-anomalous-as-a-governed-device-capability.md)
   proposes governed device authority for HAG but is unbuilt.
   `native_storage_device::device` is today a single hardcoded global claim
   with no release, reset or re-acquire.

## Missing drivers, in dependency order

**Tier 0 — platform.** Each is a kernel privilege boundary, so each stays in
this repository and needs an ADR. Reserved numbers are listed under
*Sequenced work* below.

ACPI table discovery · local APIC and IOAPIC · HPET and TSC timebase · MSI-X ·
PCI enumeration with BAR and capability service · DMA region authority

**Tier 1 — virtio.** The first family worth having, because QEMU and
VirtualBox are where this is tested.

`virtio-pci` transport core, then `virtio-blk`, `virtio-net`, `virtio-input`,
`virtio-gpu`, `virtio-console`, `virtio-rng`, `virtio-balloon`

**Tier 2 — physical hardware.**

AHCI · NVMe · xHCI with USB HID and mass storage · e1000e and a Realtek NIC ·
Intel HDA · GPU scanout and mode setting, which the Radeon probe stops well
short of · PS/2 translation for USB-only machines

**Tier 3 — laptop and desktop viability.**

GPT partition tables · a boot filesystem reader · battery and AC · thermal ·
backlight · suspend and resume · touchpad gestures

Nothing in Tier 2 or Tier 3 has a spec, an ADR or a notebook entry. These are
genuinely unwritten rather than pending.

## Decisions taken

- Tier 0 is kernel work and stays in this repository, in Rust, under the
  ADR 0003 and ADR 0045 carve-out for privileged code. Each boundary gets its
  own ADR.
- Every Tier 1 through Tier 3 driver is an independent
  `exec-anomalous-vesper-<project>` repository on the Execute Starter Kit,
  pinned at `vesper/<project>`, written in **Ny**, with symbols under
  `exec_anomalous_vesper_<project>_*`. A driver vessel is a *familiar*.
- The virtio transport is a kernel-side bus service that owns configuration
  space and hands drivers mapped BARs plus a virtqueue allocator. Drivers do
  not touch configuration space themselves. This is the only arrangement that
  survives the later IOMMU work.
- virtio comes **after** the Tier 0 platform layer, not before. A virtio-blk
  driver can be brought up on the PIC with polling and no MSI, but that path
  is throwaway and is the same shape as the ATA proof that already exists.
  Build the real thing once.

## ADR numbers

The maximum ADR number across all 153 local branches is **0384**
(`codex/darwin-boot-evidence`). Earlier guidance to start at 0260 is stale.
This series begins at 0390 to leave headroom. Reserved:

| Number | Subject | State |
| --- | --- | --- |
| 0390 | Enumerate PCI devices and size their regions | **Accepted for QEMU q35** |
| 0391 | Discover platform topology from ACPI | **Accepted for QEMU q35** |
| 0392 | Route interrupts through the local APIC and IOAPIC | **Accepted — enable step implemented, not yet booted** |
| 0393 | Establish a monotonic platform timebase | **Accepted — mechanism implemented, not yet booted** |
| 0394 | Admit device-initiated memory access | **Accepted** |
| 0395 | Adopt virtio as the first device transport family | **Accepted** |

Claim a reserved number by writing the record. Re-check the branch maximum
before adding a number past 0395; several unpushed branches carry high numbers.

## Sequenced work

1. **PCI enumeration.** ADR 0390. Landed at `6d23e4dd` as
   [`pci.rs`](../../kernel/src/arch/x86_64/pci.rs), with 21 host fixtures. It
   leaves the existing display probe's contract untouched; folding
   `display_pci.rs` into it is deliberately deferred. Accepted for QEMU q35:
   `make platform-probe-smoke` measured 8 functions, the ICH9 ABAR sized at
   `0xfeb02000`, virtio's vendor-specific capability at offset `0x84`, and the
   VGA adapter declined with the framebuffer untouched. No physical machine
   has run it.
2. **ACPI discovery.** ADR 0391. Landed as
   [`acpi.rs`](../../kernel/src/arch/x86_64/acpi.rs) with 23 host fixtures:
   RSDP search, root walk, MADT and MCFG. Accepted for QEMU q35: local APIC
   `0xfee00000`, one IOAPIC at `0xfec00000`, the timer resolving to interrupt
   2, one MCFG allocation at `0xb0000000`, and the enabled-processor count
   confirmed against `-smp 2`. QEMU gives a revision-0 anchor, so the XSDT and
   extended-checksum paths have host fixtures only. MCFG is what gives enumeration
   memory-mapped configuration access instead of the `0xcf8` port pair, which
   cannot be shared; switching ADR 0390 over to it is a change to that record,
   not this one.
3. **APIC and IOAPIC.** ADR 0392. Needed before any PCI interrupt can land.
   Retires the PIC to a masked fallback. The register logic, its read-only
   report, and the enable step — `apic::apply_routing` writing the computed
   redirection entries and masking the PIC — are written and qualified against
   QEMU q35 with 18 host fixtures. The enable step compiles for
   `x86_64-unknown-none` and is gated behind `feature = "apic_routing"`; it
   has not been carried through the boot path or run on real firmware. Landed
   as [`apic.rs`](../../kernel/src/arch/x86_64/apic.rs) with 3 additional fixtures
   for `write_redirection_entry`. See ADR 0392 for the limits.
4. **Timebase.** ADR 0393. HPET for calibration, TSC deadline for scheduling.
   Landed as [`clock.rs`](../../kernel/src/arch/x86_64/clock.rs) with 9 host
   fixtures: HPET frequency derivation, TSC frequency plausibility bounds, tick
   period computation, the calibration ratio, and the `timebase` enum states.
   The module compiles for `x86_64-unknown-none` and is gated behind the
   `timebase` feature (which depends on `platform_probe`). The boot-path
   consumer that calls `clock::apply()` from `initialize_external_interrupts`
   has not yet been wired in; the probe and calibration are ready for that
   integration. See ADR 0393 for the limits.
5. **DMA authority.** ADR 0394. Landed as
   [`dma.rs`](../../kernel/src/arch/x86_64/dma.rs) with 6 host fixtures: window
   geometry, overflow rejection, zero-length rejection, extent validation,
   and error stability. The `dma_allocator` wraps `frame_allocator` and bounds
   allocations to a `dma_window`; the `dma_grant` pairs guest-physical and
   kernel-virtual addresses and derefs to `[u8]` for direct content writes.
   Gated behind `platform_probe`; `make platform-probe-smoke` confirms the
   module links and the normal image excludes it (`make normal-exclusion`).
6. **virtio transport.** ADR 0395. Landed as
   [`virtio.rs`](../../kernel/src/arch/x86_64/virtio.rs) with 7 host fixtures:
   capability parsing (packed fields, non-virtio rejection, short input),
   `virtqueue_size` layout calculations (power-of-two counts, zero rejection),
   alignment computation, and non-virtio vendor rejection. The transport
   provides PCI capability walking, a `virtqueue_allocator` backed by the DMA
   allocator, and a `virtio_device` handle that isolates drivers from PCI
   configuration and physical allocation. The first `exec-anomalous-vesper-virtio`
   repository is ready to be created from the canon template once the kernel
   transport is wired into the boot path.

## The platform report

Both records needed a boot-path consumer and neither had one, which is what
left them unqualified. `arch::x86_64::platform_probe`, behind the
`platform_probe` feature, is that consumer: it runs ACPI discovery and PCI
enumeration once after interrupts are up and writes what they found as
structured events. It enables nothing and retains nothing.

`make platform-probe-smoke` builds that image and checks the transcript
against pinned values, so a parser regression shows up as a wrong number
rather than a missing line. It is feature-gated because PCI sizing writes
configuration state, which the normal image must never do, and
`make normal-exclusion` continues to prove the normal image carries none of it.

This is the pattern for the rest of the series: a mechanism with host
fixtures, then a read-only report that exercises it against real firmware,
before anything programs the hardware it describes.

## Repositories

Nothing in Tier 0 needs a new repository. ACPI, the APIC, the timebase, DMA
authority and PCI enumeration are all kernel privilege boundaries, so by the
rule in `AGENTS.md` they stay in this repository, in Rust, under the ADR 0003
and ADR 0045 carve-out. Creating `exec-anomalous-vesper-*` repositories now
would leave empty projects in the organization for work that cannot begin
until the platform layer exists.

The first repository this effort needs is **`exec-anomalous-vesper-virtio`**,
for the transport core at ADR 0395. Create it from the canon template with the
Execute Starter Kit, pin it at `vesper/virtio`, and give it a Djinn manifest
naming the project `virtio` and a NIL project of the same name, matching what
`vesper/radeon` does. `gh` on this machine is authenticated as `bytetroll`
with `repo` scope, so creation is unblocked when the work reaches that point.
Per-device drivers, `exec-anomalous-vesper-virtio-blk` and its siblings, are
separate repositories again, each independently versioned.

## Handoff

Picking this up mid-stream:

- **State at the cutoff.** ADR 0390 is written and implemented. `make check`
  does not pass on this host for a reason that predates this work and is
  unrelated to it: `cargo xtask build-linux-loader-entry` pins the sha256 of
  the host's ELF interpreter, the host glibc has since been upgraded, and the
  reviewed `c20a2dc8...` build exists nowhere on disk. `/usr/bin/true` still
  matches its pin; only the interpreter drifted. `ANOMALOUS_LINUX_LOADER_PROGRAM`
  and `ANOMALOUS_LINUX_LOADER_INTERPRETER` override the paths, but no retained
  copy of the reviewed bytes was found to point them at. Re-pinning accepts an
  unreviewed input, which is what that gate exists to prevent, so it was left
  for Nathan to decide. Every `make check` step before that target passed.

- Read [ADR 0390](../../docs/adr/0390-enumerate-pci-devices-and-size-their-regions.md)
  first. It defines the enumeration contract and the grant boundary; the code
  follows it rather than the other way round.
- The working tree carries two unrelated modified files under
  `oculus/src/oculus/lattice/`. They are prior session work, not part of this
  effort. Leave them.
- `cargo build --workspace` does not build the freestanding vessels and its
  failure is not a defect. `kernel` sets `[lib] test = false`, so a check is
  not coverage: run `cargo test -p kernel --lib` to compile the `#[cfg(test)]`
  modules. Both traps are described at length in `AGENTS.md`.
- Run the full validation list in `AGENTS.md` before handing off. `make check`
  and `make smoke` alone are not sufficient.
- Keep each ADR's scope honest. The existing device records are valuable
  precisely because they state what they do *not* establish. A record that
  claims a general mechanism it has not measured fails the project's standard
  for compatibility and performance claims.

### ADR 0391, ACPI discovery — done, as described below

Implemented on 2026-12-30. The notes below were written before the work and
held up, with one correction marked in place. Kept because they explain why
the parser is shaped the way it is.

- Find the RSDP. Under the legacy BIOS path Threshold uses, that means the
  EBDA pointer at physical `0x40e` and then the `0xe0000`-`0xfffff` window, on
  a 16-byte stride, matching `"RSD PTR "`. Validate the revision-one checksum
  over the first 20 bytes and, for revision two or more, the extended checksum
  over the whole structure. Threshold passes no pointer today; whether it
  should is part of the record, and is the cleaner answer.
- Walk the XSDT, falling back to the RSDT only below revision two. Validate
  every table's checksum before trusting a single field in it.
- Take only MADT and MCFG in this record. MADT gives the boot processor's APIC
  identity, the IOAPIC bases and the interrupt source overrides that ADR 0392
  needs. MCFG gives memory-mapped configuration access, the real fix for the
  `0xcf8` selector exclusivity that both `display_pci.rs` and the new
  enumerator work around; ADR 0231 flagged that constraint and ADR 0390
  inherits it.
- Keep the same shape as `pci.rs`: pure logic over an injected reader so the
  parser runs entirely in host fixtures, with the physical-memory accessor
  behind `#[cfg(not(test))]`. Every length and bound comes from the table and
  is checked against the mapped window; a table claiming a length past its
  window fails closed rather than reading beyond it. Fixtures should include a
  truncated table, a bad checksum, a zero-length entry and a loop in the entry
  list, because firmware input is not trustworthy.
- **No physical-memory window was needed, contrary to what this section first
  said.** Threshold's bootstrap page tables identity-map every address strictly
  below 4 GiB (`boot/threshold/x86_64/stage_2.S`, line 526), and the kernel
  already reads physical memory that way: the VGA text cells at `0xb8000` and
  the inherited framebuffer are both plain raw pointers in
  `console/framebuffer.rs`. Discovery runs on those tables, on the boot
  processor, before another mapping is installed, so the window is 4 GiB and
  the only requirement is to refuse anything outside it. `physical_access.rs`
  is a feature-gated aperture for allocator-owned RAM and is the wrong tool
  here. Anything that must read firmware memory above 4 GiB, or after the
  kernel installs its own tables, does need a window — but ADR 0391 did not.
