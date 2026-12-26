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

**A program is a shape, not an executable.** A program on Anomalous extends
what the system can say. The question worth asking of one is not what happens
when you launch it, but what becomes possible once it is installed. Programs
expose functionality that other things — other programs, workflows, people,
agents — compose, rather than owning a window and defending a file format.

**Data is a shape, not a pile of files.** There are no directories and no
paths. Every resource is a tagged object, and browsing *is* searching. Filing
forces one answer to a question that usually has several, and the answer is
wrong for every use except the one you had in mind while filing.

## What is actually proven

These run as bounded proofs against the real kernel, in QEMU, on every change.
Each is a `make` target; `make check` runs the full set.

- **Boot.** Threshold, the project's own x86-64 boot loader, brings a BIOS disk
  image up into the kernel. No GRUB.
- **Memory and execution.** Physical-memory ownership, page-table
  construction, ring-3 execution, interrupt delivery, preemption, fault
  containment, and supervised replacement of a running component.
- **Authority.** Capability-oriented circles and rites, with exposure, bond and
  purpose tables enforced on the IPC path. In `make ny-vessel-smoke` the same
  Ny image sends and receives a labelled message, retries a denied purpose,
  and observes its send refused when the supervisor withholds attendance.
  [ADR 0183](docs/adr/0183-qualify-ny-link-admission.md) describes the five
  checks and the limits of this test.
- **Language.** Ny and Matrix programs compile and run as real vessels,
  including an object-level proof that checks the generated startup, the
  computation, failure containment and cleanup against a pinned toolchain.
- **Compatibility.** An unchanged Linux ELF interpreter is driven through its
  real mapping sequence under constrained userspace policy.

## What is explored, not finished

Named plainly, because a capability that is declared and unreachable reads
exactly like one that works:

- **The desktop.** The guest demonstrates windows, input, workspaces and
  themes in one workspace vessel. On a Linux host, [Oculus](oculus/README.md)
  exercises Lambda's Ny controller and can open server-backed Antimatter
  Lambda in a single child WebView inside a NIL UI window on Linux.
  Oculus and the freestanding Ny drawing vessel share Matrix split geometry.
  Guest admission and display integration for the full desktop remain open.
- **Linux applications.** Dynamic startup and general Linux programs are open
  work. What exists is the loader proof above.
- **Application admission.** The Ny test supervisor provisions the endpoints,
  bond, purpose and actor for one inspected image. The normal image excludes
  this fixture. Authenticating an installed package and a person's decisions,
  then issuing and revoking those grants in the normal launcher, remains open.
- **Hardware.** Development and validation target QEMU and VirtualBox.

## Build and boot

The bring-up host is x86-64 Linux. Install rustup, GNU Make, Bash, GNU
binutils and QEMU (`qemu-system-x86_64`); the pinned toolchain is in
[rust-toolchain.toml](rust-toolchain.toml).

```sh
git clone --recurse-submodules https://github.com/exec-software/exec-anomalous.git
cd exec-anomalous
make image          # build build/anomalous.img
make smoke          # bounded headless boot check
make workspace-run  # development image in QEMU
```

`make workspace-run` uses KVM where available and falls back to software
emulation; set `ANOMALOUS_QEMU_ACCEL=tcg` to force emulation. Do not write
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
