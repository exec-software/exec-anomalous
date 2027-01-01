# 0410 Verify the inherited display aperture

## Status

Proposed for the host-side q35 boot check. The ordinary image, Threshold
handoff, kernel permissions and application interfaces remain unchanged.

## Problem

[Threshold](../../specs/system/boot.md) validates a VBE framebuffer. The
[PCI discovery pass](0402-read-pcie-resources-without-resizing.md) leaves
display BAR lengths unknown because sizing a live display can remove the
console. A vendor match, EDID timing or programmed ReBAR encoding cannot
prove the assigned range. We need independent evidence that the inherited
framebuffer fits, without touching the active display configuration.

## Decision

Use a [host fixture](../../scripts/threshold-aperture.py) with a private
TCG q35 process, no host device, network or display, and a disposable disk
overlay. Boot a copy of the ordinary image. Reject the platform probe image
because it sizes other devices. Compare the flattened stage-2 ELF with the
manifest and image bytes and check the linked `boot_omen` symbol against
the first aligned workspace following the loader.

After `boot.ready`, pause the VM and confirm it stopped. Reread the bounded
serial log, query QEMU's PCI assignments and copy exactly the 88-byte
version-2 handoff with `pmemsave`. The fixture never follows a guest pointer,
reads the framebuffer or device registers, or writes PCI configuration.
Check the schema, flags, memory table metadata, pitch, geometry and disjoint
RGB channels. Match the kernel's reported geometry. Include row padding in
the half-open byte range from the VBE base through `pitch × height` bytes.

Launch one standard VGA endpoint with a 16 MiB BAR0. QMP does not report
the raw PCI header-type byte. The fixture fixes the type-zero model and
checks its instance name, slot and function, PCI identity, class, lack of
bridges and separate BAR2. Require an aligned, prefetchable 32-bit memory
BAR0 outside guest RAM. Require an exact base match and full containment
below the four-GiB bootstrap limit. A second boot adds `secondary-vga`.
Only the expected pair with distinct assignments counts as the ambiguity
control. No address or guest memory leaves the temporary fixture.

## Tradeoffs

The check compares the loader's view with the emulator's allocation at one
instant. It cannot identify the active output or prove scanout ownership.
It supplies no authority to map, relocate, resize or release memory. The
[configuration owner](0407-check-each-radeon-configuration-effect.md)
still needs an independent resource owner and a safe recovery display.

The observed Radeon 8060S profile has a 64 GiB BAR0. A positive base aligned
to that size lies above the current BIOS frontend's 32-bit address range.
Validating that machine requires a verified display mapping or firmware
alias, or a wider handoff and bootstrap mapping, plus proof linking the
output to the PCI function. The q35 result cannot supply that evidence.

## Verification

Run `make threshold-aperture-smoke` on Linux with QEMU, GNU binutils and
Python 3. The [offline cases](../../scripts/test-threshold-aperture.py)
exercise truncated records, wrong geometry or channels, end bounds,
mismatched bases and assignments, malformed endpoints and ambiguous
displays. The two display boots contribute to one `threshold.aperture.fixture`
summary. The tested 1024 × 768 mode used 2,359,296 bytes in a 16,777,216-byte
BAR. Require `dual_rejected` true and `scanout_owner_verified` false.
[ADR 0411](0411-exclude-system-memory-before-framebuffer-output.md) adds
a third, disposable RAM-conflict boot to the same command.
