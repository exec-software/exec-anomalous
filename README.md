# Anomalous

**An operating system built for people and software agents as co-partners.**

Anomalous is a capability-oriented operating system with its own boot loader,
kernel, language toolchain and desktop layer. It is being developed in the
open by [Execute Software](https://executesoftware.com).

> **Status: pre-alpha.** This is a source release for contributors, integrators
> and researchers. It is not a production operating system, not an installable
> daily-use desktop, and not a security boundary for sensitive workloads. The
> project is explicit about what is proven versus what is explored, and every
> claim below is in one of those two categories on purpose.

## Why it exists

Operating systems assume a single kind of user: a person, at a keyboard,
running programs they chose. That assumption is now wrong in three places at
once, and patching each one separately is what produces the systems we have.

Anomalous takes the three as premises instead.

**An agent is a participant, not a user account.** Software now acts on
somebody's behalf, sometimes while they are not watching. An operating system
that cannot distinguish *this person asked for it* from *something decided it
on their behalf* cannot give either one a meaningful answer. Here, authority
carries who is asking and whether anybody is attending, and the kernel checks
it at every link of a transaction rather than once at the door.

**Programs and data are shapes.** The [Lambda desktop design](specs/system/lambda-desktop.md)
gives people and agents a common way to inspect and compose application
modules on tabbed desks. One Uniscreen hosts them all. The UNIBAR follows
the active application and opens system tools as inlays.

**Files live at one root.** The [native file model](specs/system/filesystem.md)
specifies tags and stable identities. Files have no extensions. The planned
file manager can hide items, sort them and display nested virtual folders. Several
folders can show the same object without duplicating it.

## What is actually proven

Run the QEMU boot targets alongside `make check`. The latter checks host
tests, images and static analysis. It does not boot the Ny guest.

- **Boot.** Threshold, the project's own x86-64 boot loader, brings a BIOS disk
  image up into the kernel. No GRUB.
- **Device discovery.** On QEMU q35, `make platform-probe-smoke` checks
  ACPI and PCI topology, [HPET capabilities](docs/adr/0398-read-hpet-capabilities-before-calibration.md),
  and [Virtio descriptions and AHCI links](docs/adr/0397-probe-storage-and-virtio-without-activation.md).
  The [PCIe probe](docs/adr/0402-read-pcie-resources-without-resizing.md)
  cross-checks memory-mapped configuration space (ECAM) and MSI-X table
  bounds. Resizable BAR decoding has host tests only. The probe neither
  resizes a BAR nor programs interrupt vectors.
- **AHCI reads and DMA recovery.** `make dma-recovery-smoke` uses a second
  emulated ICH9 controller. It tests [receive-engine recovery](docs/adr/0400-fence-dma-ownership-through-ahci-recovery.md)
  on an empty port, then [identifies a disposable disk and verifies one
  512-byte sector](docs/adr/0401-verify-one-ahci-sector-on-a-disposable-disk.md)
  in a separate boot. A lost read result keeps the DMA page bound until
  the VM exits. The diagnostic issues no disk writes.
- **Interrupts and clocks.** In separate q35 images,
  `make apic-routing-smoke` [routes PIT ticks through the I/O APIC](docs/adr/0403-verify-the-pit-route-before-retiring-the-pic.md)
  and verifies that PIC delivery resumes. `make timebase-smoke`
  [measures the TSC against an idle HPET](docs/adr/0404-measure-tsc-against-an-idle-q35-hpet.md)
  and restores the counter. `make rtc-smoke` checks
  [stable calendar reads](docs/adr/0405-read-a-stable-q35-rtc-without-changing-time.md)
  without setting system time. Ordinary boots keep the PIT and PIC.
- **Radeon Resizable BAR.** With the matching NIL SDK,
  `make radeon-owner-smoke` links the [Ny driver and PCI resource owner](docs/adr/0406-hold-radeon-apertures-through-recovery.md)
  in a dedicated q35 image. Ten cases exercise commit, rollback and
  quarantine, including [individual simulated PCI register updates](docs/adr/0407-check-each-radeon-configuration-effect.md).
  Physical resize and native scanout remain unqualified.
- **Memory and execution.** Physical-memory ownership, page-table
  construction, ring-3 execution, interrupt delivery, preemption, fault
  containment, and supervised replacement of a running component.
- **Authority.** Capability-oriented circles and rites, with exposure, bond and
  purpose tables enforced on the IPC path. In `make ny-vessel-smoke` the same
  Ny image sends and receives a labelled message and retries a denied purpose.
  A second launch is refused a send while unattended. A third stays attended
  and loses only its send right after opening the port. See
  [link admission](docs/adr/0183-qualify-ny-link-admission.md) and
  [live withdrawal](docs/adr/0186-withdraw-rights-between-rites.md).
- **Language.** Ny and Matrix programs compile and run as real vessels,
  including an object-level proof that checks the generated startup, the
  computation, failure containment and cleanup against a pinned toolchain.
- **Compatibility.** An unchanged Linux ELF interpreter is driven through its
  real mapping sequence under constrained userspace policy.

## What is explored, not finished

Named plainly, because a capability that is declared and unreachable reads
exactly like one that works:

- **The desktop.** The [Uniscreen guest](oculus/README.md#boot-the-uniscreen-in-anomalous)
  boots two interactive desks, an icon UNIBAR, the command palette and
  session settings in QEMU. Oculus blends vector layers and outline text
  on the CPU. Drag a free card's lower-right grip or press **Shift+Arrow**
  to resize it. Use **Ctrl+K** to search commands, settings and shortcut
  bindings. In **Settings → Keyboard shortcuts**, record a combination,
  clear it with **Delete** during capture or restore a row with
  **Ctrl+Backspace**. Hover over an icon or press **/** to explore the UNIBAR.
  Use **Tab** on a tooltip to reach a related action such as **Personalize
  canvas** from Settings. Press **D** to open the drawer or reposition it by dragging
  on the preview in **Settings → Drawer settings**. Press **M** for particle
  motion and click the canvas for a ripple.
  [Vesper Radeon](https://github.com/exec-software/exec-anomalous-vesper-radeon)
  identifies the PCI adapter. [Vesper EDID](https://github.com/exec-software/exec-anomalous-vesper-edid)
  reads the advertised preferred timing. Output still uses the boot framebuffer.
  Find **Atoma** in the command palette to see the default agent's status.
  Native agent transport and operation dispatch are still under development.
  The guest shares Ny commands and Matrix split geometry
  with Oculus. A separate Workspace image demonstrates the earlier window
  service. The full Lambda controller, Wiring and server-backed Antimatter
  WebView still run on Linux.
- **Linux applications.** Dynamic startup and general Linux programs are open
  work. What exists is the loader proof above.
- **Application admission.** The Ny test supervisor provisions the endpoints,
  bond, purpose and actor for one inspected image. The normal image excludes
  this fixture. Authenticating an installed package and a person's decisions,
  then issuing and revoking those grants in the normal launcher, remains open.
- **Hardware.** The [driver inventory](notebook/Development/2026-12-30%20Driver%20Inventory.md)
  records the scope of the QEMU q35 diagnostics. Other boot tests also
  target VirtualBox. Physical hardware, IOMMU confinement, general block
  I/O and persistent interrupt routing remain unqualified.

## Build and boot

See the [package and symbol hierarchy](docs/package-layout.md) for the
microservice-inspired repository layout, Djinn manifests and version pins.

The bring-up host is x86-64 Linux. Install rustup, GNU Make, Bash, GNU
binutils and QEMU (`qemu-system-x86_64`); the pinned toolchain is in
[rust-toolchain.toml](rust-toolchain.toml).

```sh
git clone --recurse-submodules https://github.com/exec-software/exec-anomalous.git
cd exec-anomalous
make image          # build build/anomalous.img
make smoke          # bounded headless boot check
make workspace-run  # earlier Workspace development image in QEMU
git submodule update --init vesper/radeon vesper/edid vessels/atoma  # existing desktop checkout
make uniscreen-run  # native Ny desktop in QEMU, requires the pinned SDK
make uniscreen-smoke # headless guest input, frame and shell checks
```

Both desktop launchers use KVM where available and fall back to software
emulation. Set `ANOMALOUS_QEMU_ACCEL=tcg` to force emulation. Do not write
development images to a physical disk.

The base boot path needs neither the Ny SDK nor any AI model. Language
experiments and external-binary proofs need separately provisioned inputs —
see [optional runtime requirements](docs/optional-runtime.md). The
[development guide](docs/development-guide.md) has the full target matrix,
desktop controls and VM workflow.

## How the project is organised

This repository is **the kernel and the core**: Threshold, the kernel, the core
specifications and the decision records. Everything that builds on top of the
kernel lives in its own repository and is pulled in as a submodule, so each
unit is versioned and shipped on its own.

| Repository | What it is |
| --- | --- |
| `exec-anomalous` | Kernel, boot loader, core specs, decision records |
| [`exec-anomalous-dimension`](https://github.com/exec-software/exec-anomalous-dimension) | The application development kit: the public interfaces to build on |
| `exec-anomalous-grimoire-*` | Foundational libraries — Matrix, Effigy |
| [`exec-anomalous-vessels-atoma`](https://github.com/exec-software/exec-anomalous-vessels-atoma) | Default agent integration for Anomalous |
| `exec-anomalous-vesper-*` | Display drivers — [Radeon](https://github.com/exec-software/exec-anomalous-vesper-radeon) for the adapter and [EDID](https://github.com/exec-software/exec-anomalous-vesper-edid) for preferred timing |

Repositories are named `exec-anomalous-<system>`, with each subsection
extending that name rather than starting a new one, so related units group by
name alone. Services are `vessels/`, which currently still live in this tree
and move out as the decomposition proceeds. See
[ADR 0172](docs/adr/0172-adopt-the-gigarepo-layout-and-the-grimoire-term.md)
and [ADR 0177](docs/adr/0177-name-a-library-a-dimension-and-publish-the-kit-alongside.md).

**Building applications?** Start with
[`exec-anomalous-dimension`](https://github.com/exec-software/exec-anomalous-dimension),
not here. It carries the developer-facing interfaces and states, per interface,
whether it is performed with proofs behind it or merely declared.

## Documentation

- [`docs/adr/`](docs/adr) — accepted architecture decisions, which are the real
  record of why anything is the way it is
- [`specs/`](specs) — normative specifications
- [`docs/nomenclature.md`](docs/nomenclature.md) — the vocabulary, which is a
  technical namespace rather than decoration
- [`notebook/`](notebook) — working observations, experiments and open
  questions, kept deliberately separate from the two above
- [`AGENTS.md`](AGENTS.md) — the standing rules, for human and machine
  contributors alike

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Two things to know before opening a
pull request: hardware-facing changes need the relevant native proof as well as
unit tests, and broad compatibility, security or performance claims require
measured proof rather than argument.

## Support and enterprise inquiries

Support development through [Ko-fi](https://ko-fi.com/execsoftware). For
enterprise licensing and support, contact
[admin@executesoftware.com](mailto:admin@executesoftware.com).

Enterprise agreements may cover support, certification, warranties, indemnity,
managed distribution and lifecycle commitments. Availability and terms require
an explicit agreement; donations do not purchase those services or change the
open-source licence.

## Licence

[MIT](LICENSE), Copyright (C) 2008 - 2026 Execute Software. Separate enterprise
agreements do not reduce the rights granted by MIT.
