# Anomalous

Anomalous is an x86-64 operating system for people and software agents. The
desktop and automation APIs are designed around a shared view of system
state. A person and an agent should be able to see the same available actions
and understand why the system allowed or refused each request.

The **pre-alpha** build boots in QEMU. You can explore the native desktop,
switch workspaces, and return to the kernel shell. Use a virtual machine for
development and keep sensitive data off the guest. General application support,
remote agent access, and production security are still in development.

![Anomalous in QEMU with the dark theme and a chart open in Graphics Lab](assets/desktop/workspace.png)

## Boot in QEMU

Use an x86-64 Linux host with Git, Bash, GNU Make, GNU binutils, rustup, and
`qemu-system-x86_64`. The [toolchain file](rust-toolchain.toml) selects the
Rust nightly, components, and freestanding target. The basic image and desktop
build from this checkout without the optional submodules, Ny SDK, or a model.

```sh
git clone https://github.com/exec-software/exec-anomalous.git
cd exec-anomalous
make image
make smoke
```

The first target writes `build/anomalous.img`. The second boots it headlessly
and checks the serial log. Look for `boot.ready` and `kernel.interrupts.ready`.
Keep these development images off physical disks.

On a host with a graphical display, launch the separate desktop image.

```sh
make workspace-run
```

This builds `build/workspace-dev.img` and starts QEMU. Linux hosts try KVM
first and fall back to software emulation. To select software emulation
explicitly, run `ANOMALOUS_QEMU_ACCEL=tcg make workspace-run`.

| Try this | Keys |
| --- | --- |
| Open the application launcher | **F1**, then arrow keys and **Enter** |
| Reproduce the screenshot from a fresh session | **F2** for Graphics Lab, **F3** for the chart, **C** for the dark theme |
| Change the layout or switch workspaces | **T** to cycle layouts, **1** or **2** to switch |
| Return to the shell from the desktop | **Esc** outside the editor or menu, then type `desktop` to start a fresh session |

Close QEMU to stop the guest. The [development guide](docs/development-guide.md)
covers mouse controls, the in-memory editor, additional boot tests, and the
optional VirtualBox workflow.

## How the system fits together

- [Threshold](boot/) loads the [Rust kernel](kernel/) from a BIOS disk image.
  The kernel tests exercise memory ownership, interrupts, task isolation,
  preemption, and recovery after a fault.
- A [workspace service](vessels/anomalous-workspace-service/) owns the window
  state and draws the desktop in software. The applications in the launcher
  are built into this service and share a process.
- The [control ABI](crates/anomalous-abi/) defines the messages used to
  inspect state and request operations. The [session router](crates/anomalous-session-router/)
  and [desktop service](crates/anomalous-desktop-service/) exercise routing
  and presentation on the host.
- The [NIL executor](crates/anomalous-program-executor/) runs selected programs
  on the host. Its [execution profiles](docs/adr/README.md) describe the
  supported language features and limits. Native execution has
  [separate requirements](specs/system/execution-readiness.md).
- The [Linux loader tests](docs/roadmap.md) exercise individual steps in
  starting a pinned ELF interpreter. The guest cannot yet run general Linux
  applications.

In Anomalous terminology, a **vessel** is a supervised user-space service,
a **rite** describes an operation, and a **sigil** represents scoped authority.
See the [glossary](docs/nomenclature.md) for the full vocabulary.

## Development and testing

Use the Make targets for guest images. For a fast host-side check of the ABI
and ELF adapter, run the library tests directly.

```sh
cargo test -p anomalous-abi -p anomalous-elf-adapter --lib
```

The full `make check` suite requires Linux binaries that match the loader
tests’ recorded hashes. To use retained copies after a host upgrade, set the
corresponding variables. The checks still apply to each selected file.

| Host input | Default path | Override |
| --- | --- | --- |
| Program | `/usr/bin/true` | `ANOMALOUS_LINUX_LOADER_PROGRAM` |
| Interpreter | `/lib64/ld-linux-x86-64.so.2` | `ANOMALOUS_LINUX_LOADER_INTERPRETER` |
| C library | `/lib/x86_64-linux-gnu/libc.so.6` | `ANOMALOUS_LINUX_LOADER_LIBC` |

The [optional runtime guide](docs/optional-runtime.md) covers separate SDK and
reference dependencies for [Eidolon](eidolon/README.md), [Oculus](oculus/README.md),
and related tools. Ny is the language direction for new work. The existing
Rust and assembly implementations remain the reference for the boot path.

## Documentation and contributions

- [Vision](VISION.md) · [Architecture](specs/system/overview.md) · [Kernel](specs/system/kernel.md) · [Roadmap](docs/roadmap.md)
- [Current state](notebook/Overview/Current%20State.md) · [Technical notebook](notebook/Index.md) · [Architecture decisions](docs/adr/README.md)
- [Threat model](docs/threat-model.md) · [Report a vulnerability privately](SECURITY.md)
- [Contributing](CONTRIBUTING.md) · [Agent guide](AGENTS.md) · [Contributors](CONTRIBUTORS.md)

Created by [Nathan Young](AUTHORS.md). The [repository version](VERSION)
tracks rolling releases independently of the Cargo component versions.

## License and support

Anomalous is available under the [MIT License](LICENSE). You can
[support development on Ko-fi](https://ko-fi.com/execsoftware) or contact
[Execute Software](mailto:admin@executesoftware.com) about enterprise licensing,
support, certification, and lifecycle commitments. These services require a
separate agreement. Donations and enterprise terms leave the MIT rights intact.
