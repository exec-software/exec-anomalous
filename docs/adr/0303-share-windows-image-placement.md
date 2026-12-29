# ADR 0303 — Share Windows image placement

- Status — Accepted for the GetKey and ROT13 images
- Date — 2026-12-28
- Related decisions — [0256](0256-plan-a-windows-image-in-a-ny-user-task.md), [0257](0257-deliver-a-windows-image-after-boot.md), [0264](0298-separate-windows-code-and-imports.md) and [0266](0299-run-a-windows-text-filter.md)

## Context

Two Ny programs independently checked almost the same PE32+ layout,
resolved five imports from paired thunk tables and proposed the same
seven kinds of transfer. Correcting a check in one program left the
other dependent on a second edit. Both releases contain 9,864 bytes.
File size alone cannot distinguish them. An input must never select
its own binding table or destination policy.

## Decision

Compile `plan/placement.ny` together with exactly one profile in the
same Ny module. The build chooses the profile before the file arrives.
The selected source supplies reviewed sizes, a descriptor offset, the
fourth binding name and the exact unwind record. The common code checks
the headers, directories, sections, runtime-function extent, import
names, lookup table and IAT before emitting the first transfer.

| Profile | Code | Read-only data | Writable zero-fill | Descriptor offset in .rdata | Fourth binding |
| --- | ---: | ---: | ---: | ---: | --- |
| GetKey | 154 | 230 | 0 | 56 | SetConsoleMode |
| ROT13 | 288 | 236 | 8,192 | 72 | Sleep |

Both images require the code at RVA 4,096 and read-only data at RVA
8,192. Only ROT13 admits a zero-filled writable section, starting at
RVA 12,288. The exception table follows the last of these sections.
The certificate stays at file offset 2,560. Nothing maps it into the
application.

The first transfer copies the admitted code. Five transfers supply
binding words at their original IAT distance from entry. The last
transfer copies the read-only tail, including the zero terminator.
GetKey receives 384 bytes and ROT13 receives 524 bytes. Writable
zero-fill remains a separate guest check.

The Ny planner combines two bounded DWORD reads when a field is
64 bits wide. Both thunk tables must agree, every name must fit a
32-bit RVA and the full terminators must be zero. This keeps the
existing three host operations and the two-page RX limit. Both source
files are recorded in the build evidence.

## Tradeoffs

A shared implementation makes common placement fixes apply to both
programs. Each change to that code now requires testing both profiles.
Keeping independent disks and receiver policies costs a separate build
per utility. It preserves the existing review of imports, digest, copy
ranges, zero-fill and task memory for each executable. No new syscall,
mapping permission, guest runtime dependency or dynamic library
resolver is required. The planner cannot admit arbitrary PE files.

## Verification

Run `./djinn run -- windows-x64-getkey-smoke`,
`./djinn run -- windows-x64-rot13-smoke` and
`./djinn run -- windows-x64-rot13-live-smoke`. Check the seven spans
against the independently linked policy. Require no spans or peer
entry for an unknown import, a read-only section overlapping the code
RVA, or the high bit set in both corresponding thunks. A legal swap of
two imports still yields seven spans and a policy mismatch. A changed
instruction still fails the file identity check.

The [qualification log](../../notebook/Development/2026-12-28%20Windows%20x64%20shared%20placement.md)
records the comparison with the two preceding planners and tests each
image with the other release.
