---
title: "Anomalous — Darwin Mach-O adapter and trap contract"
date: 2026-12-27
tags: [darwin, macos, mach-o, abi, x86-64, licensing]
status: dynamic-guest
---

# Darwin Mach-O adapter and trap contract

The first checkpoint on December 27 covered an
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

## Universal archives, so real inputs can be read at all

Refusing a universal archive with no way to pick a slice refuses the real
inputs: a Darwin binary from install media is usually one container holding a
thin image per architecture. `universal` now reads the table of contents and
borrows one architecture's bytes. A thin image never passes through it, and a
selected slice still has to satisfy the same admission.

The archive header is **always big-endian**, whatever the slices inside it are.
This is the only place in the crate where byte order is not the host's, and
getting it wrong yields implausible offsets rather than an obvious failure, so
the suite asserts that a byte-swapped count and a byte-swapped offset are both
refused. Written the wrong way round, a count of two reads as 33,554,432
architectures.

An archive proves, once parsed, that every slice is inside the file, that none
overlaps another or the table describing it, that each sits on the boundary it
declares, and that each architecture appears once. Ambiguous selection is not
possible, and an absent architecture is named rather than silently yielding
nothing.

`llvm-readobj` corroborates the writer as well as the reader: given an archive
built by the test, it locates the Mach-O at exactly the declared offset and
reports the same header as the thin fixture — Magic64, X86-64, Executable,
three load commands.

Not done here: the dynamic linker path, the dylib install names,
`LC_BUILD_VERSION` and `LC_UUID` are not yet reported as identity facts, which
is what a reviewer will want from a real binary. That needs a lifetime on the
plan and is a separate slice.

## What the image says about itself

A reviewer handed a real binary wants its identity, not only its shape. The
`identity` module reads the dynamic linker path, the libraries named and their
order, a shared library's install name, the platform with its minimum OS and
SDK, and the build UUID. It is kept apart from the geometry the way the ELF
adapter keeps the Android profile apart from the shared layout, which also
avoided putting a lifetime on the plan.

An absent command reports null rather than a default: "not stated" and "stated
as zero" are different facts about a binary. The older
`LC_VERSION_MIN_MACOSX` is read as well as `LC_BUILD_VERSION`, because an
Intel-era binary may carry only the former; where both appear the modern one
wins and the legacy one is marked superseded.

End to end on a synthetic dynamic image, reported without any Apple input:

```json
"identity": {"dylinker": "/usr/lib/dyld",
             "dylibs": ["/usr/lib/libSystem.B.dylib"],
             "build": {"platform": 1, "platform_name": "macos",
                       "min_os": "13.0.0", "sdk": "14.1.0",
                       "legacy_command": false},
             "uuid": "000102030405060708090a0b0c0d0e0f"},
"entry": {"kind": "main", "file_offset": 336,
          "resolved_by": "dynamic linker"}
```

`LC_MAIN` names a file offset no one but a dynamic linker can turn into an
address, so the report says who resolves it instead of inventing one.

## Into the kernel: a personality, not a mode

The guest path starts here, and the shape was decided by reading rather than
assumed. Android reached its checkpoint as a 143-line observer *inside*
`linux_loader_entry_runtime`, because Android is Linux at the trap boundary.
Darwin is not, so it goes beside Linux instead of inside it (ADR 0259).

Reading for the seam found it already in the right place and narrower than
feared:

- `artifact.linux` is a `bool`, but all twelve use sites are the same predicate
  — foreign application rather than native loader — and the field is already
  `#[cfg(feature = "linux_application_test")]`. Because Darwin features do not
  enable that one, the field and its sites simply do not compile into a Darwin
  kernel. **No widening of the Linux path is needed at all.** That is the
  concrete payoff of "alongside": the Linux proofs are untouched.
- `linux_syscall.rs` says in its own header that it is "feature-private
  long-mode SYSCALL entry ownership, not Linux service policy". A Darwin caller
  on x86-64 issues the same instruction and arrives the same way, so the entry
  is reused as it stands. The name is history, not meaning.
- `application_profile_runtime.rs` already permits the carry flag in its user
  flags mask, so ADR 0242 needs no privilege decision changed.

### What landed

