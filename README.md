# Anomalous

Anomalous is an experimental operating system for people and software agents.
It currently combines a Rust kernel, its own x86-64 boot loader, capability-oriented
execution research, and an accessible desktop whose human and machine views
share explicit state and policy.

**Status: pre-alpha research.** This is a source release for contributors and
researchers. It is not a production operating system, an installable daily-use
desktop, or a security boundary for sensitive workloads.

## What is implemented

- **Threshold** boots a BIOS disk image into a separate Rust x86-64 kernel.
- Bounded proofs exercise physical-memory ownership, page-table construction,
  ring-3 execution, interrupt delivery, preemption, fault containment, and
  supervised replacement.
- A development workspace provides software-composited windows, mouse and
  keyboard interaction, two workspaces, Light/Dark themes, an Appearance panel,
  and a Graphics Lab. These are built-in demonstrations in one workspace
  vessel, not general application processes.
- Native application, document, editor, and runtime fixtures explore bounded
  loading, service ownership, persistence, and workspace integration.
- The opt-in Linux ELF test runs an unchanged, dynamically linked
  `/usr/bin/true` through program entry, `main` and a successful exit.
  The pinned interpreter maps libc's executable, read-only and private
  writable pages. It receives thirteen anonymous zero-backed pages and
  closes descriptor 3. It then maps 8 KiB, sets its FS base and registers its TID word
  and [robust-list head](docs/adr/0202-register-the-pinned-linux-loader-robust-list.md).
  The loader takes its [fallback for unavailable restartable sequences](docs/adr/0203-return-unavailable-for-the-loader-rseq-probe.md)
  and [makes four relocated libc pages read-only](docs/adr/0204-protect-the-relocated-libc-pages.md).
  It then [protects one executable page and two interpreter pages](docs/adr/0205-protect-the-launched-linux-images.md).
  Libc [receives the fixed stack limits](docs/adr/0206-return-the-stack-limit-and-retire-the-linux-caller.md)
  on call 25. Call 26 is `exit_group(0)`.
- The unchanged `/usr/bin/echo Anomalous` [writes ten bytes and exits
  successfully](docs/adr/0210-capture-linux-echo-output-and-exit.md).
  This second opt-in launch reaches `main`, an unavailable entropy probe and
  [two monotonic clock reads](docs/adr/0207-sample-monotonic-time-for-linux-echo.md).
  Libc [receives the unchanged break](docs/adr/0208-preserve-the-linux-echo-break-on-refused-growth.md)
  when it asks for 33 more pages. It then
  [receives a private 1 MiB mapping](docs/adr/0209-back-the-linux-echo-allocation.md)
  and checks the status of stdout. The guest captures `Anomalous\n`
  from that allocation. Echo closes stdout and stderr and calls
  `exit_group(0)`.
- The unchanged `/usr/bin/cat` [copies standard input to standard
  output](docs/adr/0211-copy-linux-standard-input-through-cat.md).
  Two launches copy a 13-byte binary sample and a four-byte text sample,
  reach EOF, close descriptors 0 through 2 and exit successfully.
  All three Linux programs use fixed launch profiles.
- The [Android NDK proof](tools/android-ndk/README.md) runs an API 35
  x86-64 startup function and a syscall in the Anomalous guest before
  handing off to the Rust editor. A [separate test](docs/adr/0213-observe-the-android-linker-first-call.md)
  runs the Android 16 dynamic linker up to its first `ARCH_SET_FS` request.
  It retires the caller before the Android command reaches its entry point.
  APK launch remains open.
