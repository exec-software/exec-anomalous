# Pinned zero backing — 2026-11-26

## Scope

The starting checkpoint is `7a483d85d91a9d3a00422198883c027f08519e84`.
[ADR 0122](../../docs/adr/0122-return-the-pinned-linux-writable-mapping.md)
established the current pinned writable reply. The archived work at
`7c5a5f1` supplies the anonymous request model and detached storage
owner. [ADR 0123](../../docs/adr/0123-prepare-pinned-linux-zero-backing.md)
adapts those pieces to the current libc reservation.

The current 531-page reservation has 520 backed pages. The zero request
covers pages 518–530, including backed pages 518 and 519 and eleven
absent pages. The six earlier writable destination pages are 512–517.
Their original file coordinates are 511–516. The model uses the
destination coordinates for the exact writable snapshot and tests
that bytes outside that interval stay immutable.

The memory fixture uses the pinned geometry with synthetic physical
contents. Its 13-page allocation covers 53,248 bytes, including the
624-byte rounded tail. A separate lease captures 24,576 prior
destination bytes. The original lease still owns 520 pages, so the
preparation holds 539 DATA frames and five table frames. The fixture
checks the two displaced pages and the original 496-byte padding,
injects allocation and copy failures, checks corruption refusals, and
retries scrub and release. The host model separately exercises leaf
and copy effects. The Linux regression retains sequence 15 pending.

## Development evidence

The run directory is
`/home/nathan/Documents/Codex/2026-09-26/l/work/linux-zero-backing-2026-11-26`.
It retains the exact Linux fixtures, guest artifacts, independent audits,
and repository regression logs. The optional `memory_test,owned_source_test`
lint reported four unused arena constants. The same four diagnostics
reproduced on the unchanged starting commit. The validation uses the
memory and owned-source profiles separately, plus the memory/input
combination.

## Guest evidence

The memory and loader images each passed at 96 and 320 MiB under both
TCG and KVM. The memory runs verified all thirteen fresh pages and the
exact snapshot, including corruption detection in the rounded tail and
restoration after failed cleanup. The strict repository verifier and
independent audit accepted all eight transcripts.

The Linux disk and loaded kernel bytes match the writable checkpoint
byte-for-byte. The kernel ELF's debug sections reflect source changes.
All eleven loader lifetimes retained their earlier behavior. The
interpreter stopped at the same pending request 15 in every run.

The fresh emitted review measured 3,984 bytes of reachable native veil
RSP depth on the 8,192-byte user stack. The memory kernel review covers
known control flow at the preparation, cleanup, and exception entries.
It records unresolved formatting callbacks and stack-domain transfers.
The current account lacks access to `/dev/vboxdrv`. The guest matrix
uses QEMU.

## Checkpoint

All 21 repository checks passed on their first attempt. The memory
smoke rebuilt the captured memory image and kernel ELF byte-for-byte.
`make check` reproduced the earlier Linux loader and controlled RX and
RW boot images. The final audit reverified 808 frozen source files and
the unchanged original checkout. The qualification summary is
`qualification/summary.json` in the run directory, with SHA-256
`55a3984d1f030d9e5505f3b9e3a9cde7ed8d30492d6aef9fe96ebd7572a03c18`.
