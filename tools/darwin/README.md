# Darwin x86-64 checks

Use a Linux x86-64 host with the [Anomalous build prerequisites](../../readme.md)
and Python 3.11 or newer. Run from the repository root. **No Apple software,
hardware, SDK or binary is needed**, and none is used: the Mach-O image these
checks read is written by this project.

```sh
./djinn run -- darwin-image-inspect
```

This target also runs inside `./djinn check`, because it needs nothing that a
fresh clone does not already have.

## What it does

`cargo xtask darwin-fixture-build` writes a 403-byte thin x86-64 Mach-O: a
reserved `__PAGEZERO`, one read-execute `__TEXT` segment, and an
`LC_UNIXTHREAD` entry naming an address directly. Its only code is two raw BSD
traps — `write(1, message, 10)` then `exit(0)` — with no library and no dynamic
linker. The builder admits the image through the same reader a guest would use
before writing it out, so a builder that cannot satisfy the adapter fails
immediately.

`cargo xtask darwin-image-inspect` reads one image and prints an inert plan:
the segments with their protections, the entry, the bytes to copy, the bytes to
present as zero, and the address space merely reserved. It maps nothing,
relocates nothing, resolves nothing and runs nothing. `executed` and `admitted`
are both false.

```sh
work="$(mktemp -d)"
cargo xtask darwin-fixture-build "$work/fixture.macho"
cargo xtask darwin-image-inspect "$work/fixture.macho" | python3 -m json.tool
```

## Why an independent reader matters

Checking our writer with our own reader proves only that the two agree. When an
`llvm-readobj` is reachable — on `PATH`, or in the toolchain under
`ANDROID_NDK_HOME`, which ships one — the test compares every segment's
address, size, file extent and both protection words against that reader and
fails on any disagreement. Our report deliberately prints protections as
`r-x` and `---` so the two can be read side by side.

```sh
export ANDROID_NDK_HOME="$HOME/Android/Sdk/ndk/30.0.16248370"
./djinn run -- darwin-image-inspect
```

Without one the test prints an explicit skip and still runs every other check.
A skip is not a pass of the comparison and is reported as a skip.

## Universal archives

A Darwin binary taken from install media is usually universal: one container
holding a thin image per architecture. `darwin-image-inspect` reads the table
of contents, selects the x86-64 slice and reports the whole container, so a
reviewer sees what else was in the file and not only the part we read.

```json
"universal": {"wide": false, "selected": "x86_64",
              "architectures": [{"cpu_type": "0x1000007", "offset": 4096, ...},
                                {"cpu_type": "0x100000c", "offset": 8192, ...}]}
```

A thin image reports `"universal": null`. The archive header is always
big-endian whatever the slices are, which is the one place in this code where
byte order is not the host's. An archive carrying no slice we admit is refused
by name, as is one with two entries for the same architecture, since selection
would then be ambiguous.

A selected slice is still only bytes: it has to satisfy the same admission as
any thin image.

## What the image says about itself

Alongside the geometry, the report states the image's own claims: the dynamic
linker it asks for, the libraries it names in the order it names them, a shared
library's install name, the platform with its minimum OS and SDK, and the build
UUID.

```json
"identity": {"dylinker": "/usr/lib/dyld",
             "dylibs": ["/usr/lib/libSystem.B.dylib"],
             "build": {"platform": 1, "platform_name": "macos",
                       "min_os": "13.0.0", "sdk": "14.1.0",
                       "legacy_command": false},
             "uuid": "000102030405060708090a0b0c0d0e0f"}
```

These are claims, not credentials. Nothing is resolved, searched for or opened,
and a name never authenticates an image. An absent command reports `null`
rather than a default, because "not stated" and "stated as zero" are different
facts. The self-built fixture states none of this, which is itself checked: it
needs no linker and no library.

The older `LC_VERSION_MIN_MACOSX` is read as well as `LC_BUILD_VERSION`, since
an Intel-era binary may carry only the former. Where both appear the modern one
is taken and the legacy one is marked as superseded.

## Refusals

Each refusal is named rather than generic, and the test provokes each
separately: a universal archive, a big-endian image, another architecture, a
file that is not Mach-O at all, and a truncated file. The inspector also
refuses geometry that is not self-consistent with the file in hand —
unaligned or out-of-bounds load commands, virtual room smaller than the file
bytes it must hold, overlapping or out-of-order segments, initial protection
exceeding maximum protection, and an entry outside every executable segment.

`darwin-fixture-build` refuses an existing output path rather than overwriting
it.

## What this is not

This admits a program or a dynamic linker. It does not load, start or run
either, and it is not a macOS personality. A Darwin caller cannot yet be
answered at all: the veil completion writes one register and never the caller's
saved flags, so every BSD failure, which Darwin signals with the carry flag,
is currently inexpressible.

arm64 is refused. Current macOS is arm64e and this kernel has one
architecture, so an x86-64 fixture proves the mechanism on the architecture
Anomalous already runs. It is not a claim about where macOS is.

See [ADR 0240](../../docs/adr/0240-implement-restricted-foreign-abis-ourselves.md)
for the provenance rule, [ADR 0241](../../docs/adr/0241-admit-a-bounded-thin-mach-o-subset.md)
for the admitted subset, [the notices](../../notice.md) for credit and terms,
and the [adapter log](../../notebook/Development/2026-12-27%20Darwin%20Mach-O%20Adapter%20Log.md)
for the measurements.
