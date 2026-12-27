# Third-party notices

Copyright MMVIII - MMXXVI Execute Software. All rights reserved.

Anomalous is distributed under the [MIT license](LICENSE). This file records
the third-party work Anomalous depends on or learns from, and the terms that
come with it. [AUTHORS.md](AUTHORS.md) records project credit and adds no
conditions to the license; this file is where external conditions are stated.

Credit and license compliance are different things. Naming a project here
discharges an attribution requirement. It does not discharge a copyleft or
source-availability requirement, and nothing here should be read as claiming
that it does. Where a component's terms cannot be met by attribution,
Anomalous does not include that component and implements the interface itself.
See [ADR 0240](docs/adr/0240-implement-restricted-foreign-abis-ourselves.md).

## Build tools

The Djinn command line and project standards are adapted
from the [Execute Starter Kit at 610ead3](https://github.com/exec-software/exec/tree/610ead39ee131492a4c01c27546c0d43852876f5).
The workspace model draws on Execute Software’s Nora project. The bundled
Linux executable includes the Matrix runtime from the
[NIL Framework at 22516aa](https://github.com/exec-software/exec-nil-framework/tree/22516aada30733d39dea3384dc9e6ff7d815e7b9).
These components share the [MIT license](LICENSE).

The repository contains the [Djinn source](.execute/djinn/code/) and
[rebuild instructions](docs/djinn.md). Gitleaks and Ruff are optional
downloads during setup and retain their respective upstream licenses.

`grimoire/effigy` and `grimoire/matrix` are Execute Software repositories
pinned as submodules and carry their own records.

## Crates fetched for host tools and tests

No third-party source is vendored into this repository. The host tools and
tests fetch the following crates through Cargo; they are not redistributed in
this tree. Versions are those pinned in `Cargo.lock`.

| Crate | Version | License |
| --- | --- | --- |
| `block-buffer` | 0.10.4 | MIT OR Apache-2.0 |
| `cfg-if` | 1.0.5 | MIT OR Apache-2.0 |
| `cpufeatures` | 0.2.17 | MIT OR Apache-2.0 |
| `crypto-common` | 0.1.7 | MIT OR Apache-2.0 |
| `digest` | 0.10.7 | MIT OR Apache-2.0 |
| `generic-array` | 0.14.7 | MIT |
| `libc` | 0.2.191 | MIT OR Apache-2.0 |
| `sha2` | 0.10.9 | MIT OR Apache-2.0 |
| `typenum` | 1.20.1 | MIT OR Apache-2.0 |
| `version_check` | 0.9.5 | MIT OR Apache-2.0 |

The Rust toolchain, QEMU, binutils and the other prerequisites in the
[readme](readme.md) carry their own terms and are not redistributed here.

## Interfaces and documentation relied on

Anomalous implements foreign application binary interfaces itself. The projects
below are the published reference for those interfaces. Their code is **not**
present in this repository, and none of it was transcribed into an Anomalous
implementation.

- **The Linux kernel** — the system call interface the Linux veil answers.
- **Apple, Darwin** — XNU, dyld and Libc, published under the Apple Public
  Source License 2.0, together with the macOS SDK headers, are the reference
  for the Mach-O format, the Mach and BSD trap interfaces and the Darwin
  startup contract. Anomalous includes no APSL-covered file. The APSL is
  GPL-incompatible and carries per-file source availability on external
  deployment, so inclusion is not available to an MIT distribution by
  attribution alone.
- **The Android Open Source Project, Bionic** — Apache License 2.0; the
  reference for the Android linker and C library interfaces.

## Prior art read but not used

- **[Darling](https://github.com/darlinghq/darling)** — a Darwin and macOS
  compatibility layer for Linux, licensed GPLv3. Darling is a valuable
  description of the problem, and its userspace-server design independently
  supports the approach in
  [ADR 0053](docs/adr/0053-prove-a-supervised-userspace-syscall-veil.md). No
  Darling code is used, adapted, or permitted in this repository.

## Trademarks

Apple, macOS, Darwin and Mach are trademarks of Apple Inc. Android is a
trademark of Google LLC. Linux is a registered trademark of Linus Torvalds.
These names identify the interfaces Anomalous targets. No endorsement,
affiliation or certification by any of these parties is claimed, and none
exists.

## Reporting an omission

If work of yours is relied on here and is not credited, or is credited
incorrectly, please open an issue or follow [SECURITY.md](SECURITY.md) for a
private channel. Corrections are treated as defects.
