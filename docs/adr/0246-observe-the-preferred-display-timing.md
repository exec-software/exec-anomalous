# ADR 0246 — Observe the preferred display timing

Accepted 2026-12-27 for the opt-in Uniscreen guest.

## Context

PCI discovery identifies an adapter. The user also needs to know what a
display advertises and which mode is actually active. A Linux observation
of the development machine cannot answer either question for a guest.
The current boot surface has a fixed mode and no native takeover path.

## Decision

Package [Vesper EDID](https://github.com/exec-software/exec-anomalous-vesper-edid)
independently of Radeon. Its freestanding Ny decoder can serve any adapter.
Only the Uniscreen builder enables the following private path.

1. Once Threshold has a usable framebuffer, query VBE/DDC for controller
   zero. If DDC2 is available, request base block zero. Check the header and
   128-byte checksum. Clear the temporary block after the read, including
   on failure. Consult the [SeaBIOS VBE implementation](https://github.com/coreboot/seabios/blob/master/vgasrc/vbe.c#L433-L457)
   for the QEMU firmware path.
2. Pass bytes 54–65 followed by 18, 19, 24 and 71 in little-endian order
   through RSI and RDX. RCX carries the private tag `0x31434444`. An
   unsuccessful observation leaves both words zero. The boot omen stays
   at version 2. The kernel retains the observation across shell relaunch.
3. Only a single validated PCI candidate can receive a timing. Keep the
   six low PCI words of [ADR 0243](0243-separate-display-discovery-from-composition.md)
   and place the four timing words in the corresponding upper halves of
   the first four service arguments. The existing Rust transport separates
   the private scalar indices 0–5 and 6–9 at the device boundary. This
   avoids a firmware pointer, a new mapping or a new operation.
4. The [driver contract](https://github.com/exec-software/exec-anomalous-vesper-edid/blob/main/docs/adr/0006-validate-the-preferred-edid-timing.md)
   defines accepted detailed timings, the packed Ny result and the zero
   sentinel. The serial event records only observation availability.
   Oculus shows **Unavailable** if decoding fails. Keep the current output,
   renderer and scanout separate from the preferred timing in Display.

## Consequences

The service receives no serial number, product string, device access or new
Dimension rights. The firmware snapshot can go stale. It covers one base
descriptor and cannot resolve hotplug, extension blocks, active refresh,
connector ownership or native AMD modesetting. A single PCI match is a
necessary filter and does not prove which device drives the screen.
Threshold continues to own the inherited framebuffer in every case.

## Verification

Initialize `vesper/radeon` and `vesper/edid`. Run `./djinn run -- vesper-edid-smoke`
and `./djinn run -- uniscreen-smoke`. Check serial events and rendered labels for two
different preferences, disabled EDID and two VGA devices. All four boots
must retain 1024 × 768. Compare a regular `./djinn run -- workspace-image` with a
pre-change build using the same SDK. On the reference Linux machine,
`./djinn run -- vesper-edid-probe` reads the panel independently.
