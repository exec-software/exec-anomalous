# Threshold boot architecture

Threshold is the Anomalous-owned boot loader. It exists as a narrow set of
firmware frontends around a versioned handoff contract, not as a general-purpose
boot menu or foreign operating-system loader.

## Milestone 0 BIOS path

The x86-64 BIOS path has eight steps.

1. Firmware loads stage_1 at physical address 0x7c00.
2. The 512-byte stage validates BIOS LBA extensions, reads the fixed manifest
   from LBA 1, validates its version and integrity hash, then loads and validates
   only stage_2 at physical address 0x10000.
3. Stage_2 independently validates the manifest and CPU features. It gathers
   the E820 memory map through the terminating `EBX=0` result. Firmware
   carry, a bad signature, a result shorter than 20 bytes or a continuation
   beyond 64 records stops boot with a visible error. Before probing A20,
   it checks every frame of the kernel destination, including BSS, against
   this map.
4. Stage_2 enables A20 and checks that conventional memory covers the transfer
   buffer. It reads the kernel through that buffer into its linked address at
   1 MiB. The complete destination must match the manifest checksum before
   graphics setup or kernel entry.
5. Stage_2 queries VBE controller information, requires VBE 2.0 or newer
   and requests mode 0x118 with a linear framebuffer. VBE 2.x uses the legacy
   pitch and RGB fields. VBE 3.x or newer uses the linear-framebuffer fields.
   Threshold requires the supported, graphics and linear-framebuffer mode
   attributes, then validates bit depth, pitch, geometry, byte extent, channel
   bounds and pairwise separation, four-GiB bounds and separation from low and
   linked kernel memory before activating graphics or publishing the
   framebuffer flag. VGA text remains the fallback. After the last firmware
   call it checks A20 again, enters 32-bit protected mode and zeroes the
   stage_2 and kernel BSS ranges.
6. It builds 2 MiB page mappings for the first four GiB, enables PAE and long
   mode, and calls the entry address declared by the manifest.
7. It passes a pointer to boot_omen in the first System V argument register. The
   Rust kernel validates the version-2 completeness attestation, copies the
   bounded descriptor table, and rejects malformed ranges before treating the
   map as allocation authority.
8. The kernel emits `boot.ready`; normal images then enter the bounded bootstrap
   command environment, while test-only smoke images report success through the
   QEMU debug-exit device before any interactive loop.

Before validating addresses referenced by the omen, the Rust kernel replaces
the loader descriptor state with its own GDT and TSS and installs a 32-vector
diagnostic exception IDT. Double fault and NMI have dedicated interrupt stacks.
NMI remains masked. Ordinary interrupts remain disabled until the accepted
`legacy_pc` backend has installed its returning gates, initialized source state,
masked and configured its controllers, and established acknowledgement paths;
only then does the normal kernel arm PIT and, when healthy, keyboard IRQs.

## BIOS kernel transfer

The build requires a 512-byte stage_1 with signature 0x55aa, known linker
sections and identical linked and flattened file extents. The image builder
checks load addresses, sizes and entry points. The disk is padded to 16 MiB
for stable VM geometry.

| Resource | Bound |
| --- | --- |
| Stage_2 file | 127 sectors loaded at 0x10000 |
| Reusable kernel buffer | 32 KiB at 0x30000 through 0x37fff |
| Kernel file | 1 byte through 4 MiB |
| Kernel memory including BSS | File size through 64 MiB, starting at 0x100000 |
| Native manifest profiles | Up to 3 MiB with BSS, ending at or below 0x400000 |

The general file limit is independent of the size of the buffer and of
each kernel profile's mapping budget.
[ADR 0199](../../docs/adr/0199-stream-threshold-kernel.md) defines the BIOS limit.
[ADR 0200](../../docs/adr/0200-expand-native-kernel-residency.md) defines the
native launch limit. The first user page remains at 4 MiB.

Stage_2 checks the destination up to the next 4 KiB boundary. Each frame
needs a covering type-1 record with attributes exactly 1. An overlapping
enabled non-grant takes precedence. Disabled and empty records contribute
nothing. A wrapping enabled range fails the check. Repeated scans extend
the covered prefix through unordered adjacent grants. Failure to advance
means a frame is missing. The kernel repeats its own checks before using
the map for allocation.

Each extended BIOS read requests at most 64 sectors into the same buffer.
The loader checks carry, transfer count and A20. It masks interrupts and NMI,
loads its GDT and enters a 16-bit protected code segment with flat data
segments. It copies exactly the remaining file bytes up to the chunk length,
restores 64 KiB segment limits and returns to real mode for firmware calls.
The final protected copy also hashes the entire destination. NMI stays masked
during transitions and at kernel handoff. A failed transfer or checksum
stops in the text error path. The loader never executes a partially loaded
image.

