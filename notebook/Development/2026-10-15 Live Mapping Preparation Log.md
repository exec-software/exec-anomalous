# Live mapping preparation — 2026-10-15

Continue from the accepted allocator-lifetime checkpoint
`6c242450524a31744364b64a572f4901b22f0097` in the isolated checkout
`/home/nathan/Documents/Codex/2026-10-03/let/work/anomalous-elf-qualification`,
on branch `codex/runtime-mapping-prepare`. Claude's primary checkout and pending
ADR 0094 changes remain separate. Antimatter Bot chat coordinates heavy test
windows; no offered slot may silently overlap another agent's claimed work.

[ADR 0095](../../docs/adr/0095-prepare-and-cancel-authenticated-source-mappings.md)
proposes a feature-private native operation that prepares, inspects and cancels
a detached source-backed mapping while its exact authenticated caller remains
suspended. The veil translates Linux policy into native geometry. The existing
retained source and execution alias remain authoritative; copied grant fields
are not physical-access capabilities. The caller's first libc `mmap` remains
unanswered after ten successful Linux returns.

Implementation and qualification are in progress. New evidence belongs in
`/home/nathan/Documents/Codex/2026-10-03/let/work/runtime-mapping-live-prepare`.
The runner and checkout adapter retain their exact prior hashes and memory
policy: 4 GiB soft limit, 6 GiB hard limit, 512 MiB swap, one Cargo job, one test
thread, a 4 GiB host-available floor and the unchanged host/ancestor PSI guard.
All attempted scopes, including failures, must remain in the final audit.

The starting five baseline images are retained qualified build outputs, copied
in bounded chunks and verified against the previous final audit. This is explicit
historical provenance, not a new build. Libc and the fixture's 16-byte startup
seed are independently pinned. The changed userspace veil requires fresh native
emitted review; the preceding loaded-image comparison cannot qualify it.

Source review selected a lexical local mapping owner with a real reader borrow
and two retained 4 KiB scratch buffers. No borrowed owner crosses a userspace
transition, and no failed preparation may return before explicit cleanup.
Constructor temporaries and the expanded synchronous privileged path require
fresh emitted stack analysis before any guest test. Source-level review alone
does not establish those bounds or actual physical allocator behavior.

## Implementation checkpoint

The native veil now probes eight rejected requests, one successful private
prepare/cancel and one rejected replay, followed by a preserved-context check.
The kernel binds the source and suspended caller before allocation, populates
and reads back the complete source prefix, independently walks the candidate
tables, and releases its lexical owner before replying. The transcript oracle
requires a separate mapping-cancellation record for every lifetime.

Guarded `preflight-v1` passed formatting, 72 protocol/policy tests, 382 host-tool
tests, 630 kernel tests and strict host/cross-target kernel lint. Its scope peaked
at 911,355,904 bytes with no pressure-limit or OOM events. Source review found an
overbroad A/D-bit mask in the caller-table diagnostic hash. The hash now covers
exact entries of the inactive owned table arena. After that correction,
`preflight-v2` passed formatting, all 630 kernel tests and strict cross-target
lint, peaking at 412,831,744 bytes without limit/OOM events. The host's existing
OOM-kill counter remained two throughout both scopes.

This checkpoint is not guest qualification. Fresh binary, stack, BSS and
independent emitted reviews, physical tests and the full regression matrix
remain outstanding; ADR 0095 remains proposed until those gates pass.
