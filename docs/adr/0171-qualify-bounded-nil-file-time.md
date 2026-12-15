# ADR 0171 — Qualify bounded NIL file time

- Status — Accepted for experimental host qualification
- Date — 2026-12-15
- Builds on — ADRs 0104, 0107, 0131 and 0170

## Context

The unchanged 249,553-byte `file-time.matrix` edition is the final
unmatched execution fixture in the pinned Matrix corpus. It creates,
rewrites, measures and deletes a scratch file. A final modification-time
query observes the file's absence.

## Decision

Select host profile 53 through `bundled_file_time`. Cap the new
catalogue route at 256 KiB and retain the inherited 416 KiB envelope.
Authenticate the complete stock ranges in the two observed compiler
orders for Result declarations. Keep the exact SDK wrappers for
`file.write_text`, `file.modified_at`, `file.size` and `file.delete`
visible to Flow. Preserve their typed Result layouts and the immutable
edition identity. Application rows remain subject to ordinary
validation.

Require an explicit host file grant, one caller-authorized relative
filename and a supplied provider. Compare the decoded program path
with that filename before dispatch. Each provider request carries the
edition identity, an ordered sequence and the authorized filename.
The provider returns modification times in signed Unix milliseconds.
An absent file yields a metadata error and a repeated delete returns
`Ok(false)`. The proof provider stores file bytes in memory.

Allow at most 4 KiB per write, 64 KiB of attempted write content per
execution and 128 provider requests. An oversized write returns a
typed error before dispatch. Exhausted execution budgets stop the run
before the next provider call. Preserve earlier acknowledged effects
when a later operation fails. The file grant is host-only.

## Acceptance

Compare the unchanged edition and a separately authored fixture with
the pinned compiler and interpreter. Verify replacement bytes, metadata
ordering, final absence, provider errors, scoped path checks and quota
boundaries. Replay every unchanged corpus input in raw and packaged
lanes. All 45 raw invocations across 38 roots now have matching
execution evidence. All 45 packaged editions require authored entry
intent. The authored fixture passes both host lanes with explicit
grants. Native interpreter integration follows the measured artifact,
admitted dispatch and task lifecycle requirements in
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
