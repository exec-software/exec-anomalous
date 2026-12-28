# Vesper and Oculus

This records the initial vector build. See the
[Lambda rendering pass](2026-12-27%20Lambda%20Rendering.md) for the
current guest measurements and [ADR 0244](../../docs/adr/0244-name-packages-and-symbols-by-hierarchy.md)
for the corrected package layout.

[ADR 0243](../../docs/adr/0243-separate-display-discovery-from-composition.md)
records the driver boundary. The public [Vesper source](https://github.com/exec-software/exec-anomalous-vesper-radeon/tree/d7733fbfe8dbe105a04aa591dcdd01abdd82fc1d)
was cloned into the OS as a gitlink. Djinn inspection, the integrity and
secret audit, the NIL project check and the host tests passed there.

## Desktop

The Ny scene groups cards, shadows, modal dimming, inlays, hover hints and
the pointer separately. The service accepts 24 explicit groups and up to
1,792 primitives. A clipped layer blends once per pixel. A 3,072-byte output
row and a scratch row replace the need for an offscreen buffer per layer.
The [outline subset](https://github.com/exec-software/exec-anomalous-vessels-workspace-service/blob/main/src/uniscreen_outlines.md)
is reproducible from a local font. The linked service contains the license.

The Rust changes extend the existing freestanding device edge. It already
owns the checked mailbox, primitive storage, scratch rows, foreign text
bounds and assembly entry. Keeping clipping and coverage in that row replay
avoids a second raw-memory interface or a guest framebuffer mapping.
The offline Python importer uses FontTools' pen API. Neither Python nor the
font parser enters the image. Desktop state, scene order, hit testing and
the driver classification remain in Ny. Matrix supplies split geometry.

## Evidence

- Linux host evidence matched the Radeon 8060S board, GC 11.5.1 and DMU
  3.5.1. The enabled eDP panel listed 2880 × 1800 first. That observation
  gives neither a measured refresh rate nor an active timing guarantee.
  The five PCI words matched an independent local capture. Native Ny replay
  matched both the full and kernel-masked inputs. The disabled-decode and
  different-subsystem controls produced distinct results.
- The 128,730-byte service payload ran in QEMU with KVM and with TCG.
  Both checks exercised 62 acknowledged frames across two sessions and
  another five with a second VGA device. The smoke test checks the adapter
  label in the scanout as well as the kernel event. A second display
  changed the label to “Multiple PCI displays” and cleared the identity.
- Ten renderer tests passed. The guest smoke exercised partial coverage,
  translucent drag, the dimmed desk, palette filtering, split and Home,
  remapping, shell recovery and byte-identical first frames on relaunch.
  The previous Workspace image digest stayed unchanged.
- The standard check recipe ran in eight isolated groups with the pinned
  loader fixtures. All groups and all 15 baseline boot and exclusion checks
  passed. Clippy also passed for the new kernel profile, xtask and the
  linked freestanding workspace service.
- VirtualBox 7.0.16 refused to start its hardened host launcher in this
  execution environment. It never reached guest code. The disposable
  VM was unregistered. No host privilege settings were changed.

No GPU was passed through. No physical display handoff, accelerated
drawing, shader execution, modesetting or bare-metal boot was tested.
