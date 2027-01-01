# Anomalous

Anomalous is an x86-64 operating system from [Execute Software](https://executesoftware.com)
for people and software agents. Its desktop and automation APIs are designed
around a shared view of system state. A person and an agent should be able to
inspect the same actions and understand why the system allowed or refused a
request.

The **pre-alpha** build boots in QEMU. You can explore the native desktop,
switch workspaces, and return to the kernel shell. Use a virtual machine for
development and keep sensitive data off the guest. General application support,
remote agent access, and production security are still in development.

[Support Execute Software on Ko-fi](https://ko-fi.com/execsoftware)

## Lambda desktop preview

These screenshots show the Linux-hosted development build of Lambda running
through Oculus. QEMU can run the [Uniscreen guest](#run-uniscreen-in-qemu)
with a pinned SDK or the [Workspace demo](#boot-in-qemu) with the bundled tools.

![Lambda’s Time desk with a clock and calendar on a dark particle canvas](assets/desktop/lambda-time.png)

The **Time** desk pairs a clock with a calendar. On **Workspace**, press
**Ctrl+K**, search for `place` and choose **Place Time layout**. The clock
and calendar join the Geometry and Session cards on the same desk. Drag
the cards into position and press **T** to switch themes.

| Find a layout in the command palette | Arrange the four cards on one desk |
| --- | --- |
| [![Lambda command palette showing Place Time layout](assets/desktop/lambda-commands.png)](assets/desktop/lambda-commands.png) | [![Lambda in the light theme with Clock, Calendar, Geometry and Session arranged in two rows](assets/desktop/lambda-workspace.png)](assets/desktop/lambda-workspace.png) |

### Storage cleanup

The Linux-hosted build adds [Settings → Storage](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#review-storage-and-set-a-schedule).
Review retired cache and temporary data, include discarded user data once
or enable a daily or weekly system schedule. Scheduling starts off. Only
data that producers have handed to the [cleanup service](https://github.com/exec-software/exec-anomalous-vessels-cleanup)
is eligible. The native document tests separately exercise
[kernel ownership and pinning](docs/adr/0239-track-object-liveness-for-cleanup.md).

For hosted desktop development, run `./setup.sh --components` from the
Anomalous root to include Cleanup. See the
[verification guide](docs/djinn.md#check-storage-cleanup).

## Package updates on Linux

[Covenant (package manager)](specs/system/package-management.md#hosted-linux-preview)
can update one component of a program while keeping compatible releases of
the others. It checks the complete selection before switching and retains
a working selection for operator rollback. The preview manages a Linux
host directory. It leaves the guest and boot image alone.
[Get the two source units](docs/source-units.md#covenant).

## Boot in QEMU

Use x86-64 Linux with Git, Python 3.11 or newer, Bash, GNU binutils, a
host linker, rustup and `qemu-system-x86_64`. The [toolchain file](rust-toolchain.toml)
selects the Rust nightly, components and freestanding target. The starter
commands use the bundled Djinn executable (`libz3-4` on Ubuntu 24.04).
Setup fetches the [pinned public workspace](docs/source-units.md), including
the vessels and libraries. This boot needs no separate NIL SDK or model
weights. Use a normal clone so Git leaves the two private codices alone.

The build scans the checkout with Gitleaks 8.30.1. The example installs
it locally using `curl` and `tar`. If that version is already on `PATH`
or selected with `GITLEAKS`, use `./setup.sh` without the flag.

```sh
git clone https://github.com/exec-software/exec-anomalous.git
cd exec-anomalous
./setup.sh --scanner
./djinn build
./djinn run -- smoke
```

[Djinn](docs/djinn.md) builds `build/anomalous.img`. The smoke test builds
its own configuration, boots it headlessly and checks the serial log for
`boot.ready` and `kernel.interrupts.ready`. Keep these development images off
physical disks.

Run `./djinn run` for an interactive QEMU boot. On a host with a graphical
display, launch the standalone Workspace demo with the following command.

```sh
./djinn run -- workspace-run
```

This builds `build/workspace-dev.img` and starts QEMU. Linux hosts try KVM
first and fall back to software emulation. To select software emulation
explicitly, run `ANOMALOUS_QEMU_ACCEL=tcg ./djinn run -- workspace-run`.

![Anomalous in QEMU with the dark theme and a chart open in Graphics Lab](assets/desktop/workspace.png)

| Try this | Keys |
| --- | --- |
| Open the application launcher | **F1**, then arrow keys and **Enter** |
| Reproduce the Graphics Lab screenshot from a fresh session | **F2** for Graphics Lab, **F3** for the chart, **C** for the dark theme |
| Change the layout or switch workspaces | **T** to cycle layouts, **1** or **2** to switch |
| Return to the shell from the desktop | **Esc** outside the editor or menu, then type `desktop` to start a fresh session |

Close QEMU to stop the guest. The [development guide](docs/development-guide.md)
covers mouse controls, the in-memory editor, additional boot tests, and the
optional VirtualBox workflow.

## Run Uniscreen in QEMU

The native Ny desktop requires the [pinned guest SDK](docs/optional-runtime.md#uniscreen-guest)
in `runtime/` and `clang-18` on the build host. Fetch Oculus, the display drivers
and the default agent, then launch the desktop.

```sh
./setup.sh --components
./djinn run -- uniscreen-run
```

Drag a free card's lower-right grip or press **Shift+Arrow** to resize it.
Press **Enter** to stage it, then **H** to return to the free desk.
Use **Canvas → Card motion** for immediate layout changes.
Press **Tab** to switch desks or **Ctrl+K** to find commands, settings and
shortcut bindings. Hover over an icon or press **/** to explore the UNIBAR.
Use **Tab** on a tooltip to reach a related action such as **Personalize
canvas** from Settings. **D** opens the drawer. Drag the preview in
**Settings → Drawer settings** to change its position. **Q** from the
desk returns to the shell.

To try the [Ember tide shader](docs/adr/0374-render-ember-tide-on-uniscreen.md),
press **Ctrl+K**, type `shader` and press **Enter**. Press **M** to start
or pause motion and **T** to switch themes. Click the canvas for a ripple.
**C** opens the source picker. Both desks share the choice until you
leave the session. The default is Particle field with motion paused.

To [preview a colour and frame](docs/adr/0376-preview-ember-tide-within-the-workspace-budget.md),
search for `tune` in the palette. **Up** and **Down** cycle through
Copper, Lagoon and Iris. Press **Space** to play or pause, or drag the
timeline to stop on a frame. **Enter** applies the preview. **Escape**
keeps your existing backdrop.

Press **R** for the [Reactor toolbox](docs/optional-runtime.md#reactor-toolbox).
Click **Input** under **Applications** to explore its views and tools.
Drag the app onto a free desk to place Pointer and Keyboard together,
or type `pointer` and press **Enter** to place just Pointer. **Ctrl+Z**
undoes the placement. Choose **Input** under **Desks** to switch tabs.

Use the **shield** to review [Permissions](docs/optional-runtime.md#permissions-and-live-instruments).
Open **Session** settings with the gear to choose a live dial. The **book**
or **F1** opens [Tutor](docs/optional-runtime.md#tutor). Try searching for
`configure a card` and follow the highlighted control.

Use the [workbench strip](docs/optional-runtime.md#workbench-strip) below
the UNIBAR to save and recall layouts on the current desk. Click
**New workbench** and save a project as `Atlas`. Rearrange the cards,
then click **+** and name the child view `Inspect`. Click either name
to recall it. Each built-in app can keep one project and two children.

Type `desktop` at the shell to relaunch with your Canvas, both live
desks and saved views. To keep them across QEMU boots, choose separate
[Canvas](docs/optional-runtime.md#remember-canvas-settings),
[Desks](docs/optional-runtime.md#remember-desk-layouts) and
[Views](docs/optional-runtime.md#remember-reactor-views) profiles.
Each works independently.

[Oculus](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#boot-the-uniscreen-in-anomalous) composites
the desktop on the CPU by default. **Settings → Display** shows the
active desk in miniature, the PCI adapter
identified by [Vesper Radeon](https://github.com/exec-software/exec-anomalous-vesper-radeon)
and the preferred timing reported by [Vesper EDID](https://github.com/exec-software/exec-anomalous-vesper-edid)
when available. The guest keeps the boot framebuffer. Search the palette
for [Atoma](https://github.com/exec-software/exec-anomalous-vessels-atoma)
to see the default agent's status. Native agent transport and operation
dispatch are still in development.

Use `./djinn run -- uniscreen-smoke` for the [headless input, frame and
shell checks](docs/development-guide.md#uniscreen-desktop).

## Run the desktop on a Radeon GPU

On a Linux development host, follow the [QEMU setup](docs/optional-runtime.md#booted-uniscreen-renderer)
and run `./djinn run -- uniscreen-queue-run`. Anomalous boots in QEMU
and sends each scene to Vesper on the host Radeon. The final paint shader
[packs RGB8 for the guest](docs/adr/0280-use-gpu-packed-rgb-for-uniscreen.md).
Vesper [wakes the waiting guest](docs/adr/0357-wake-the-queued-desktop.md)
when it publishes a result. Anomalous [copies it once into private memory](docs/adr/0293-stage-queued-rgb8-directly.md)
and rechecks the receipt. On compatible Q35 displays, it
[writes eight pixels at a time](docs/adr/0359-widen-queued-framebuffer-transfers.md)
and verifies the full frame. In **Settings → Display**, follow the
[display path](docs/adr/0373-show-the-live-uniscreen-display-path.md)
from Radeon through OpenGL or SDMA to Threshold. If the renderer stops
responding, the guest replays the frame on CPU. An open Display inlay
immediately shows **CPU fallback**.

On the reference 8060S, run `./djinn run -- vesper-sdma-probe` to check
the active device before boot. `./djinn run -- uniscreen-sdma-prefer-run`
selects ordinary OpenGL readback on a clean profile refusal.
Use `./djinn run -- uniscreen-sdma-run` to require
[Vesper's SDMA readback](docs/optional-runtime.md#radeon-sdma-readback).
The guest selects a logical copy for each frame. Vesper maps only the
three buffers that copy needs and removes the GPU mappings before CPU
readback. Its [Ny transfer policy](docs/adr/0278-require-cpu-release-before-presentation.md)
requires a successful CPU unmap before publishing the frame.
Use `./djinn run -- uniscreen-sdma-va-run` to let the
[guest resolve the GPU addresses](docs/optional-runtime.md#guest-gpu-addresses)
and verify which command page the renderer submitted.
Without a GPU, run `./djinn run -- vesper-sdma-memory-smoke` to check the
adapter and `./djinn run -- uniscreen-sdma-guest-smoke` to test guest recovery.

To check Resizable BAR without a GPU, use the
[Radeon aperture checks](docs/djinn.md#check-the-radeon-aperture).
They test BAR0 visibility and size selection, then exercise reassignment
and rollback with a simulated PCI owner. Physical resizing remains disabled.

Run the [q35 recovery check](docs/djinn.md#verify-radeon-recovery-in-qemu)
to test the linked Ny policy and the kernel’s handling of interrupted
updates. It uses simulated registers and checks that a lost result keeps
both address ranges reserved.

For a [standalone host preview](docs/optional-runtime.md#hosted-radeon-renderer),
use `./djinn run -- uniscreen-radeon-run`. Linux owns the physical GPU
and monitor in both modes.

## Design goals

A person can ask an agent to act on their behalf and then step away. The
[authorization model](docs/adr/0175-enforce-authority-at-every-link-of-a-transaction.md)
distinguishes the caller, the action, and whether someone is present.
The kernel checks permissions as data moves between components.

Applications are designed to expose operations that a person, another program,
or an agent can combine in a workflow. The [Lambda desktop design](specs/system/lambda-desktop.md)
represents programs and data as shapes on tabbed desks. One Uniscreen hosts
the desks. The UNIBAR follows the active application and opens system tools
as inlays.

The [storage specification](specs/system/filesystem.md) describes recovery
and a single root with stable file identities, tags, and no filename
extensions. The planned file manager will let people hide or sort items
and show the same file in several nested virtual folders without duplicating
it. Searches and changes to the view preserve the file's identity and history.

## How the system fits together

- [Threshold](boot/) loads the [Rust kernel](kernel/) from a BIOS disk image.
  The kernel tests exercise memory ownership, interrupts, task isolation,
  preemption, and recovery after a fault.
- The [workspace service](https://github.com/exec-software/exec-anomalous-vessels-workspace-service) hosts the
  Ny presenter in the Uniscreen image. In the earlier Workspace demo, it
  draws the desktop and runs the launcher's built-in applications in one process.
- The [control ABI](https://github.com/exec-software/exec-anomalous-crates-abi) defines the messages used to
  inspect state and request operations. The [session router](https://github.com/exec-software/exec-anomalous-crates-session-router)
  and [desktop service](https://github.com/exec-software/exec-anomalous-crates-desktop-service) exercise routing
  and presentation on the host.
- The [NIL executor](https://github.com/exec-software/exec-anomalous-crates-program-executor) runs selected programs
  on the host. A separate [native test program](https://github.com/exec-software/exec-anomalous-vessels-ny-vessel)
  combines Ny and Matrix to exercise console I/O, drawing, and failure
  handling with a [pinned toolchain](tools/xtask/src/ny_vessel_artifact.rs).
  General native execution has [additional requirements](specs/system/execution-readiness.md).
- The [ELF adapter](https://github.com/exec-software/exec-anomalous-crates-elf-adapter) runs three unchanged,
  dynamically linked Linux programs under fixed launch profiles in QEMU.
  [`true`](docs/adr/0206-return-the-stack-limit-and-retire-the-linux-caller.md)
  exits successfully, [`echo`](docs/adr/0210-capture-linux-echo-output-and-exit.md)
  writes a line, and [`cat`](docs/adr/0211-copy-linux-standard-input-through-cat.md)
  copies binary and text input. General Linux applications remain unsupported.
- The [Android NDK test](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/f7265c40ccaa48bd3a78aec7cb1586e76c68e266/README.md) runs x86-64 startup code
  and a syscall in the guest. The [Android 16 linker test](docs/adr/0409-name-bionics-first-allocator-page.md)
  sets up the initial thread, supplies 40 bytes from guest RDRAND and
  names the page used for Bionic's random state. The linker receives
  48 KiB for additional stacks. The guest protects the first 16 KiB
  and registers the remaining 32 KiB as the thread's alternate signal stack.
  Bionic names that stack, makes 40 KiB of relocated data read-only
  and names the next segment's 112 KiB zero-fill range `.bss`. It
  protects 16 KiB of libc globals, reopens them for initialization
  and makes them read-only again. Bionic gets the same thread ID from
  two more `gettid()` calls. It names its first 4 KiB allocator page
  `bionic_alloc_small_objects` and writes to it. The guest holds the
  next request for another page.
  The dynamic program has yet to enter. Anomalous cannot launch APKs.
- Six x86-64 Mach-O profiles exercise Darwin calls from user
  space. The [raw caller](https://github.com/exec-software/exec-anomalous-tools-darwin/blob/6185e6610318c714295665de7a0156e5f7b68fb4/README.md)
  checks BSD registers. An assembly program and the public
  [Dimension C11 client](https://github.com/exec-software/exec-anomalous-dimension/blob/e46fcbec022bf158c0943f943f8989ae846f7bda/code/tests/darwin.c)
  link the [Ny runtime](https://github.com/exec-software/exec-anomalous-grimoire-darwin/tree/17b1ca2b2697e29cc5328f60f4f80d067b200226)
  statically. A [fourth test](docs/optional-runtime.md#darwin-dynamic-linking)
  runs the same C client with a separate dylib. Anomalous resolves its
  three imports at load time and seals the pointer table.
  The [startup test](docs/optional-runtime.md#darwin-library-startup) splits
  the runtime across two libraries, rebases a local pointer and runs both
  initializers in dependency order before entering C.
  These four library callers check `EBADF` and retry on stdout.
  The [discovery profile](docs/optional-runtime.md#darwin-image-discovery)
  loads separate executables against the same two libraries. Its
  [C main example](docs/optional-runtime.md#returning-from-darwin-c-main)
  writes `Hello, Darwin!` and returns zero to the runtime. A second
  [C example](docs/optional-runtime.md#multiple-writes-from-c) splits
  that greeting across three calls. The Ny service handles each trap.
  An [argument and environment example](docs/optional-runtime.md#arguments-and-environment-for-darwin-c)
  runs one binary with two launch files and checks the strings in C.
  General macOS applications remain unsupported.
- The [Windows x64 test](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/main/README.md#run-getkey) runs
  LTR Data's released `getkey.exe` in a separate user task. Its console
  echo and exit status match Wine for all 95 printable ASCII characters.
  [Build the loader once](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/main/README.md#build-once-and-launch-a-separate-file)
  and supply the executable after boot. A Ny task reads the complete
  file and resolves five imports. The guest accepts one pinned release.
  General Windows application loading remains open.
- The [Windows x64 test](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/922a25c42ecd379f3921da2ad6846f41ed09176c/README.md#choose-a-program-after-boot)
  boots [one disk](docs/djinn.md#choose-either-windows-program-on-one-disk)
  for two LTR Data utilities. Choose a program after boot and supply
  the original executable. A Ny task [checks the file and resolves five imports](docs/adr/0303-share-windows-image-placement.md).
  GetKey echoes a key and exits with the same status as Wine for all
  95 printable ASCII characters. ROT13 transforms 1–32 printable bytes.
  In [live mode](docs/djinn.md#interactive-rot13) you can see the first
  result before typing the second line. The [paired launch](docs/djinn.md#run-two-programs-without-rebooting)
  runs both programs in either order, or the same program twice, without
  rebooting. In [recovery mode](docs/djinn.md#replace-a-refused-windows-image)
  the guest can reject a file, release its pages and accept a replacement
  before any application runs. A [failed read](docs/djinn.md#launch-another-program-after-a-failed-read)
  can also end ROT13 with exit code 1 and leave the guest ready to run
  GetKey or a new ROT13 instance. The [failed write test](docs/djinn.md#launch-another-program-after-a-failed-write)
  preserves the first output and records exactly which bytes the next
  write attempted before the program exited. A [short write](docs/djinn.md#return-a-short-write)
  commits only a prefix. ROT13 uses the returned count for its next
  read. It can [process another chunk](docs/djinn.md#read-after-a-short-write)
  within that limit before exiting normally on EOF. In
  [stream mode](docs/djinn.md#stream-rot13-until-eof), one ROT13 process
  handles successive lines until the sender closes input.
  [Separate compiled clients](docs/adr/0302-close-windows-console-handles-independently.md)
  test closing stdout and stderr independently and reporting invalid
  handles. General Windows application loading remains open.

In Anomalous terminology, a **vessel** is a supervised user-space service,
a **rite** describes an operation, and a **sigil** represents scoped authority.
See the [glossary](docs/nomenclature.md) for the full vocabulary.

## Build applications and desktop components

Start with [Anomalous Dimension](https://github.com/exec-software/exec-anomalous-dimension),
the public application development kit. Each interface has a manifest that
distinguishes tested operations from declarations.

For small freestanding C and C++ programs, the opt-in
[console profile](docs/adr/0294-run-reviewed-console-vessels.md) builds a
Threshold disk from one reviewed Dimension ELF. Run
`cargo xtask console-vessel-inspect "$ELF" "$SHA256"` to check the file
or `cargo xtask console-vessel-image "$ELF" "$SHA256"` to also build
`build/console-vessel-test.img`. Supply the approved lowercase digest of
the complete file. Dimension's `vessel-run` command boots it in QEMU and
verifies the transcript before returning the program's output and status.
This development image grants only console write and exit.

To run several reviewed programs in one boot, use the
[post-boot console loader](docs/adr/0295-deliver-reviewed-console-programs-after-boot.md).
`cargo xtask console-loader-image "$ELF1" "$HASH1" "$ELF2" "$HASH2"`
writes `build/console-loader-test.img`. The disk contains the approved
identities and layout metadata. Dimension's `vessel-launch` command sends
the selected ELF files after the kernel requests them. The same program
can run more than once. Each launch has a new user address space.
Programs linked with Dimension's `--large` can share a catalog with
compact programs. The [large map](docs/adr/0297-select-a-console-memory-layout-per-program.md)
provides 32 KiB for code and constants, 8 KiB of zeroed state and a
16 KiB arena. The [expanded map](docs/adr/0372-expand-the-reviewed-console-map.md)
adds `--expanded` with 128 KiB of code and constants, 640 KiB of state,
a 256 KiB arena and a 64 KiB stack. Only the post-boot loader accepts
these two options. All three general-register layouts can share one catalog.

To run a C or C++ program with floating-point arguments and results, compile
with Dimension's `--x87-sse2` option and use the large or expanded layout.
The same loader command selects the [eager CPU profile](docs/adr/0377-own-console-floating-point-state.md)
from the approved files. Keep floating-point programs together on a
separate disk. The launcher checks the kernel's CPU profile before sending
a program. This pre-alpha profile excludes AVX and threading.

Put `--input FILE` immediately before an ELF in Dimension to supply that
launch with a [private snapshot](docs/adr/0296-bind-a-snapshot-to-one-console-launch.md)
of up to 64 KiB. Other launches receive no copy. An application can read
the snapshot through `fopen("input", "rb")` with the Dimension library.

An expanded program can also return a [binary result](docs/adr/0408-return-a-bounded-console-result.md)
of up to 64 KiB, leaving all fifteen console writes for diagnostics.
With a matching Dimension kit, link with `--expanded --startup --writable-64k`
and `--main NAME` or `--main-void`. Give `vessel-launch` either
`--output NAME HOST_PATH` for a named result or `--stdout-file HOST_PATH`
for binary standard output. Only the host selects the destination.
The serial transcript includes the complete result.

The [source units](docs/source-units.md) include independently versioned
vessels, Rust libraries, frame references, tooling, Oculus and Eidolon.
From the Anomalous root, fetch all public units and test
Eidolon's Python reference codec without a language SDK.

```sh
./setup.sh --components
./djinn run -- eidolon-test-reference
```

The [Ny vessel](tools/xtask/src/ny_vessel_artifact.rs) uses Oculus and requires its pinned
SDK generation in `runtime/`. With that generation installed, run
`./djinn run -- ny-vessel-smoke` to exercise [port and endpoint operations](docs/adr/0176-give-programs-rites-for-the-links-and-keep-the-decisions-with-people.md)
in QEMU. The supervisor supplies endpoints, a bond, a purpose, and an actor
for one inspected Ny image. The [link admission tests](docs/adr/0183-qualify-ny-link-admission.md)
send a labelled message, retry a refused receive with the allowed purpose,
and verify that an unattended launch cannot send. A third launch stays
attended while the supervisor [withdraws the send right](docs/adr/0186-withdraw-rights-between-rites.md)
after the port opens. Normal boot excludes this fixture. The general launcher
still needs to authenticate packages and user decisions, issue grants, and
revoke them.

The [Oculus windowing layer](https://github.com/exec-software/exec-anomalous-grimoire-oculus/tree/main/src/oculus/lattice/) implements the
layout model for [Lambda](docs/adr/0178-make-the-lattice-the-windowing-model-and-keep-the-compositor.md).
Its Matrix tests cover splitting a region, placing panes, and dragging a pane
between tiled and free layouts. On Linux, [Oculus](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md) runs
Lambda's Ny controller and can open server-backed Antimatter Lambda in one
child WebView inside a NIL UI window. Oculus and the freestanding Ny drawing
vessel share the Matrix code that calculates split boundaries. The
Uniscreen guest shares that calculation and the Ny command catalogue.
The full Lambda controller, editable Wiring and the server-backed WebView
remain on Linux.
See the [native layout decision](docs/adr/0182-unpin-the-vendored-nil-toolchain-before-running-the-lattice-natively.md)
and the separate work on [HAG device access](docs/adr/0179-bring-hag-onto-anomalous-as-a-governed-device-capability.md).

To run the standalone layout tests on the host, select an installed
[NIL SDK](https://github.com/exec-software/exec-nilf)
containing `nilcompiler`, `nilinterpreter` and `nilstd/`.

```sh
export NY_RUNTIME_DIR=/absolute/path/to/sdk
./djinn run -- oculus-lattice-smoke
./djinn run -- oculus-move-smoke
```

## Development and testing

Run `./djinn test` to test the ABI, ELF adapter, kernel library and
Rust image builder without booting a guest. Use `./djinn run -- list`
to find a specific build or component check. The
[Djinn guide](docs/djinn.md) explains which tests need additional inputs
and lists [guest checks](docs/djinn.md#guest-checks) for QEMU.

Use `./setup.sh --tools` to install the pinned formatter and scanner.
Run `./djinn format --check` and `./djinn scan` before sending changes.
The [security guide](docs/djinn.md#scan-source-and-history) covers the
scheduled checks. Build the [searchable manual](docs/djinn.md#read-the-local-manual)
with `./djinn doc` after installing Python Markdown.

The full `./djinn check` suite also builds guest images, checks formatting,
runs Clippy and exercises the standalone Oculus suites. Run
`./setup.sh --components` and provision the
[pinned Linux inputs](#pinned-linux-regression-inputs) and a compatible
[Oculus SDK](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#dependencies) first. Oculus looks in `runtime/`
by default. Set `NY_RUNTIME_DIR` to an absolute SDK path to override it.
Use `./djinn clean` to clear Cargo output and generated images and logs at
the top of `build/`.

Ny and Matrix are the languages for new services and applications. Rust and
assembly remain the reference for the boot path. See the
[optional runtime guide](docs/optional-runtime.md) for current and legacy
SDK paths. The [Eidolon codec](https://github.com/exec-software/exec-anomalous-grimoire-eidolon/blob/main/readme.md#try-the-reference-codec)
has a Python reference implementation you can test without an SDK.

The root owns the bootloader, kernel, core specifications and image build.
It selects [vessel revisions](.gitmodules). Components follow the
[package and symbol hierarchy](docs/package-layout.md) with independently
versioned `exec-anomalous-<area>-<project>` repositories and Djinn manifests.
Some tools require access to
[optional submodules](.gitmodules). The separate Archon checks require GNU
Make and an initialized `grimoire/matrix` submodule. See the
[repository layout](docs/adr/0172-adopt-the-gigarepo-layout-and-the-grimoire-term.md)
and [application kit decision](docs/adr/0177-name-a-library-a-dimension-and-publish-the-kit-alongside.md)
for the division of responsibilities.

### Darwin, Android and native checks

With the [pinned guest SDK](docs/optional-runtime.md#pinned-guest-sdk),
run `./djinn run -- darwin-application-smoke` to boot the Mach-O test at
96 and 320 MiB. For the library caller, follow the
[additional assembler setup](docs/optional-runtime.md#darwin-runtime)
and run `./djinn run -- darwin-runtime-smoke`. To compile and boot the
public header consumer, follow the [C11 setup](docs/optional-runtime.md#darwin-c-consumer)
and run `./djinn run -- darwin-c-smoke`. With the same inputs, run
`./djinn run -- darwin-dynamic-smoke` to test guest binding. Run
`./djinn run -- darwin-startup-smoke` to check both library initializers
and the rebased pointer. To run two external programs on one disk,
follow the [discovery setup](docs/optional-runtime.md#darwin-image-discovery)
and run `./djinn run -- darwin-discovery-smoke`. To build a freestanding
C program and check its return to the runtime, follow the
[main example](docs/optional-runtime.md#returning-from-darwin-c-main).
Use [the process example](docs/optional-runtime.md#arguments-and-environment-for-darwin-c)
to supply `argc`, `argv` and `envp` from a file.
The separate
`./djinn run -- darwin-image-inspect` command
checks the file format without an SDK or a guest boot.

To exercise the ELF parser and the Android runtime planner on the host, run
`cargo test --locked -p anomalous-elf-adapter --lib --features android_image`.
The [Android guide](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) lists the NDK and runtime
inputs for the guest tests, including `./djinn run -- android-linker-smoke`.

`./djinn run -- threshold-stream-smoke` tests the BIOS loader in QEMU with temporary
images up to the [4 MiB kernel file limit](specs/system/boot.md#bios-kernel-transfer).
It also checks that corrupted and oversized images stop before kernel entry.

`./djinn run -- threshold-aperture-smoke` checks the inherited framebuffer against
QEMU’s standard VGA aperture. A second display makes the match ambiguous.
A disposable loader that points the framebuffer at usable RAM must stop the
kernel with a VGA text diagnostic and leave the sampled RAM unchanged.
[ADR 0415](docs/adr/0415-verify-inherited-framebuffer-placement.md) describes
why these checks cannot establish physical Radeon scanout ownership.

With the native renderer baseline fixtures provisioned,
`./djinn run -- native-renderer-residency-smoke` boots a separate Antimatter image
at the [3 MiB native resident limit](docs/adr/0200-expand-native-kernel-residency.md)
and checks Matrix save and recovery across the second page table.

With those same fixtures, `./djinn run -- native-renderer-comparison-smoke` checks
the [Antimatter conversation baseline](docs/adr/0201-freeze-antimatter-conversation-comparisons.md).
It runs the reader and a 27-step keyboard replay on fresh encrypted
disks. The replay needs QEMU and `qemu-img` on Linux and uses two fixed
answers without starting a model.

## Pinned Linux regression inputs

The Linux loader tests require binaries that match recorded hashes.
After a host upgrade, use these variables to select retained copies. The
same checks apply to each selected file.

| Host input | Default path | Override |
| --- | --- | --- |
| `true` | `/usr/bin/true` | `ANOMALOUS_LINUX_LOADER_PROGRAM` |
| `echo` | `/usr/bin/echo` | `ANOMALOUS_LINUX_LOADER_ECHO` |
| `cat` | `/usr/bin/cat` | `ANOMALOUS_LINUX_LOADER_CAT` |
| Interpreter | `/lib64/ld-linux-x86-64.so.2` | `ANOMALOUS_LINUX_LOADER_INTERPRETER` |
| C library | `/lib/x86_64-linux-gnu/libc.so.6` | `ANOMALOUS_LINUX_LOADER_LIBC` |

Run `./djinn run -- linux-loader-entry-smoke` to boot the 22 scenarios at 96 and
320 MiB. The [Linux true log](notebook/Development/2026-12-21%20Linux%20True%20Exit%20Log.md)
also shows how to trace the executable's entry and `main` under QEMU.

Run `./djinn run -- linux-loader-echo-smoke` for eleven echo launches at each memory
size. The first ten stop at successive requests. The last runs through
exit. After verifying both boots, the host prints the captured line once.
The echo profile reads `/usr/bin/echo` by default. Set
`ANOMALOUS_LINUX_LOADER_ECHO` to select a retained copy of the reviewed
35,208-byte Ubuntu coreutils 9.4-3ubuntu6.3 executable. Its SHA-256 is
`5c63567e30e1e9c99aabecc1b87a3780b3c134e3854de88c4ed48bedab736bf7`.
The [Linux echo log](notebook/Development/2026-12-21%20Linux%20Echo%20Output%20Log.md)
covers the execution trace, stdout capture, exit and resource recovery.

Run `./djinn run -- linux-loader-cat-smoke` for nine launches at each memory size.
The last two copy different inputs. The host verifies both byte sequences
and prints `Cat` once. The input files are fixed in memory. This target
does not read from your terminal. It uses `/usr/bin/cat` by default.
Set `ANOMALOUS_LINUX_LOADER_CAT` to select a retained copy of the
39,384-byte Ubuntu coreutils 9.4-3ubuntu6.3 executable with SHA-256
`0d5c6788b9e87eb2f6672ae7dd1fb1fc9e4d13b930d988f28e4c040ff5b79c19`.
All three profiles share the interpreter and libc pins. See the
[Linux cat log](notebook/Development/2026-12-25%20Linux%20Cat%20Input%20Log.md)
for details on the binary sample, EOF and exit.

## Documentation and contributions

- [Build and test with Djinn](docs/djinn.md) · [Development guide](docs/development-guide.md) · [Optional SDKs and fixtures](docs/optional-runtime.md)
- [Vision](VISION.md) · [Architecture](specs/system/overview.md) · [Kernel](specs/system/kernel.md) · [Roadmap](docs/roadmap.md)
- [Current state](notebook/Overview/Current%20State.md) · [Technical notebook](notebook/Index.md) · [Architecture decisions](docs/adr/README.md)
- [Threat model](docs/threat-model.md) · [Report a vulnerability privately](SECURITY.md)
- [Contributing](CONTRIBUTING.md) · [Agent guide](AGENTS.md) · [Contributors](CONTRIBUTORS.md)

Include the relevant native test alongside unit tests for hardware changes.
Support compatibility, security, and performance claims with measurements.

Created by [Nathan Young](AUTHORS.md). The [repository version](VERSION)
tracks rolling releases independently of the Cargo component versions.

## License and support

Copyright (C) MMVIII - MMXXVI Execute Software.  Anomalous is available under
the [MIT License](LICENSE).

For enterprise licensing and support, contact
[Execute Software](mailto:admin@executesoftware.com). Certification, warranties,
indemnity, managed distribution, and lifecycle commitments require a separate
agreement. Donations and enterprise terms leave the MIT rights intact.
