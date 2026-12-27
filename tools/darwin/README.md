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
