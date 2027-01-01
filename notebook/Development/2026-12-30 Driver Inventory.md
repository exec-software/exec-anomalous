# Driver inventory

## QEMU q35 diagnostics on 2027-01-01

The following boot targets passed on the emulated x86-64 platform. Each
target builds a separate image. The DMA, routing, calibration and RTC
operations also require an exact host permit. Omitting the permit must
produce a refusal. These checks run on the bootstrap processor and grant
no application control over a device.

### PCIe discovery

`make platform-probe-smoke` passed five configurations. The kernel
[checks ECAM](../../docs/adr/0402-read-pcie-resources-without-resizing.md)
against ACPI MCFG, the q35 host bridge and its enabled PCIEXBAR. Two
matching reads must agree with the conventional PCI scan. The E1000e
reported two extended capability headers and five MSI-X vectors. The
probe checks both the table and pending bit array against measured BARs.
It refuses an unmeasured display table and declines ECAM when PAT is
absent. It never programs vectors. Resizable BAR decoding and malformed
capabilities have host tests. None of these boots exposed a Resizable BAR
or exercised a resize.

### Boot framebuffer and display memory

`make threshold-aperture-smoke` builds a normal image and compares
[Threshold's framebuffer](../../docs/adr/0410-verify-the-inherited-display-aperture.md)
with the display memory independently assigned by QEMU. The 2,359,296-byte
span, including row padding, fit the 16 MiB BAR0 at the same base. A second
display with separate assignments made the association ambiguous.
A matching allocation alone cannot identify which engine drives scanout.

The [kernel placement check](../../docs/adr/0411-exclude-system-memory-before-framebuffer-output.md)
also runs before failure diagnostics. In a third boot a disposable loader
described ordinary RAM as the framebuffer. The kernel refused the handoff
and attempted the VGA text diagnostic. All 2,359,296 bytes of the selected
RAM were unchanged at the end of the test.

The 8060S host reported a 64 GiB BAR0 with all 64 GiB visible. A positive,
naturally aligned base for that assignment is above Threshold's current
4 GiB identity map. A physical handoff needs a verified firmware alias or
a wider mapping and independent output association. Resizing BAR0 cannot
establish that relationship. Do not size or relocate the inherited display.

### Radeon BAR0

The [kernel owner proof](../../docs/adr/0406-hold-radeon-apertures-through-recovery.md)
links the scalar Vesper Ny transaction to a PCI reservation ledger.
`make radeon-owner-smoke` uses a simulated 8060S and bridge on q35.
The configuration, device guards and acknowledgements come from a fixture.
The seven transaction cases cover one commit, four restorations and
two lost seals. Three [register-level cases](../../docs/adr/0407-check-each-radeon-configuration-effect.md)
check relocation, recovery after a lost size acknowledgement, and
quarantine after a missing completion fence. A held claim keeps both
extents unavailable until a matching receipt and fresh readback. Physical resizing still needs
the hardware owner, device isolation and an independent recovery display.
The ordinary desktop uses the boot framebuffer.

The [Dimension hardware API](https://github.com/exec-software/exec-anomalous-dimension/blob/4e4f1f56881f8abff12e62c84708e8bc10c51041/code/anomalous.hardware/readme.md)
uses six independently approved readings. A host can supply a frozen
display identity, BAR0 aperture, PCIe summary, TSC frequency, AHCI port
summary or DMA diagnostic outcome. The application receives a checked
summary without bus addresses or hardware control. The API does not
open a guest device or stream live measurements. A simulated owner
verification event is never evidence about a physical GPU.

### AHCI and DMA

`make dma-recovery-smoke` passed nine boots on q35. The onboard boot
controller stays outside the grant. Only the second ICH9 at `00:05.0`
is eligible.

- [Five receive-engine cases](../../docs/adr/0400-fence-dma-ownership-through-ahci-recovery.md)
  cover an empty port, an occupied port, a missing controller, missing
  PAT and missing permission. On the empty port, a withheld stop
  confirmation blocks release. A later stop observation permits detachment,
  verified scrubbing and return of the frame.
- [Four command cases](../../docs/adr/0401-verify-one-ahci-sector-on-a-disposable-disk.md)
  use a private 2 MiB disposable disk on port zero. The kernel issues
  IDENTIFY DEVICE before READ DMA EXT and verifies all 512 bytes of LBA 7.
  An unexpected serial stops the sequence before the read. A changed final
  byte fails verification. Withholding the read result produces
  `outcome_unknown` and keeps the page bound until VM exit. There is no
  retry, payload access or release on that path.

The success path checks command completion before stopping the engines,
restores both buffer addresses, scrubs the page and verifies frame
accounting. No disk write is issued. Stuck or disappearing devices have
host models only. General storage still needs reset recovery, device
confinement and hardware qualification.

### Interrupt delivery and time

| Check | Observed on q35 | Limit |
| --- | --- | --- |
| [I/O APIC](../../docs/adr/0403-verify-the-pit-route-before-retiring-the-pic.md) · `make apic-routing-smoke` | Version 32, 24 pins. At least eight PIT interrupts on pin 2, vector 37, then at least three after PIC restoration. Missing PAT and missing permission both refused. | Timer only. No keyboard transfer, persistent route, secondary CPU delivery or MSI-X programming. |
| [TSC calibration](../../docs/adr/0404-measure-tsc-against-an-idle-q35-hpet.md) · `make timebase-smoke` | Three samples against the 100 MHz HPET, verified counter restoration and unmapping. Missing permission, HPET, PAT or TSC each refused. | The measured rate applies to that boot. PIT delivery continues, with no TSC deadline programming. |
| [RTC](../../docs/adr/0405-read-a-stable-q35-rtc-without-changing-time.md) · `make rtc-smoke` | Verified 29 February 2024, 1 March 2100 and refusal without permission. The FADT names century index `0x32`. | No system clock update or time zone inference. BCD and binary decoding in 12- and 24-hour modes have host tests. |

After permit lookup, independent QEMU traces showed 28 RTC data reads
in each permitted boot, no data writes and no status C selections. Every
selector write requested NMI masking, ending with Threshold's `0xff`.
QEMU cannot report the mask state. Without a permit, the diagnostic
made no RTC accesses.

Ordinary boots keep the PIT and PIC. The private ATA PIO document fixture
is unchanged. Virtio queue ownership and reset, IOMMU confinement, general
block I/O, xHCI and NVMe remain outside this evidence.

## Historical handoff on 2026-12-31

The remaining work in this snapshot predates the q35 tests above. The
discovery smoke checks these results independently of a successful exit. See [0397](../../docs/adr/0397-probe-storage-and-virtio-without-activation.md)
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

The audit and implementation notes below preserve the starting point.
Use the January diagnostics above for current coverage, including the
corrections to interrupt delivery, clock calibration and DMA ownership.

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

## Platform gaps at the original audit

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

## Driver priorities at the original audit

**Tier 0 — platform.** Each is a kernel privilege boundary, so each stays in
this repository and needs an ADR. See *Status of the initial decisions*.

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

The original audit found no records for Tier 2 or Tier 3. ADRs 0397, 0400
and 0401 now cover the AHCI diagnostics.

## Driver design at the original audit

- Tier 0 is kernel work and stays in this repository, in Rust, under the
  ADR 0003 and ADR 0045 carve-out for privileged code. Each boundary gets its
  own ADR.
- Every Tier 1 through Tier 3 driver is an independent
  `exec-anomalous-vesper-<project>` repository on the Execute Starter Kit,
  pinned at `vesper/<project>`, written in **Ny**, with symbols under
  `exec_anomalous_vesper_<project>_*`. A driver vessel is a *familiar*.
- The proposed Virtio bus service would keep configuration space under
  kernel ownership and supply mapped BARs and queue memory to drivers.
  ADR 0397 limits the current implementation to discovery.
- virtio comes **after** the Tier 0 platform layer, not before. A virtio-blk
  driver can be brought up on the PIC with polling and no MSI, but that path
  is throwaway and is the same shape as the ATA proof that already exists.
  Build the real thing once.

## Status of the initial decisions

| Number | Subject | Scope after the q35 checks |
| --- | --- | --- |
| 0390 | Enumerate PCI devices and size their regions | Accepted for QEMU q35. ADR 0402 adds ECAM checks. |
| 0391 | Discover platform topology from ACPI | Accepted for QEMU q35. |
| 0392 | Program APIC routing | Superseded by ADR 0403. Only the PIT transfer and return have boot evidence. |
| 0393 | Establish a monotonic platform timebase | Proposed. ADR 0404 measures the TSC. Deadline delivery remains open. |
| 0394 | Admit device-initiated memory access | Proposed. ADRs 0400 and 0401 describe the implemented page ownership rules. |
| 0395 | Adopt Virtio as the first device transport family | Proposed. ADR 0397 covers discovery only. |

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
   extended-checksum paths have host fixtures only. ADR 0402 uses MCFG to
   cross-check a subset of functions through ECAM. Conventional discovery
   still requires exclusive access to the `0xcf8` selector.
3. **APIC and I/O APIC.** The initial implementation confused the
   register selector with the controller ID. ADR 0403 replaces that model
   with indirect identity reads, a checked pin count and proof of delivery.
4. **Timebase.** ADR 0398 corrects the source of the HPET period. ADR 0404
   extends the read-only probe with a temporary calibration in its own
   image. The two ADR 0393 proposals remain separate from clock selection.
5. **DMA authority.** The [frame ledger](../../kernel/src/arch/x86_64/dma.rs)
   blocks CPU access and release while a device owns the grant. The grant
   exposes no mutable slice. Hardware confinement is still open.
6. **Virtio transport.** [Discovery](../../kernel/src/arch/x86_64/virtio.rs)
   checks PCI capabilities. Queue activation requires a driver owner,
   feature negotiation and acknowledged reset before DMA memory can be
   returned.

## The platform report

`arch::x86_64::platform_probe` reports structured events while external
interrupts are disabled on the bootstrap processor. PCI sizing temporarily
writes configuration registers on eligible non-display functions. The
discovery image leaves device queues inactive and the PIC in service.
`make platform-probe-smoke` checks the observed values and refusals in each
fixture. `make normal-exclusion` checks that the ordinary image excludes
diagnostic code.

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

## Historical handoff at the original audit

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