`darwin_application_fixture.rs`, beside `linux_tls_fixture.rs` and following
its pattern: pure expectations, no hardware, all of it checked on the host.
It answers two questions.

*What can this kernel actually enter?* `entry_for` takes the segments and the
entry and either answers the instruction pointer or names a refusal:
`entry_needs_linker` for an `LC_MAIN` offset nothing here can resolve,
`entry_not_executable`, `unaligned`, `outside_user_space`, `stack_overlap`,
`stack_unusable`, `reservation_displaced`. It takes segments rather than a
`load_plan` so the adapter needs no constructor existing only for a test.

*What is the first trap?* `held_trap` admits a BSD write to standard output
with a bounded count and nothing in the registers Darwin does not use, and
refuses a Mach trap and the bare Linux number — the class byte is what tells
the last two apart on x86-64, and a test pins that.

A real constraint surfaced immediately. This kernel places native code at
`user_code_base` 0x400000, while a stock Darwin `__TEXT` sits at 0x1_0000_0000
because `__PAGEZERO` withholds the first four gibibytes. An `LC_UNIXTHREAD`
entry is absolute, so the image cannot be slid to suit the kernel; the kernel
has to host the addresses the image names. The fixture encodes that rather
than leaving it to be discovered during a boot.

### A gap in the suite, found by looking

`anomalous-macho-adapter` appeared **nowhere** in the check script. Its unit
tests had never run inside `./djinn check` — the earlier green runs exercised
the adapter only indirectly, through the `darwin-image-inspect` Python target.
True as reported, but thinner than it sounded. The adapter now has the same
coverage the ELF adapter has: tests at each feature, and host and guest lints
at each feature. The kernel's Darwin personality is tested too, which needs its
own line because the feature is exclusive and the module does not compile
without it.

Checked that the Darwin tests *ran* rather than trusting a green total: 756
kernel tests without the feature and 776 with it, and all eleven named in the
output. This crate is exactly where a check is not coverage.

## The veil, in Ny

ADR 0259 said the Darwin veil waits on a NIL slice rather than being written
twice in Rust. That slice landed (`exec-nil-framework` NIL-0040), so the veil
is now written in the language the project says it should be.

