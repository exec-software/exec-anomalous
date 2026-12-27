# ADR 0241 — Admit a bounded thin Mach-O subset

- Status — Proposed; host adapter only, no guest execution
- Date — 2026-12-27
- Related decisions — [0008](0008-isolate-foreign-platform-compatibility.md), [0051](0051-prove-userspace-elf-loading-against-native.md), [0053](0053-prove-a-supervised-userspace-syscall-veil.md), [0212](0212-start-android-with-the-native-ndk.md) and [0240](0240-implement-restricted-foreign-abis-ourselves.md)

## Context

ADR 0240 settled that Anomalous implements restricted foreign interfaces
itself. A Darwin veil therefore needs its own reader for the format Darwin
programs arrive in, and that reader is the first thing anything else depends
on. The existing ELF adapter does not apply: Mach-O carries its geometry in
load commands rather than program headers, states position independence in the
header rather than through the image type, and can arrive as a universal
archive holding several architectures at once.

Mach-O is also much larger than any one veil needs. Admitting all of it would
mean accepting encodings that no measured proof covers, which is the opposite
of how the Linux and Android images were qualified.

## Decision

Add `anomalous-macho-adapter`, a `no_std` crate that forbids unsafe code and
performs no allocation, parallel in standing to `anomalous-elf-adapter`. It
reads one thin, little-endian, 64-bit image and returns an immutable
description of what loading that image would require. It maps nothing,
relocates nothing, resolves nothing and executes nothing. Admission is not
permission.

Admit only `MH_EXECUTE` and `MH_DYLINKER` for `CPU_TYPE_X86_64`, with at most
eight segments. Refuse everything else by a named reason rather than a generic
failure, because the reasons are not equivalent. A universal archive is
refused as `fat_binary`, so a caller learns to select a slice rather than
treating the file as damaged. A big-endian image is refused rather than
silently byte-swapped. Another architecture is refused with its CPU type
reported, since arm64 is where macOS actually is and the refusal should say so
rather than look like corruption.

Validate geometry against the file in hand: load commands eight-byte aligned
and inside the region the header reserved, virtual room never smaller than the
file bytes it must hold, file extents inside the file, segment addresses page
aligned, segments in ascending virtual order without overlap, initial
protection a subset of maximum protection, and exactly one entry point whose
address lies inside an executable segment.

Distinguish **reservation** from **zero fill**. A segment with no file bytes
and no access in either protection word, of which `__PAGEZERO` is the
canonical case, is address space withheld so that a null dereference faults.
It is not memory to clear. The plan reports reserved bytes separately from
zeroed bytes. Conflating them would instruct a loader to write four gibibytes
of zeroes before a Darwin program could start, and the first version of this
adapter did exactly that until a test caught it.

Add `darwin_trap`, behind its own feature, for the trap numbering and the
return contract. A Darwin selector carries a class in its top byte and the
call number in the low 24 bits, so the signed low-32-bit normalization the
Linux veil performs under ADR 0053 is wrong here: it cannot distinguish Mach
trap 31 from BSD call 31. Selectors with any bit set above the low 32 are
refused rather than masked, because such a value is not a Darwin call.

Model the reply as a sum type rather than a scalar, because the classes do not
agree. The BSD class reports failure with the carry flag and a *positive*
errno in RAX, and several of its calls return a second value in RDX. The Mach
class uses neither: it returns `kern_return_t` in RAX and leaves flags alone.
The type carries a `fits_scalar_return` predicate that is false exactly when a
reply needs the carry flag or a second register, so the present limit is tested
rather than remembered.

Implement from published headers and SDK interface declarations together with
measured behaviour, per ADR 0240. No Apple source is transcribed and none is
present in this repository.

Write the fixture rather than obtain one. `cargo xtask darwin-fixture-build`
emits a thin x86-64 image whose only code is two raw BSD traps, so the first
Darwin checkpoint needs no Apple software, hardware, SDK or binary at all and
is reproducible by anyone with a clone. The builder admits the image through
the same reader a guest would use before writing it, so a builder that cannot
satisfy the adapter fails at once.

**Check the reader against an independent reader.** A fixture we wrote, read
back by a parser we wrote, demonstrates only that the two agree with each
other. Where an `llvm-readobj` is reachable, `./djinn run -- darwin-image-inspect`
compares every segment's address, size, file extent and both protection words
against it and fails on any disagreement. The inspector prints protections as
`r-x` and `---` precisely so the two reports can be read side by side. Where no
such reader is present the comparison is reported as skipped, never as passed.