`./djinn run -- threshold-stream-smoke` builds the normal disk, then boots temporary
copies with a self-checking payload in QEMU. The test checks content across
transfers, partial final sectors, zero-fill, the byte after the declared
extent, the maximum file size and explicit firmware errors.

## Threshold manifest version 1

The 96-byte manifest occupies the beginning of LBA 1; the remainder of its
sector is zero. It records:

- magic, schema version, byte size, flags, and a header integrity hash;
- each image's LBA, exact file size, rounded sector count, and FNV-1a hash;
- the stage_2 load and entry addresses; and
- the kernel staging, linked load, memory extent, and entry addresses.

FNV-1a detects accidental corruption and inconsistent image assembly. It is not
an authenticity mechanism. A future verified-boot module must bind this
manifest and its payloads to cryptographic signatures and measured-boot policy.

The disk layout is one boot sector, one manifest sector, rounded stage_2
sectors, then independently rounded kernel sectors. Padding is never included
in an image hash.

## Diagnostic artifacts

The build preserves source-level DWARF and symbols without placing them in the
flat boot payload. `build/kernel.elf` is the linked kernel,
`build/kernel.debug` is its debugger companion, and
`build/threshold_stage_1.elf` plus `build/threshold_stage_2.elf` retain loader
symbols and source lines. The runtime emits newline-delimited structured events
over COM1 from the first Rust instruction. Once the kernel fault path is ready,
fatal CPU exceptions include the instruction address needed for offline
symbolization.

For example, a linked address can be resolved without the running VM:

```sh
addr2line -e build/kernel.debug -f -C 0x00100000
```

## boot_omen version 2

The current 88-byte C-layout record contains:

- magic, version, and structure size;
- firmware boot-drive identity;
- feature flags;
- framebuffer address, geometry, bit depth, and RGB masks; and
- memory-map address, count, and entry size.

Flag bit 1 attests that memory enumeration reached its firmware-defined end.
The kernel requires this flag, an exact 24-byte descriptor size, one through 64
records, a table wholly below four GiB, and nonwrapping enabled ranges. It then
copies all descriptors into kernel-owned fixed storage. Only kind 1 with exactly
the enabled volatile attribute may contribute frames; every other enabled kind
blocks overlaps during normalization.

The kernel checks the complete pitched framebuffer extent, geometry,
nonoverlapping color channels, identity-map bounds, low memory and kernel
extent. Both diagnostic output and normal use also require a validated
copy of the memory map. A PCI window may be absent from the map or
described as plain reserved memory (kind 2, attributes 1). Any other
enabled nonempty descriptor overlapping even one byte of the framebuffer
forces rejection, including when another entry labels that range reserved.
See [ADR 0415](../../docs/adr/0415-verify-inherited-framebuffer-placement.md).

Memory rejection first reports the fatal reason on COM1. The kernel uses
the fixed VGA text fallback when the advertised framebuffer cannot be
trusted. After the diagnostic draw routine returns, `boot.memory.diagnostic`
identifies the attempted surface as `vga_text` or `framebuffer`. A graphics
mode can hide VGA text, so the serial record remains authoritative.

All referenced bootstrap memory must fit inside the first four GiB identity
map. New fields append to the structure, the size field gates access, and
incompatible semantics require another version change. Version 2 is canonical
only for this handoff revision and is not a promise that later revisions retain
its representation.

## Modularity contract

Threshold may gain BIOS, UEFI, arm64 firmware, measured-boot, recovery, and
network-boot frontends. They should converge on the same boot_omen schema and
shared validation rules. Firmware-specific code must not leak into kernel policy.

Planned modules include:

- storage transport;
- artifact discovery;
- signature and measured-boot policy;
- memory and platform discovery;
- display and diagnostic transport;
- recovery selection; and
- architecture transition.

Each module must declare its allocation, firmware, memory, and failure
assumptions. A feature unavailable on one firmware path is represented
explicitly in the omen.

## Current limitations

The BIOS frontend assumes enhanced-disk services, a truthful firmware
memory map and at least 224 KiB of conventional memory. It uses a fixed
preferred VBE mode and maps only the first four GiB. The complete-map
flag detects truncation and structural discovery failure. Firmware claims
remain unauthenticated. NMI remains masked even though its diagnostic gate
and stack now exist. Deterministic NMI injection and nested-fault evidence
are still required before unmasking it. UEFI, allocator-aware placement,
pre-kernel transition fault handling and verified boot remain roadmap work.
Tests with synthetic descriptors exercise destination validation. Direct
fault injection into the BIOS E820 enumeration service remains open.
