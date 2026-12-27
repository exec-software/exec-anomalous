---
title: "Anomalous — Darwin Mach-O adapter and trap contract"
date: 2026-12-27
tags: [darwin, macos, mach-o, abi, x86-64, licensing]
status: host-only
---

# Darwin Mach-O adapter and trap contract

First work on macOS support. Nothing runs in a guest yet. This records an
inert host adapter for one thin x86-64 Mach-O image, the Darwin trap numbering
and return contract, and the standing rule the work sits under.

[Policy](../../docs/adr/0240-implement-restricted-foreign-abis-ourselves.md) ·
[Format](../../docs/adr/0241-admit-a-bounded-thin-mach-o-subset.md) ·
[Notices](../../notice.md)

## Why this is not Linux with different numbers

The working assumption going in was that the macOS ABI is close to the Linux
one. The harness is: the veil model in ADR 0053 transfers whole, the kernel
still treats foreign trap numbers as opaque, and Darling's own design — a
userspace server answering Mach IPC and Darwin calls — is independent evidence
that the shape is right. The ABI itself is not close, in five ways that each
change the work.

The return contract differs structurally. Linux returns a negative errno in
RAX. Darwin sets the **carry flag** and returns a *positive* errno, and several
BSD calls return a second value in RDX. A caller tests the carry flag in the
instruction after `syscall`, so delivering the errno without it is read as a
success that happens to be small.

The call number is not a number. Its top byte selects a class — 1 Mach, 2 BSD,
3 machdep, 4 diagnostic — and the number is the low 24 bits. The signed
low-32-bit normalization the Linux veil performs cannot tell Mach trap 31 from
BSD call 31, which are `mach_msg` and a BSD call respectively.

The interface is not a call table. Mach traps mostly bottom out in `mach_msg`,
so the working surface is MIG message traffic to servers. Nothing in Linux
corresponds to task, thread or host ports.

The binary format is Mach-O, and on current macOS `libSystem` is not a file at
all: it lives inside a multi-gibibyte dyld shared cache.

Apple's stable boundary is `libSystem`, not the trap table, and raw calls are
unsupported and do move. The Android checkpoints could pin `linker64` because
the Bionic-to-kernel boundary is a real contract. There is no equivalent here.

## What the kernel cannot currently say

The veil completion writes one register into the blocked caller
(`veil_application_runtime.rs:1070`) and never the caller's saved flags. Every
BSD failure and every two-value success is therefore inexpressible today.

The gap is in the completion protocol, not in what a caller may hold: the
permitted user flags mask, `0x250fd7` in `application_profile_runtime.rs:684`,
already admits the carry bit, along with PF, AF, ZF, SF, TF, IF, DF, OF, RF,
AC and ID. So a Darwin caller may legitimately carry it; the veil simply has no
way to ask for it.

`reply::fits_scalar_return` is false exactly when a reply needs the carry flag
or RDX, so this limit is a failing predicate rather than a comment that rots.
Closing it is a kernel boundary change and needs its own record.

## Reservation is not zero fill

`__PAGEZERO` declares `vmsize` `0x1_0000_0000` with no file bytes and no access
in either protection word. The first version of the adapter reported that as
zero fill, which would have told a loader to write four gibibytes of zeroes
before a Darwin program could start. A test caught it on the first run. The
plan now reports reserved bytes separately, and `segment::reservation` names
the case: address space withheld so a null dereference faults, never memory to
clear.

This is the first measurable difference from ELF that is not cosmetic. ELF has
no equivalent declaration.

## Admitted subset

Thin, little-endian, 64-bit, `CPU_TYPE_X86_64`, `MH_EXECUTE` or `MH_DYLINKER`,
at most eight segments. Each refusal is named rather than generic: a universal
archive is `fat_binary` so a caller selects a slice instead of assuming damage;
a big-endian image is refused rather than byte-swapped; another architecture
reports its CPU type, because arm64 is where macOS actually is and that
refusal should not look like corruption.

Geometry is checked against the file in hand — command alignment and bounds,
virtual room at least the file bytes, file extents inside the file, page-aligned
addresses, ascending non-overlapping segments, initial protection within
maximum, and exactly one entry inside an executable segment.

`LC_MAIN` is parsed but names a file offset that only a dynamic linker can
resolve once it has chosen a load address, so the first guest checkpoint should
use `LC_UNIXTHREAD`, which names an address directly.

## Provenance

Derived from published headers and SDK interface declarations plus measured
behaviour of real binaries, not from reading XNU implementation source. No
Apple source is present in this repository.

Three routes were checked and closed. Darling is GPLv3 and cannot enter an MIT
tree; it is prior art only. The published Darwin core is APSL 2.0, which is
GPL-incompatible and carries per-file source availability on external
deployment, so attribution alone does not permit inclusion. `libSystem` and the
shared cache are not redistributable under any license. Apple's publishing has
also degraded: releases stop at 26.5 while 26.7.3 shipped.

`notice.md` was widened from build-tool provenance into the project's
third-party notices file. It states in terms that credit does not discharge a
copyleft obligation, so it cannot later be mistaken for compliance.

## Checks

| Check | Result |
| --- | --- |
| `cargo check -p anomalous-macho-adapter` | pass |
| `cargo check -p anomalous-macho-adapter --features darwin_trap` | pass |
| `cargo test -p anomalous-macho-adapter --features darwin_trap` | pass, 34 tests |
| `cargo check -p xtask --tests` | pass |
| `cargo fmt --all --check` | pass |

Twenty-four tests cover the image geometry and its refusals; ten cover the trap
classes and the reply encodings. The crate is `no_std`, forbids unsafe code and
allocates nothing.

## Not done

No guest boot, no kernel change, no `xtask` inspection command, no fixture
builder, and no Apple binary has been read. The next step is a self-built
`LC_UNIXTHREAD` image issuing raw `write` and `exit` traps, which needs no
Apple bytes and exercises exactly the three new things: Mach-O load, class
decoding, and the carry-flag return. The completion widening must land before
a failing BSD call can be answered at all.
