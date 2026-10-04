# ELF document comparison — 2026-10-04

## Scope and status

Continue from the qualified native document checkpoint `14f1a19`.
Proposed [ADR 0057](../../docs/adr/0057-prove-elf-loading-of-the-native-document-contract.md)
implements the next comparison: the same bounded document client through
native flat spans and a deployment parsed by an independent ring-3 ELF loader.
Both routes use the native `int 0xf4` execution/service personality. The
preceding [Native Document Log](2026-10-04%20Native%20Document%20Log.md) remains
the completed native baseline.

Focused host checks, artifact inspection, image construction and the first
TCG runs passed. Full qualification is in progress on 357 frozen
non-Markdown source/configuration files. This log does not yet claim final
regression, KVM, restoration or emitted-code qualification.

The client still opens bytes through the independent RAM service, saves an
exact snapshot while making newer edits, and closes/reopens committed content
under a new handle. Before-commit and after-commit service failures preserve
an unknown pending save and dirty presentation. A fresh pair starts another
store and zeroed arenas. Saved bytes survive only inside the same live RAM
service; this does not add a filesystem, durable storage, editor owner
replacement, arbitrary ELF admission or full Antimatter/Electron.

## Artifact fit without widening admission

The full linked native document client and its 22,213 RX bytes are unchanged.
The original client has 4,224 all-zero RW file bytes. Keeping all those bytes
in the deployment would produce a 32,896-byte ELF before adding any loader
code, exceeding the loader's 32,768-byte RX allowance.

The new document-specific compactor retains the first 128 zero RW bytes and
the original 4,224-byte RW memory extent, eliding 4,096 verified-zero file
bytes. It independently reconstructs the virtual image and compares all
initialized bytes before accepting the artifact. The resulting deployment is
28,800 bytes; the prototype loader RX is 32,240 bytes, with 528 bytes of
remaining space. Growth beyond the limit must fail rather than silently widen
the profile. These are measured artifact-fit results.

The existing generic compactor, safe ELF parser, two-segment profile, 96-byte
inert plan and loader mapping bounds are unchanged. This transformation
preserves the virtual initialized image, not the original RW file geometry.
The application's `ANDS` startup descriptor at `0x801000` lies in the compact
route's zero-filled RW tail. The retained owner verifies every private RW,
stack and arena byte is zero before installing trusted startup data.

## Comparison and authority

Two loader tasks parse the complete immutable deployment. Only the designated
role can offer one plan, and the kernel requires equality with its independent
immutable manifest. Wrong roles, bad copies, malformed plans, altered geometry
and replay cannot publish application tasks. Loader owners fully retire before
application allocation. The kernel checks copied extents and retained
authority; it does not parse ELF or implement document/save policy.

Each of the four native document scenarios runs through route zero (native)
then route one (ELF). Every pair retains the existing 66-frame, twelve-lease
arena profile. The separate loader pair keeps its 50-frame, ten-lease profile;
these lifetimes are sequential. Route comparison checks all semantic counters,
surface/document packet hashes, fault outcomes and cleanup, excluding only
bounded timer ticks. Both routes must also match the host's explicit native
document wire oracle independently. Matching wrong results cannot pass.

Normal routes compare every editor destination pixel before publishing the
ELF frame. Fault routes preserve the prior display. The final normal scenario
uses a distinct second document, whose reopened content is `const later = 2;`.
Outside-patch preservation and the whole-frame host oracle remain required.
The renderer is shared with the host pixel reference, so independent font
implementation is not claimed.

The strict transcript requires 224 ordered records: 21 unchanged native
baseline records, readiness and loader receipts, eight route/scenario
receipts, 44 surface hashes, 148 document packet hashes and final success.
The old native proof retains its separate 123-record oracle unchanged.

## Focused and first native execution evidence

The focused tooling suite passed **195 tests**. The new artifact inspection
and image build also passed. The bounded focused scope peaked at 646,324,224
bytes, with no soft-limit, hard-limit or OOM events and at least 23,366,787,072
bytes of host memory available.

The following preflight passed the tooling and kernel lint checks, then TCG
at both 96 MiB and 320 MiB plus a separate host-quit capture. All three
transcripts passed the exact 224-record oracle. The preflight scope peaked at
1,464,913,920 bytes with no OOM. These are preflight receipts; the final
48-job matrix and development-image restorations remain pending.

The parent serializes compiler and QEMU jobs with capped build parallelism,
one test thread and recorded memory/OOM monitoring. Working receipts are under
`/home/nathan/Documents/Codex/2026-10-03/let/work/elf-document/`, including
`prototype-loader-receipt.json`, `focused-results.json`,
`focused-memory-summary.json`, `preflight-results.json` and
`preflight-memory-summary.json`. Generated binaries and local receipts remain
outside Git. Final artifact hashes, emitted stack/CPU review, complete matrix
results, memory accounting and restored image identities will be recorded
after qualification.

Commands are `make elf-document-inspect`, `make elf-document-image` and
`make elf-document-smoke`.

## Next gate

Complete this ELF/native comparison's bounded qualification first. A document
service surviving editor owner replacement, followed by scoped filesystem
persistence with explicit durability semantics, remains the next product
increment. Ny remains the official language direction; HAG, Windows/macOS
personalities and a full Antimatter/Electron port remain separate work.