- An experimental host-only NIL executor runs admitted integer/text programs
  with bounded console output. A separate profile-2 increment adds validated
  static calls, branches, loops and bounded recursion, qualified by 25 final
  checks and a 77-case bounded proof.
  [ADR 0105](docs/adr/0105-validate-bounded-function-control-flow-before-host-execution.md)
  keeps full corpus qualification and native execution as separate gates.
  [Profile 3](docs/adr/0106-admit-bounded-compiler-scalar-control-flow.md) adds
  bounded compiler temporary locals and scalar range-loop forms, qualified by
  27 final checks and a 61-case bounded proof.
  [Host conformance](docs/adr/0107-separate-host-conformance-from-production-admission.md)
  separately validates and executes raw scalar editions without manufacturing
  authored intent; production admission retains its required intent and authority
  checks. [Profile 4](docs/adr/0108-add-bounded-computed-text-and-hexadecimal-integers.md)
  adds bounded computed text and signed hexadecimal integers.
  [Profile 5](docs/adr/0109-add-bounded-immutable-typed-arrays.md) adds immutable
  typed arrays, lengths and indexed reads.
  [Profile 6](docs/adr/0110-add-bounded-internal-callable-values.md) adds typed
  internal function references and local indirect calls.
  [Profile 7](docs/adr/0111-add-bounded-nominal-integer-records.md) adds nominal
  records with shared mutable integer fields and typed helper arguments/results.
  [Profile 8](docs/adr/0112-add-bounded-module-globals-and-integer-text.md) adds
  per-execution integer globals and bounded integer-to-text conversion.
  [Profile 9](docs/adr/0113-add-bounded-nominal-unit-and-integer-enums.md) adds
  nominal unit/integer enums, typed tag tests and checked payload extraction.
  [Profile 10](docs/adr/0114-add-bounded-textual-source-debug-metadata.md) adds
  strict source paths and lexical debug bindings with read-only decoded views.
  [Profile 11](docs/adr/0115-add-bounded-typed-scalars.md) adds distinct boolean
  and byte values, finite binary64 literals and explicit scalar casts.
  [Profile 12](docs/adr/0116-add-bounded-nested-records.md) adds shared nested
  record fields and exact concrete generic record/enum identities.
  [Profile 13](docs/adr/0117-admit-canonical-compiler-local-identities.md)
  recognizes distinct compiler-generated names for shadowed local bindings.
  [Profile 14](docs/adr/0118-add-bounded-indexed-storage.md) adds bounded
  integer array writes and growth and explicitly released integer buffers.
  [Profile 15](docs/adr/0119-add-boolean-control-and-float-console.md) adds
  boolean control flow, checked short-circuit joins, and binary64 output
  through built-in console calls. Twenty-one of 45 unchanged raw corpus
  invocations match. Full corpus qualification and native execution remain
  gated.
- Host-side libraries explore typed session routing, shared semantic scenes,
  presentation acknowledgement, and recovery.
- **Eidolon** supplies an independent Python reference codec for lossless
  framebuffer traces and an optional experimental Ny implementation.
- **Oculus** (Matrix desktop) and **Archon** (Matrix security tooling) are early
  language/runtime scaffolds, not replacements for the existing Rust proofs.

General application support, a production filesystem, authentication,
networking, package management, and broad foreign compatibility remain research
goals. Ny is the official language direction; verified Rust and assembly remain
authoritative until separately qualified replacements meet the migration gates. The [current-state notebook](notebook/Overview/Current%20State.md)
and [execution-readiness gates](docs/architecture/execution-readiness.md)
distinguish implemented mechanisms from proposals. Dated test results describe
the recorded checkpoint; they are not a claim that this public export was
rebuilt on every supported host.

## Pinned Linux regression inputs

Linux loader regression inputs keep fixed reviewed hashes. After host package
updates, select retained qualified copies explicitly with
`ANOMALOUS_LINUX_LOADER_PROGRAM`, `ANOMALOUS_LINUX_LOADER_INTERPRETER` and
`ANOMALOUS_LINUX_LOADER_LIBC`. Defaults remain `/usr/bin/true`,
`/lib64/ld-linux-x86-64.so.2` and `/lib/x86_64-linux-gnu/libc.so.6` respectively.
Every selected file must pass the same bounded read and hash checks; an invalid
configured path refuses instead of falling back. These settings select host
provisioning files and do not change guest paths or Linux compatibility policy.

Run `make linux-loader-entry-smoke` to boot the 22 scenarios at 96 and
320 MiB. The [Linux true log](notebook/Development/2026-12-21%20Linux%20True%20Exit%20Log.md)
also shows how to trace the executable's entry and `main` under QEMU.

Run `make linux-loader-echo-smoke` for eleven echo launches at each memory
size. The first ten stop at successive requests. The last runs through
exit. After verifying both boots, the host prints the captured line once.
The echo profile reads `/usr/bin/echo` by default. Set
`ANOMALOUS_LINUX_LOADER_ECHO` to select a retained copy of the reviewed
35,208-byte Ubuntu coreutils 9.4-3ubuntu6.3 executable. Its SHA-256 is
`5c63567e30e1e9c99aabecc1b87a3780b3c134e3854de88c4ed48bedab736bf7`.
The [Linux echo log](notebook/Development/2026-12-21%20Linux%20Echo%20Output%20Log.md)
covers the execution trace, stdout capture, exit and resource recovery.

Run `make linux-loader-cat-smoke` for nine launches at each memory size.
The last two copy different inputs. The host verifies both byte sequences
and prints `Cat` once. The input files are fixed in memory. This target
does not read from your terminal. It uses `/usr/bin/cat` by default.
Set `ANOMALOUS_LINUX_LOADER_CAT` to select a retained copy of the
39,384-byte Ubuntu coreutils 9.4-3ubuntu6.3 executable with SHA-256
`0d5c6788b9e87eb2f6672ae7dd1fb1fc9e4d13b930d988f28e4c040ff5b79c19`.
All three profiles share the interpreter and libc pins. See the
[Linux cat log](notebook/Development/2026-12-25%20Linux%20Cat%20Input%20Log.md)
for details on the binary sample, EOF and exit.

## Build and boot

