---
title: "Repeated Native Editing"
date: 2026-10-04
tags: [antimatter, native-abi, editor, userspace, persistence]
status: qualification_in_progress
---

# Repeated native editing — 2026-10-04

This increment begins at `0636bf7` after the qualified native durable failure
proof. The immediate blocker was local editing: the established one-entry model
rejected its second changed insert, and saving intentionally retained that undo
entry. Earlier scripts therefore had to undo before making another edit.

The new opt-in repeated opened state retains the immediate predecessor and
reports any displaced undo entry. Earlier types and proof behavior remain
unchanged. The [model contract](../../docs/architecture/native-editor.md) records
retention, atomic rejection, exact pending save identity and the remaining live
input/window integration gate. No stable ABI or disk-format change is made.

The native trace constructs B with three consecutive edits, edits directly to C
while B is pending, acknowledges B without cleaning C, saves C, undoes to B,
edits to D and saves again. Content versions advance from one to four. Same-VM
remount and cold recovery must verify D independently with no recovery answer
in startup data. The existing native durable kernel mechanism is reused.

## Focused and native evidence

The editor suite passed 28 tests, including ten new policy/atomicity cases.
Default, repeated, failure and combined client configurations passed Clippy.
The repeated kernel host suite and repeated/failure/relaunch combinations passed
the focused checks. The full xtask suite passed 256 tests before the final
viewport strengthening; all eight repeated-oracle groups then passed on the
final source. The full matrix also passed all 257 together.

The native proof passed four independent debug-exit boots (initial and cold at
96 MiB and 320 MiB) and two separate host-quit capture boots. Both captures
verify all 9,216 pixels in the published text rectangle. A review caught that
the original 23-character challenge hid D's last edited character at recovery;
the final 21-character `edit-` plus 64-bit random challenge keeps that glyph
visible. A host test verifies changed pixels in that final visible cell for
both zero and all-one entropy. Captures make no full-screen claim.

Initial phase zero independently requires 283 calls, 42 cooperative switches
and 86 arena copies. Same-VM remount and cold recovery each require 143 calls,
16 switches and 52 copies. All ten initial surfaces and every copied document
request/reply match a manual host reference. The first boot uses 41 device
commands (one identify, 15 reads, 13 writes, 12 flushes); cold uses ten (one
identify, five reads, two writes, two flushes). Both checkpoint slots contain D
at version four; sequences five/six become six/seven across cold mount, and
mount epochs advance from two to three. Retained pre-cold media, the boot image
and bytes outside the exact five-sector extent remain unchanged.

The tested native image has SHA-256
`702ccd6bc2d8cdb4f3b2d7168596567e5cc95b81b8adff0dc787cfb4433eb8d6`;
the kernel is
`5cc41bcff2482be1419957130be20648d2869690960284fd791ccedf2543dc0b`;
the client is
`a391d3acd8eb7a05103e8c807f0483ebef9b2f7d8929587ba4ab1e724cfd25a7`.
The client occupies 26,924 of 32,768 RX bytes and 4,288 initialized/RW bytes.
The source-derived schedule, exact binaries, six observed QEMU argument lists,
media snapshots, captures and guarded run logs are retained locally under
`/home/nathan/Documents/Codex/2026-10-03/let/work/native-repeated/`.

## Exact client review

The emitted client graph, including all panic paths, uses at most 6,000 of its
8,192 stack bytes. There are no unresolved indirect calls, recursion cycles or
dynamic stack adjustments; two nine-entry record-validator tables and 78 local
function graphs close all indirect transfers and stack-height joins. The image
contains no compiler SIMD or privileged instructions. The review separately
checks startup/arena setup, staged undo replacement and no-op restoration,
retained save snapshots, correlated acknowledgement publication and recovery at
version four. It applies to the exact client hash above, not future builds or
a general interactive frontend.

## Exact kernel review

The unchanged durable mechanism's newly linked kernel was reviewed at its exact
hash above. Bootstrap plus one timer uses 35,487 of 65,536 bytes; the gate,
fault and timer paths use 6,463, 1,591 and 1,311 of 16,384 bytes respectively.
All 70 manually resolved indirect sites, 54 register-definition dominance checks,
12 decoded local tables and 226 local function graphs close without unresolved
admitted transfers or stack-height conflicts. The certificate covers admitted
returning execution; fatal panic formatting is explicitly outside that kernel
bound. Seven explicit FX save/restore instructions are present and no compiler
SIMD is emitted. Authority, role/extent checks, copy-before-I/O, successful read
publication, poisoning and complete owner teardown remain consistent.

## Qualification pending

The first full `make check` reached the xtask lint stage and rejected the
oracle's unnamed tuple type under `clippy::type_complexity`. Naming the host
reference type fixed it; focused xtask Clippy passed. The source freeze was
renewed, and the complete matrix restarted. Guest sources and tested binary
hashes did not change. The failed attempt remains in the local evidence.

Complete all sixteen required checks,
earlier native/ELF/durable/workspace regressions, development image restoration,
and the serialized memory/OOM summary before claiming final qualification.
Physical keyboard/window integration and the full Antimatter frontend remain
outside this scripted native gate.
