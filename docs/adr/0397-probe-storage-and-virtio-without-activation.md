# 0397 Probe storage and Virtio without activation

## Status

Proposed for the kernel diagnostic on QEMU q35. This narrows the live scope
of [0395](0395-virtio-as-first-device-transport.md) and supersedes the PAT
initialization in [0396](0396-device-region-mapping-authority.md).

## Problem

The earlier smoke test checked a PCI capability offset. It passed even when
both Virtio functions failed parsing. The probe also attempted to start queues
without a reset, feature agreement or a durable owner for DMA grants. A
successful boot could establish neither transport readiness nor safe shutdown.
Before issuing storage commands we need reliable evidence of which controller
and links firmware has made available.

## Decision

Keep discovery in the privileged, feature-only platform report. No new
application authority, storage ABI or DAK binding is introduced. A future
driver belongs in a separately versioned Ny Vesper package. The private
[ATA PIO proof](../../specs/system/native-storage-device.md) remains separate.

* Read PCI dwords only under the enumerator's existing selector claim.
  Match vendor 1af4 and the transitional or modern device ID, then check
  vendor-specific capability 09 and its embedded configuration type.
  Common, notification and ISR structures must fit the measured BARs.
  A legacy-only device has no fallback. A display BAR whose size the
  enumerator declines remains unavailable, even for an identified GPU.
* Inspect the inherited x86 page attribute table after checking CPUID.
  IA32_PAT is MSR 0x277. The earlier write used 0x274. Never reprogram
  cache types on a running bootstrap address space. Require entry 0 to be
  write-back and the 4 KiB register leaf to select uncacheable entry 3.
  Refuse an unavailable or mismatched policy before allocating tables.
* Check the complete mapping extent and preflight every leaf under the
  allocator borrow. A huge parent, user table or occupied slot prevents
  publication. Lend a bounded aligned dword reader for one supervisor-only,
  read-only, non-executable page. Consume the mapping on both success and
  refusal. The high-half leaf is cleared and the bootstrap CR3 reloaded.
* Admit only the ICH9 AHCI function 8086:2922 at 00:1f.2, type zero, class
  01/06/01. Require enabled memory decode and a restored non-prefetchable
  32-bit BAR5, measured as one aligned page in the q35 test aperture
  [0xfeb00000, 0xfec00000). Never enable decoding or claim firmware ownership.
* Check controller mode, reset and optional handoff state. Validate the count
  of set PI bits against CAP.NP + 1 and the highest status offset against the
  BAR before reading ports. Read only implemented PxSSTS registers. DET 3
  sets the linked bit, DET 0 sets the empty bit. Other states set neither.
  Discard a sample if the control word or implemented mask changes.

The protocol references are the [Virtio 1.2 PCI transport, sections 4.1 and 5](https://docs.oasis-open.org/virtio/virtio/v1.2/virtio-v1.2.html),
[Intel AHCI 1.3.1, sections 3.1 and 3.3](https://www.intel.com/content/dam/www/public/us/en/documents/technical-specifications/serial-ata-ahci-spec-rev1-3-1.pdf)
and the [Intel architecture manuals on PAT and memory types](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html).

## Consequences

The mapping consumes intermediate table frames for the lifetime of this
diagnostic image. The event field `unmapped` refers only to the temporary
high-half mapping. Threshold's original low 4 GiB identity map remains.
Physical machines need separate resource ownership, memory-type and alias
qualification. The fixture assumes q35 with 256 MiB of RAM and one executing
bootstrap processor. PCI sizing still temporarily changes configuration
registers under ADR 0390. The diagnostic issues no storage commands, starts
no queue and makes no change to bus mastering. A linked port may be an
empty optical drive. No medium, filesystem or read/write path is implied.

## Verification

Run `cargo test -p kernel --lib`, repeat with `--features platform_probe`,
then run `make platform-probe-smoke` and `make normal-exclusion`.

The first two boots must identify entropy and balloon, with zero discovery
failures. All six AHCI ports are implemented. Links on 0 and 2 give mask 5.
Adding a null-backed disk on 4 must change that mask to 21 and the empty
mask from 58 to 42. A third boot changes the PCI layout and must find
modern block, network and console, with exactly one refusal for the display
function. A fourth boot hides PAT and requires both temporary mappings to
be refused while Virtio metadata still succeeds. A fifth exposes only legacy
Virtio interfaces. Both functions must be identified and declined for missing
modern capabilities while SATA discovery still works. No network backend or host storage device is needed. Each boot
requires a completed report and a successful kernel exit.
