# Allocator service lifetime — 2026-10-13

Continue from `18b9583828da6d3528693eb2ade83bc0b575402f`, clean and synchronized
with `origin/main`. ADR 0090 qualified the dormant mapping owner. This increment
removes the bootstrap allocator borrow across guest execution and proves ordinary
allocator reacquisition from the authenticated native service path under
[ADR 0091](../../docs/adr/0091-release-allocator-borrows-before-userspace.md).
Qualification is pending; the Linux mapping request remains unanswered.

The user reports HAG is being wired into the Linux Antimatter application. This
reinforces the existing convergence direction: run that actual application through
the Linux veil, then integrate governed compute services in Anomalous. It does
not qualify HAG or Electron on Anomalous or require an editor frontend rewrite.

Evidence is retained at
`/home/nathan/Documents/Codex/2026-10-03/let/work/allocator-service-lifetime`.
The unchanged runner has SHA-256
`19e3b5388e9f14624a8faaf726a941f1f816b1fcab75f5a92531802afc0a0d0a`.
Every build, binary analysis and VM run is serial with MemoryHigh 4 GiB,
MemoryMax 6 GiB, swap 512 MiB, one Cargo job, one test thread, the 4 GiB host
available floor and the existing host/ancestor PSI guard. Keep every attempted
scope, including refused or interrupted runs, in the final audit.

HAG explicitly released its preceding native/UI quiet window before this turn.
Its current activity is model-free socket/broker diagnosis; no new GPU run was
queued in that release. Check for renewed coordination before heavy work.

HAG then requested a new quiet window for its corrected native/UI attempt.
No Anomalous build or VM had started. Source implementation, independent review
and proof-tool preparation continued while heavy work remained held for HAG's
explicit release.

HAG reported successful corrected native/UI stages and confirmed workload
retirement and watcher shutdown before releasing the host. Anomalous then
started its first guarded focused scope. That report is coordination context,
not HAG-on-Anomalous qualification.

## Implementation and qualification

Separate non-inlined preparation, entry and teardown phases. The guest-entry
phase holds no allocator borrow or pointer and no broad mutable runtime borrow
across the nonlocal transition. A read-only, kernel-only service probe checks
ordinary acquisition, nested refusal before callback execution, and subsequent
reacquisition while preserving authenticated caller state. The native response
and Linux syscall behavior remain unchanged.

Focused tests, fresh emitted review, four physical boots, provisioning refusals,
VirtualBox capability observation and required/affected regressions are pending.
