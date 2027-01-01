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
[NIL Framework at 22516aa](https://github.com/exec-software/exec-nilf/tree/22516aada30733d39dea3384dc9e6ff7d815e7b9).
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
  startup contract. The independent Darwin dimension also uses the
  [write](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/write.2.html)
  and [_exit](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/_exit.2.html)
  manual pages and the [errno interface](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/bsd/sys/errno.h).
  Anomalous includes no APSL-covered file. The APSL is
  GPL-incompatible and carries per-file source availability on external
  deployment, so inclusion is not available to an MIT distribution by
  attribution alone.
- **The Android Open Source Project, Bionic** — Apache License 2.0; the
  reference for the Android linker and C library interfaces.
- **Microsoft, Windows** — the published PE format, x64 calling convention
  and Win32 console interfaces are the reference for the Windows guest.
  Anomalous supplies its own binding; no Windows DLL, Wine implementation
  or Microsoft source is present.

## Windows x64 test references

The [console experiment](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/e172997efb690b29bed67e327a7a466a1326f0d3/README.md) uses Microsoft's
published [PE format](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format),
[x64 calling convention](https://learn.microsoft.com/en-us/cpp/build/x64-calling-convention),
[GetStdHandle](https://learn.microsoft.com/en-us/windows/console/getstdhandle),
[WriteFile](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-writefile),
[named pipe modes](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-type-read-and-wait-modes),
[CloseHandle](https://learn.microsoft.com/en-us/windows/win32/api/handleapi/nf-handleapi-closehandle)
and [GetLastError](https://learn.microsoft.com/en-us/windows/win32/api/errhandlingapi/nf-errhandlingapi-getlasterror)
interfaces, along with the [system error codes](https://learn.microsoft.com/en-us/windows/win32/debug/system-error-codes--0-499-). The [LLVM project](https://llvm.org/) supplies the external
compiler and linker. The [Wine project and its contributors](https://www.winehq.org/)
provide the optional host comparison. The guest uses Anomalous's own
binding. No Windows DLL, Wine implementation or third-party source is
included in this experiment.

The [GetKey test](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/e172997efb690b29bed67e327a7a466a1326f0d3/README.md#run-getkey) uses the
[GetKey x64 utility by Olof Lagerkvist, LTR Data](https://www.ltr-data.se/opencode.html/#CmdUtils).
The opt-in driver obtains the [2016-02-21 distribution](https://static.ltr-data.se/files/win64/getkey64.zip)
from its publisher or reads the operator's own copy. The executable and
generated images containing its code stay local. They are outside the
repository's MIT license. Consult the publisher's terms before redistribution.

The [text filter proof](https://github.com/exec-software/exec-anomalous-tools-windows-x64/blob/e172997efb690b29bed67e327a7a466a1326f0d3/README.md#run-rot13) uses
LTR Data's `rot13.exe` from the [x64 utilities archive](https://static.ltr-data.se/files/win64/exefiles.zip).
The driver downloads it separately or reads a local copy. The archive
and utility are outside this repository and its license. The filter uses
the zero-duration case of [Sleep](https://learn.microsoft.com/en-us/windows/win32/api/synchapi/nf-synchapi-sleep).

The guest implements a narrow subset of Microsoft's
[SetConsoleMode](https://learn.microsoft.com/en-us/windows/console/setconsolemode),
[ReadFile](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-readfile)
and [ExitProcess](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-exitprocess)
interfaces in addition to the two console imports above.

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
Microsoft and Windows are trademarks of Microsoft Corporation.
These names identify the interfaces Anomalous targets. No endorsement,
affiliation or certification by any of these parties is claimed, and none
exists.

## Reporting an omission

If work of yours is relied on here and is not credited, or is credited
incorrectly, please open an issue or follow [SECURITY.md](SECURITY.md) for a
private channel. Corrections are treated as defects.