`vessels/darwin-veil/darwin_veil.ny` carries the call policy: the
selector decode, the class table, and the ADR 0242 failure shape — carry set
with a positive errno, not Linux's negative return. It compiles through the
exact vessel pipeline the kernel's user window requires (`--unmanaged
--freestanding --no-red-zone --code-model large`) to a 7.5 KiB object
exporting `__ny_entry`, importing three host symbols and six `nyrt_*` names,
and **no libc name at all**. That last part is the whole point: a vessel that
needs a libc symbol cannot be linked into the user window, so compiling was
never the bar.

### A table of cases found a real bug

Fourteen cases run through the interpreter, each with the outcome it must
answer. One disagreed on the first run: the bare Linux `write` number `4`,
whose class byte is zero, came back `retired` where the verified Rust
`classify` answers `None`.

That mattered more than it looks. On x86-64 the class byte is the *only* thing
distinguishing a Darwin BSD call from a Linux syscall number. Answering
`retired` for an undefined class would hide a misrouted Linux caller behind the
same answer as a Mach trap we decline to serve, and those need different
diagnoses. The policy now separates them: an undefined class is `malformed`,
while `retired` means a *defined* class whose call this policy does not
implement. All fourteen agree, and the Ny policy now matches the Rust
`classify` on all three malformed conditions — high bits set, a zero call
number, and a class outside one through four.

Inspection would not have caught that. The table did.

### Checked both ways round

The test provokes the failure as well as the success: breaking one comparison
in the policy makes it report `write to standard output: expected outcome 0,
policy answered 1` rather than passing quietly. Without the optional Ny runtime
it skips with a named message instead of being silently green.

### Held back deliberately

Only `EBADF` (9) appears, which POSIX mandates identically on every Unix.
Darwin's own errno values are not here — `ENOSYS` is 78 on Darwin against 38 on
Linux, from memory, and memory is exactly what this log keeps finding to be
insufficient. There is no local oracle for Apple's errno table the way
`llvm-readobj` served for the Mach-O constants, so they stay out until there
is one.

Not done: the vessel has no `entry.S` or linker script yet, and nothing
delivers it to a guest. That is the artifact build and kernel integration, a
separate slice. What exists is the policy, proved on the host.

### An incidental finding

`class` is a reserved word in Ny, so `let class: i64` fails to parse with
"Expected variable name after 'let'". Worth knowing when the obvious name for
a field in an ABI decoder is the one the language has taken.

## Numbers checked against the published table

The BSD numbers were first written from memory, which is not good enough for
constants that ship. Read back from the published number table: `exit` 1,
`read` 3, `write` 4, `open` 5, `close` 6, `mmap` 197. All six were already
correct. Entry 71 is also spelled `mmap` there but is the retired 4.3BSD call
and resolves to `nosys`; the comment now says so, so nobody revives it.

One asymmetry worth carrying forward: the class prefix is **x86-64 only**. An
arm64 Darwin caller passes the bare BSD number with no class in the top byte.
Nothing in `darwin_trap` transfers to arm64 unchanged, and it now says so at
the module and at `unix_selector`.

The published trap table is also not dense. Index 30 sits unused between
`host_self_trap` (29) and `mach_msg_trap` (31). `classify` accepts any non-zero
number in the Mach class and leaves validity to the veil, which is the right
split since the kernel holds no table of foreign calls, but it means a
recognised class is not a recognised trap.

### A better method than fetching headers

The load-command values came back from the published header verbatim and all
matched. The fetch truncated before the platform constants and the two version
structs, so those were unverified, and shipping them on memory after saying
memory is not good enough would have been incoherent.

So they were checked locally against an independent implementation instead,
which is stronger: all ten platform values were encoded into build-version
commands and `llvm-readobj` was asked what it decoded. It returned `macos`,
`ios`, `tvos`, `watchos`, `bridgeos`, `macCatalyst`, `iossimulator`,
`tvossimulator`, `watchossimulator` and `driverkit` for 1 through 10. That one
experiment also confirmed the field order of `build_version_command` and the
`X.Y.Z` packing, since the reader recovered 13.0 and 14.1 from exactly the
offsets written. A second fixture confirmed `version_min_command` the same way,
reading back 10.15.6 and 10.15.

Craft a fixture, ask an independent implementation what it sees. That is worth
reusing wherever a foreign constant is load-bearing.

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

## The fixture, and checking ourselves against someone else

`cargo xtask darwin-fixture-build` writes a 403-byte thin image: a reserved
`__PAGEZERO`, one read-execute `__TEXT`, and an `LC_UNIXTHREAD` entry at
`0x100000168`. Its only code is `write(1, "anomalous\n", 10)` then `exit(0)`,
as two raw BSD traps with no library and no dynamic linker. No Apple software,
hardware, SDK or binary is involved. The builder admits the image through the
adapter before writing it, so the two cannot drift apart silently.

A fixture we wrote, read back by a parser we wrote, proves only that the two
agree with each other. The NDK's LLVM ships `llvm-readobj`, `llvm-objdump` and
`ld64.lld`, so an independent Mach-O reader is already within reach of a host
set up for the Android checks. `./djinn run -- darwin-image-inspect` compares
every segment's address, size, file extent and both protection words against
it. The first run agreed on both segments, field for field:

| Field | Ours | `llvm-readobj` |
| --- | --- | --- |
| `__PAGEZERO` vmaddr/vmsize | `0x0` / `0x100000000` | `0x0` / `0x100000000` |
| `__PAGEZERO` maxprot/initprot | `---` / `---` | `---` / `---` |
| `__TEXT` vmaddr/vmsize | `0x100000000` / `0x1000` | `0x100000000` / `0x1000` |
| `__TEXT` fileoff/filesize | 0 / 403 | 0 / 403 |
| `__TEXT` maxprot/initprot | `r-x` / `r-x` | `r-x` / `r-x` |
| Header | Magic64, X86-64, Executable, 3 commands | same |

The protections are printed in `llvm-readobj`'s own notation so the two reports
can be read side by side. That `__PAGEZERO` prints as `---` in both is the
independent corroboration of the reservation finding above. Where no such
reader is present the comparison reports a skip, never a pass.

GNU `objdump` confirms the entry code separately: `mov $0x2000004,%eax` with
descriptor 1, a RIP-relative `lea` resolving to `0x100000189` where the message
begins, a length of 10, `syscall`, then `mov $0x2000001,%eax`, `xor %edi,%edi`,
`syscall`.

Note the image does **not** set `MH_PIE`. An `LC_UNIXTHREAD` entry names an
absolute address, so a loader that slid the image would send control somewhere
else entirely. The first draft set the flag anyway; it is wrong and is now
asserted against.

## Checks

| Check | Result |
| --- | --- |
| `cargo test -p anomalous-macho-adapter --features darwin_trap` | pass, 34 tests |
| `cargo test -p xtask darwin` | pass, 7 tests |
| `python3 -B tools/test_djinn_targets.py` | pass, 10 tests |
| `./djinn run -- darwin-image-inspect` | pass, 2 segments agreed with `llvm-readobj` |
| same, with no independent reader reachable | pass, comparison reported as skipped |
| `cargo check -p xtask` | pass |
| `cargo fmt --all --check` | pass |
| `cargo clippy --package anomalous-macho-adapter --all-targets --features darwin_trap -- -D warnings` | pass |
| `cargo clippy --package xtask --all-targets -- -D warnings` | pass |
| `cargo test -p anomalous-macho-adapter --features darwin_trap` | pass, 58 tests |
| `./djinn check` on the settled tree | **pass, exit 0**, 129,865 lines |
| `cargo test -p kernel --lib --features darwin_application_test` | pass, 776 tests, 11 of them Darwin |
| `cargo test -p kernel --lib` (no feature) | pass, 756 tests, no Darwin module |
| `./djinn run -- darwin-veil-policy` | pass, 14 outcomes and a clean import surface |
| `./djinn check` on the new SDK generation | **pass, exit 0**, 130,024 lines |
| `./djinn run -- oculus-all-smoke` | pass, after linking `runtime/` |

The first full `./djinn check` failed here, not in the guest: clippy's
`manual_is_multiple_of` rejected two alignment tests written as `% n != 0`.
A plain `cargo check` does not run clippy and said nothing. Both are now
`is_multiple_of`, which reads better anyway. Clippy later caught two unused
test constants in the universal module the same way.

The second run failed only at `oculus-all-smoke`, for want of
`runtime/nilcompiler`. `runtime/` is a locally provisioned SDK generation,
gitignored, so a fresh worktree has none; the requirement is documented in the
readme but satisfying it in a second worktree is not. Linking the main
checkout's copy fixes it, and that step then passes. Nothing in it touches
this work.

Twenty-four adapter tests cover the image geometry and its refusals, ten the
trap classes and reply encodings, and seven the fixture: byte stability, the
entry landing past the load commands, both embedded traps decoding to the BSD
class, the RIP-relative displacement landing exactly on the message, and the
declared length matching it. The crate is `no_std`, forbids unsafe code and
allocates nothing.

## December 28 — first guest run

The same 403-byte file now runs from its declared thread entry. Its SHA-256
is `76032087260a25c47be9ccfec722ae3ad7a1d79bc47174170c3b8857074c2caa`.
The host file utility recognized a Mach-O 64-bit x86_64 executable and
LLVM independently agreed with both segments. The separate policy check
passed all 14 cases. The linked Ny object has ten allowed imports, including
the new terminal exit binding.

| QEMU accelerator and CPU | RAM | Free frames at boot | BSD write | Exit | Cleanup |
| --- | ---: | ---: | ---: | ---: | --- |
| TCG, Nehalem | 96 MiB | 24,167 | 10 | 0 | restored |
| TCG, Nehalem | 320 MiB | 81,511 | 10 | 0 | restored |
| KVM, host | 96 MiB | 24,167 | 10 | 0 | restored |
| KVM, host | 320 MiB | 81,511 | 10 | 0 | restored |

The first trap carried selector `0x2000004`, fd 1 and pointer
`0x100000189`. The Ny service replied with RAX 10, RDX 0 and carry clear.
The retained buffer was `616e6f6d616c6f75730a` (`anomalous` plus newline).
The caller resumed at `0x100000180` and trapped with selector `0x2000001`
and status zero. All four runs returned QEMU debug-exit status 33 and
passed the same transcript verifier.

KVM with the Nehalem model on this AMD host stopped at the existing
`application_cpu_amd_error_pointers` check before entry. Using the host
CPU exposed the required capability. The admission rule is unchanged.

Before extraction, the Darwin kernel configuration passed 810 host tests, including 19
matching `darwin`. The full xtask run uncovered eleven older selections that
still claimed an image when paired with the new feature. The affected
selectors now decline Darwin combinations. All 613 xtask tests passed,
including 15 in the Darwin modules. Both the Linux application and the
supervised veil passed their two-size QEMU checks.

## Source unit migration

The parent now selects the Mach-O adapter in `crates/macho-adapter`
at `v1-rc.1`. The updated Ny service in `vessels/darwin-veil` and the
suite in `tools/darwin` are separate `v1-rc.2` candidates. Setup and
verification covered all 51 public units. The split configuration passed
812 host kernel tests and 15 Darwin xtask tests. The existing guest SDK
matched all five pins. The independent NIL checkout at `0e84b4e` passed
online and offline setup for 21 units, and its 16 freestanding runtime
checks passed against the installed guest SDK.

At this checkpoint the caller had yet to branch on a live failure. The
[guest design](../../docs/adr/0308-run-a-static-darwin-program-through-a-ny-veil.md)
keeps this program fixed and the [run guide](https://github.com/exec-software/exec-anomalous-tools-darwin/blob/5601f48409804957a52a29b979b703dd69673153/README.md)
documents the build and replay commands.

## The caller checks both BSD replies (2026-12-28)

[ADR 0309](../../docs/adr/0309-check-darwin-bsd-replies-in-the-caller.md)
extends the fixture to 446 bytes. Its SHA-256 is
`e417c10b326f8d88a9a75be9b41a1368a11c53e8ca1c85c63008feddac246e03`.
The GNU assembler reference matched the 76 bytes of code and ten bytes
of data. LLVM agreed on both segment descriptions. The host checked 15
Ny policy cases and ten imports. The kernel with the Darwin feature
passed 816 tests and the Darwin xtask modules passed 14.

The first version treated the empty secondary slot on a failed native
completion as a zero value for RDX. The [x86-64 BSD return path](https://github.com/apple-oss-distributions/xnu/blob/f6217f891ac0bb64f3d375211650a4c1ff8ca1ea/bsd/dev/i386/systemcalls.c#L383-L411)
leaves the original register intact on error. The revised guest reuses
that count directly, removing the second load of EDX.

The caller cleared carry and tried descriptor -1. It observed
`(9, 10, 1)` in RAX, RDX and CF. No bytes were accepted. The caller kept
RSI at `0x1000001b4`, set carry and retried on descriptor 1. That reply
was `(10, 0, 0)`. Each boot reported one line, status zero and restored
resources. The 96 and 320 MiB runs reported 24,166 and 81,510 free frames
respectively on both TCG (Nehalem) and KVM (host CPU).

For an independent check after IRETQ, GDB stopped a fresh TCG guest at
each return address in ring three. Both unmodified runs succeeded.
Flipping carry, adding 2^32 to RAX or setting bit 32 in RDX on either
return produced six vector 6 faults at `0x1000001b2`. Clearing RDX on
the first return also trapped. None of these seven runs reported success.
The disk and code were identical in all runs.

The parent pins [tools](https://github.com/exec-software/exec-anomalous-tools-darwin/blob/6185e6610318c714295665de7a0156e5f7b68fb4/README.md) at `v1-rc.4`
and [veil](https://github.com/exec-software/exec-anomalous-vessels-darwin-veil/blob/321999e9ec04a32c478c12a4feb7c7ff2a7a5ba8/readme.md)
at `v1-rc.3`. All five guest SDK hashes matched. A separate NIL checkout
at `ef38b5d` verified its 21 units online and offline and packaged all 21
source archives. The guest SDK stays at its existing generation.

## 2026-12-28 — First static Darwin library caller

The [Darwin dimension](https://github.com/exec-software/exec-anomalous-grimoire-darwin/tree/39584df5a9b031558d2ced2c555e114ffb97df0e)
ships the Ny result function and x86-64 bindings together. The archive
has one external data dependency, the caller's errno slot. The caller
imports three library functions and contains no syscall. Its Mach-O
SHA-256 is `a503582eb0e7c9244d04f88f9ab79f635d1253d6e02eafeada67ae59b3a10449`.
The pinned compiler and the [NIL-0236 assembler](https://github.com/exec-software/exec-nilf/commit/4be8eb5e6a2621c97211e92e3691c37daef4379a)
produced a 54-byte function. A Linux harness verified its result above
4 GiB, error and retry with guards on both sides of the slot.

QEMU TCG (Nehalem) and KVM (host) each reported 24,165 and 81,509 free
frames at 96 and 320 MiB. The invalid descriptor emitted no bytes.
The library converted positive 9 and carry into a signed -1 with errno
9. The retry wrote `anomalous` and a newline, returned 10 and preserved
errno. Both tasks retired and accounting returned to its initial state.
The old 446-byte image also passed, and neither verifier accepted the
other profile's transcript.

GDB stopped fresh TCG guests immediately after each library return at
`0x10000019a` and `0x1000001cc`. Both untouched runs passed. Toggling
bit 32 of the result, clearing errno or clearing the saved pointer at
either return made the caller fault at `0x1000001f8`. Clearing the guard
after the retry produced the same fault. All seven changed runs stopped
without a pass record. The disk and executable stayed identical.

The [Dimension kit](https://github.com/exec-software/exec-anomalous-dimension/commit/99369ad68112ac3aaf28549eae61a2432e28a16b)
checks the C declarations and the x86-64 Mach-O import names. Running
a caller compiled from that header, selecting storage for another
thread and resolving dynamic imports remain open.

## 2026-12-28 — The public C11 consumer

[Anomalous](https://github.com/exec-software/exec-anomalous/commit/1e4631916b5881b87289334af9d03263155ea003)
compiled the [Dimension client](https://github.com/exec-software/exec-anomalous-dimension/blob/fa3b8a3516798589b028517a5456bce19b7d67cb/code/tests/darwin.c)
with Clang 18.1.3 for `x86_64-apple-macos11`. The object imports
`_write`, `___error` and `__exit`. [NIL-0237](https://github.com/exec-software/exec-nilf/blob/8ca1ef5d4fd177c39d0cf52c877ba5c23417c47b/docs/design/NIL-0237-darwin-freestanding-export.md)
lets the assembler emit a native Mach-O object for the same 54-byte Ny
function. The [Darwin dimension](https://github.com/exec-software/exec-anomalous-grimoire-darwin/commit/2d4863490fe1eeb621b160d92345fd521767e207)
archives it with the x86-64 bindings. LLD resolves the three imports.
Only the linked code and constant enter the static guest at their
original addresses. The image uses `LC_UNIXTHREAD` and has SHA-256
`030e2df2ce317a31f9db28af72c4768c07f8b9fbfd9ea6f125bee51700e8d9b4`.

The 1,025-byte executable ran on TCG (Nehalem) and KVM (host) with
24,165 free frames at 96 MiB and 81,509 at 320 MiB. The C caller
observed -1 and errno 9 with no output on the first write. The retry
wrote `anomalous` and a newline, returned 10 and left errno at 9.
The pointer stayed at `0x7ffeffeffff0`. All four runs reported caller
`c11`, three traps, two replies, exit status zero and restored resources.

GDB stopped independent guests at the two C continuations
`0x1000002fe` and `0x10000032e`. Both unchanged runs passed. Changing
bit 32 of the result, the errno value or the saved pointer made the C
function return 1 after the refusal or 2 after the retry. Each return
reached the entry shim's UD2 at `0x1000002c1`. Changing the adjacent
guard after the retry caused a kernel `runtime_stack_shape` rejection
at exit. The stack check depends on the reviewed Clang layout.

The [kit verification target](https://github.com/exec-software/exec-anomalous-dimension/blob/55321207c0dde26feaf65e0ebf7f31e07d236665/code/interop/darwin/readme.md#boot-the-c-consumer)
compared its own C object with the one used by the OS, replayed both
guest logs and checked the executable digest. The kit records proven
reach for `write`, `__error` and `_exit` in this one call sequence.

[ADR 0311](../../docs/adr/0311-run-the-darwin-dimension-c-consumer.md)
records the build and admission rules. A second thread needs an
independent errno lifetime. Loading a program with imports left to
resolve needs a separate loader design.

The 446-byte raw and 768-byte assembly clients still match the earlier
images byte for byte. Both booted at both memory sizes. All six logs
passed their matching verifiers. The twelve attempts to replay a log
as either other caller failed.

## 2026-12-28 — Guest binding of a separate Ny dylib

[Anomalous](https://github.com/exec-software/exec-anomalous/commit/1e546519bcffa8c8f54bbce2e478f6a22ed283d1)
uses the same C object as the static proof. LLD requires PIE when
emitting chained fixups. The client runs at its preferred address
and the library at `0x100003000`. No Apple runtime or SDK was used.
The two files have the following SHA-256 digests.

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| `consumer.macho` | 8,568 | `c646455e3e36e84df81a4e7a3d81946018757e198a6f27454fc0c6f47a8e9fa3` |
| `libanomalous_darwin.dylib` | 4,424 | `818ea0ea83e0ecf70d2eab4abe28a6626a61146fd90b88b192cb83efc07d22cf` |

Each file appeared once in the guest disk. LLVM found three bind
records in the client and three matching exported functions in the
library. The table on disk contained the chained words
`0x8010000000000000`, `0x8010000000000001` and `0x8000000000000002`.
Before the first client instruction GDB read `0x10000323f`,
`0x100003257` and `0x100003210` in their places. Both text pages
matched the original files. The debugger followed all six jumps into
the separate library, including the three calls to `__error`.

QEMU TCG (Nehalem) and KVM (host) each reported 24,158 and 81,502
free frames at 96 and 320 MiB. The two write traps resumed at
`0x100003225`. The client observed -1 and errno 9, then 10 with errno
still 9. The exit saved `0x100003255` and the kernel restored every
lease. Both unchanged debugger runs passed. Changing the result's
upper bits, errno or the saved pointer made the C function return 1
after refusal or 2 after retry. Both returns reached `0x1000003d1`.
Changing the guard at exit produced `runtime_stack_shape`.

Changing a link-edit byte in either embedded file on a copy of the
disk triggered Threshold's kernel-load refusal on the VGA console
before serial initialization. That experiment exercises the outer
disk check. The [loader decision](../../docs/adr/0312-bind-the-darwin-c-client-to-a-dylib.md)
separately describes the kernel's checks on both complete files.

The [Dimension proof](https://github.com/exec-software/exec-anomalous-dimension/commit/1d86054e55f182c33f3d5103c272b205e089686a)
compiled the same C object independently. It compared the import and
export names, verified the executable and library digests, and replayed
the two guest logs. Both dynamic runs failed static verification.
Both static runs failed dynamic verification.

The full four-profile rerun at both memory sizes passed. All eight
transcripts passed their own verifier, and all 24 mismatched replays
failed. The three earlier static executables stayed byte-identical.
The normal disk contained neither dynamic file.

## 2026-12-28 — Two dependent libraries and a local rebase

The [startup controller](https://github.com/exec-software/exec-anomalous/commit/f527d9c4549b5ce37d4c497550dabb9726a31f28)
runs the original Dimension C object. Bindings provides `_write` and
`__exit`. Reply provides `___error` and the Ny function used by the
write wrapper. The original Mach-O files occurred once each in the
boot disk. Independent OS and kit builds produced identical disks.

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| `consumer.macho` | 8,568 | `9d569ce0db62b7d09eb59dfe0e535dd62522ae73a36be497102166deb8745202` |
| `libanomalous_darwin.dylib` | 8,632 | `288691ab88d038f5ae2f319d445d894874e63e4fe6a91311225bdd07b5c2fe2e` |
| `libanomalous_reply.dylib` | 8,584 | `f8534e61563c52db10e1bd27bf3f594cde5484a8021a4ac82f0fe38dca19122c` |

In QEMU TCG, GDB compared all six live pages against the files after
accounting for four binds and one rebase. It observed the reply
initializer at `0x100006386` read the slid pointer to `0x1000063b0`.
Bindings ran next at `0x1000033bf`. The marker progressed from zero to
`0x7265706c79000001` and then `0x626f756e64000002`. The debugger
followed all six C calls and both transfers to the Ny result function.

Six additional guests checked what could prevent completion.

| Change to the live test process | Observed result |
| --- | --- |
| Reverse the initializer order | User fault at `0x1000033e0` |
| Skip bindings initialization | User fault at `0x10000042e` |
| Put the original file offset in RAX immediately after loading the pointer | User fault at `0x1000063aa` before dereference |
| Damage the final marker separately at the invalid write, retry and exit | All three reported `runtime_stack_shape` |

The register substitution left the read-only page intact. In a separate
disk check, changing one link-edit byte in each of three disposable
copies triggered the Threshold refusal before kernel entry.

TCG and KVM both showed 24,154 free frames at 96 MiB and 81,498 at
320 MiB. The nine application records matched across all four boots.
The client observed -1 and errno 9, wrote ten bytes, preserved errno
and exited with status zero. Both roots and all leases were released.
[ADR 0313](../../docs/adr/0313-initialize-darwin-library-dependencies.md)
records the bounds of the private startup convention.

The [Dimension kit](https://github.com/exec-software/exec-anomalous-dimension/commit/e46fcbec022bf158c0943f943f8989ae846f7bda)
independently compiled the same C source and checked the four binds,
two initializer offsets, rebase and three file digests. It replayed
both startup transcripts and rejected them under the single-library
profile. The public header and C object are unchanged.

All 826 kernel tests for the startup profile passed. Both real-file
adapter tests passed. The five Darwin profiles produced ten accepted
logs and rejected all 40 mismatched replays. The four earlier programs
and single-provider dylib remained byte-identical. Rebuilding the
single-provider disk changed the embedded kernel and its manifest
entry and hashes. Both independent builds agreed on the new disk.

## 2026-12-28 — External executables and dependency discovery

Two independent builds produced the same 16 MiB discovery disk with
SHA-256 `8f0d20eed6534842de87244058f55d23ee7d8016443de74968b1316de5c5daf9`.
Each library from the startup test occurs once. No client occurs on
disk. The [public kit](https://github.com/exec-software/exec-anomalous-dimension/commit/2c2088af9847ed9cf75d05a08a14ce8832c73d6b)
compiles both clients and independently checks their dependency graphs.
A third object came from the [runtime example](https://github.com/exec-software/exec-anomalous-grimoire-darwin/blob/93e2377574ffc3664dea39d24b6873d5b6e8182c/readme.md#link-a-separate-c-object)
compiled with `-O2` and linked with `make link-client`.

| Client | Bytes | Entry offset | Direct libraries | Imports | Output before newline |
| --- | ---: | ---: | ---: | ---: | --- |
| Original | 8,568 | `0x3f8` | 2 | 3 | `anomalous` |
| Transitive | 8,520 | `0x3c0` | 1 | 2 | `relocated` |
| Separate object | 8,568 | `0x400` | 2 | 3 | `third pie` |

All three programs passed under TCG and KVM with 24,150 free frames
at 96 MiB and 81,494 at 320 MiB. The application records matched
across engines for each client and memory size. GDB compared six live
pages for both public clients at both placements. The preferred base
and all link edits stayed unmapped. It observed the rebased word,
both initializer calls in dependency order and both transfers into Ny.
The guest observed errno go from 0 to 9 and stay at 9, wrote ten bytes,
exited with status zero and returned all leases.

Initially `-O0` and `-O2` failed during admission. Both changed the
text alignment exponent from 0 to 4. After checking the declared
alignment and actual offset together, Clang 18.1.3 builds at `-O0`,
`-O1`, `-O2`, `-O3`, `-Os` and `-Oz` passed in both link orders and at
both memory sizes. All 24 TCG runs used the same disk. Eight distinct
file digests occurred across the twelve links.

Replay rejected 24 substitutions of another executable and 60 attempts
to use an earlier profile. Changing each application field in turn
produced 346 further rejections. Ten malformed firmware cases stopped
before readiness, including incorrect sizes, a digest mismatch and
two inconsistent bind chains supplied with matching digests. Threshold
rejected each separately damaged provider before entering the kernel.

The [discovery decision](../../docs/adr/0314-discover-darwin-images-at-boot.md)
records the remaining dependencies on a private C shim, the two
pinned libraries and a fixed call sequence.