## Alternatives

- Widening the ELF adapter would put two unrelated geometries behind one set
  of invariants and weaken the qualified ANEL profile for no gain.
- Accepting universal archives inside `inspect` would make the admitted
  architecture depend on a selection step that nothing has reviewed. The caller
  selects the slice, through the separate `universal` module described below.
- Returning a single scalar reply and encoding failure as a negative value, as
  Linux does, would be a quiet mistranslation: a Darwin caller tests the carry
  flag immediately after `syscall`, so an errno delivered without it reads as a
  successful result that happens to be small.

## Consequences

This admits a program or a dynamic linker. It does not load, start, or
otherwise run either, and it is not a Darwin personality.

Nothing in the kernel changes. The carry-flag gap is now stated and tested but
not closed: the veil completion under ADR 0053 writes exactly one register and
never the caller's saved flags, so every BSD failure and every two-value
success remains inexpressible. Closing it is a kernel boundary change and needs
its own record. The permitted user flags mask already includes the carry bit,
so the gap is in the completion protocol rather than in what a caller may hold.

`LC_MAIN` is parsed but names a file offset, which only a dynamic linker can
turn into an address once it has chosen a load address. An image using it
cannot be started by this adapter alone, and the first guest checkpoint should
therefore use `LC_UNIXTHREAD`, which names an address directly.

arm64 is refused. Current macOS is arm64e with pointer authentication and this
kernel has one architecture, so an x86-64 first checkpoint targets the slice
Apple is retiring. That is a deliberate choice to prove the mechanism on the
architecture Anomalous already runs, not a claim about where macOS is.

The selector `inspect` presumes is now written. `universal` reads the table of
contents of a universal archive and borrows the bytes of one architecture; a
thin image never passes through it, and a selected slice still has to satisfy
`inspect` on its own. A binary taken from install media is usually universal, so
refusing one with no way to pick a slice would have refused the real inputs ADR
0240 contemplates.

The archive header is **always big-endian**, whatever the slices inside it are.
That is the only place in the crate where byte order is not the host's, and
reading it the wrong way yields implausible offsets rather than an obvious
failure, so it is read explicitly and tested explicitly: the suite asserts that
a byte-swapped count and a byte-swapped offset are both refused.

Holding a parsed archive proves every slice lies inside the file, that no slice
overlaps another or the table describing it, that each slice sits on the
boundary it declares, and that each architecture appears once, so selection is
never ambiguous. An archive with no slice we admit is refused by name rather
than silently yielding nothing.

Report what the image says about itself, separately from its geometry. A
`identity` module reads the dynamic linker path, the libraries named and their
order, the install name of a shared library, the platform with its minimum OS
and SDK, and the build UUID. It is kept apart from the geometry for the reason
the ELF adapter keeps the Android profile apart from the shared layout: a
loader needs the geometry, a reviewer needs this, and neither authenticates an
image. A name is a claim the image makes about itself, never a credential, and
nothing is resolved, searched for or opened.

An absent command reports null rather than a default, because "not stated" and
"stated as zero" are different facts about a binary. Two commands claiming one
piece of identity are refused, since a reviewer cannot be shown two answers.
The older `LC_VERSION_MIN_MACOSX` is read as well as `LC_BUILD_VERSION`,
because an Intel-era binary may carry only the former; where both appear the
modern one is taken and the legacy one marked as superseded.

Platform numbering was confirmed against an independent implementation rather
than from memory: each value was encoded into a build-version command and
`llvm-readobj` was asked what it decoded, which also confirmed the field order
of both version commands and the packing of an `X.Y.Z` version word. The test
pins those names with that provenance recorded. An unrecognised platform number
reports unknown rather than a guess, because the list grows.

The adapter is reachable from a fresh clone: `darwin-image-inspect` runs inside
`./djinn check` because it needs nothing a clone does not already have. The
independent comparison is the part that can be skipped, and the first run of it
agreed with `llvm-readobj` on both segments of the fixture, field for field.

Chained fixups and the dyld shared cache are recognised but not interpreted.
The cache in particular means a modern Darwin program's libraries are not
files, which bears on how far a veil can go before ADR 0240's own
implementation requirement becomes the only route.