The current bring-up host is x86-64 Linux. Install rustup, GNU Make, Bash, GNU
binutils, and QEMU (`qemu-system-x86_64`). The pinned Rust toolchain and required
components are listed in [rust-toolchain.toml](rust-toolchain.toml). VirtualBox
7 is an optional interactive route.

```sh
git clone https://github.com/exec-software/exec-anomalous.git
cd exec-anomalous
make image
make smoke
make workspace-run
```

`make image` creates `build/anomalous.img`; `make smoke` runs a bounded headless
boot check. `make workspace-run` builds a separate development image and opens
QEMU. It uses KVM when available and falls back to software emulation; set
`ANOMALOUS_QEMU_ACCEL=tcg` to select software emulation explicitly. Close QEMU
to stop the guest. Do not write development images to a physical disk.

`make threshold-stream-smoke` tests the BIOS loader in QEMU with temporary
images up to the [4 MiB kernel file limit](docs/architecture/boot.md#bios-kernel-transfer).
It also checks that corrupted and oversized images stop before kernel entry.

With the native renderer baseline fixtures provisioned,
`make native-renderer-residency-smoke` boots a separate Antimatter image
at the [3 MiB native resident limit](docs/adr/0200-expand-native-kernel-residency.md)
and checks Matrix save and recovery across the second page table.

With those same fixtures, `make native-renderer-comparison-smoke` checks
the [Antimatter conversation baseline](docs/adr/0201-freeze-antimatter-conversation-comparisons.md).
It runs the reader and a 27-step keyboard replay on fresh encrypted
disks. The replay needs QEMU and `qemu-img` on Linux and uses two fixed
answers without starting a model.

The basic Rust boot path does not import the optional Ny SDK or an AI model.
Language experiments and external-binary proofs need separately provisioned
inputs; see [optional runtime requirements](docs/optional-runtime.md).
Build outputs under `build/` and `target/` are ignored. For a shared workspace, use a disposable checkout and keep generated
artifacts outside the source tree you intend to publish.

See the [development guide](docs/development-guide.md) for the complete target
matrix, desktop controls, VM workflow, and checkpoint history. Hardware-facing
changes need the relevant native proof in addition to unit tests. Full validation
with `make check` also constructs strict Linux-loader fixtures and requires the
exact separately provisioned system binaries recorded by those runners. It is
not a prerequisite for trying the basic boot image on an arbitrary Linux host.
The full foundations workflow is manual until its qualified host fixtures are
provisioned. Automatic CI runs the source-security audit and portable tooling
checks; these do not claim guest boot, full-matrix, or SDK qualification.

## Architecture and documentation

| Topic | Start here |
| --- | --- |
| Design direction | [Vision](VISION.md), [architecture overview](docs/architecture/overview.md) |
| Kernel and execution | [Kernel](docs/architecture/kernel.md), [execution readiness](docs/architecture/execution-readiness.md) |
| Security boundaries | [Threat model](docs/threat-model.md), [security policy](SECURITY.md) |
| Accepted and proposed decisions | [Architecture decisions](docs/adr/README.md) |
| Technical research and measurements | [Notebook guide](notebook/README.md), [notebook index](notebook/Index.md) |
| Terms | [Nomenclature](docs/nomenclature.md) |
| Language experiments | [Optional runtime](docs/optional-runtime.md), [Eidolon](eidolon/README.md), [Oculus](oculus/README.md), [Archon](archon/README.md) |

Project terms have defined technical meanings: a **vessel** is an isolated
service or execution owner, a **sigil** represents scoped authority, and a
**rite** is a typed operation. Planned **Reliquary** artifacts, **Covenant**
package transactions, and general compatibility **veils** remain under design;
the bounded loader and userspace-policy fixtures do not establish broad compatibility. Human and agent clients must respect the same authorization
boundary.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md). Preserve narrow
unsafe and assembly boundaries, document invariants, and include evidence for
hardware or security claims. Report vulnerabilities privately using
[SECURITY.md](SECURITY.md).

Created by **Nathan Young**. Execute Software and community contributors are
recognized in [CONTRIBUTORS.md](CONTRIBUTORS.md); [AUTHORS.md](AUTHORS.md) records
project attribution.

The repository uses Execute rolling versions (`v1`, `v2`, and so on) in
[VERSION](VERSION). Cargo component versions describe API compatibility and are
independent of the repository release number.

## Support and enterprise inquiries

Support development through [Ko-fi](https://ko-fi.com/execsoftware).
For enterprise licensing and support, contact
[admin@executesoftware.com](mailto:admin@executesoftware.com).

Enterprise agreements may cover support, certification, warranties, indemnity,
managed distribution, and lifecycle commitments. Availability and terms require
an explicit agreement; donations do not purchase those services or change the
open-source license.

## License

Anomalous is available under the [MIT License](LICENSE), copyright 2026 Nathan
Young. Separate enterprise agreements do not reduce the rights granted by MIT.
