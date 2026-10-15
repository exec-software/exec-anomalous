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

The original focused scope passed eight jobs: formatting, a 490-file source
freeze, 378 xtask tests, 626 kernel tests, both strict lint checks, a fresh image
and its retained capture. The following analysis scope captured the kernel
inventory and bound unchanged native bytes to the preceding native-only review.
Neither scope executed a guest. Fresh kernel emitted acceptance, physical boots,
provisioning refusals, VirtualBox observation and the regression matrix were not
completed before interruption. Commit `86af265` subsequently retained this
implementation with qualification still pending.

## Resume on 2026-10-15

Resume from `5a0c9b1` in the isolated checkout
`/home/nathan/Documents/Codex/2026-10-03/let/work/anomalous-elf-qualification`.
Claude is developing the native NIL program launch and console-service route
under ADRs 0092 and 0093. Coordination uses Antimatter's `anomalous` Bot chat
channel through its external inbox. The work is separate from this Linux-loader
profile; it does not widen the earlier native runtime fixture. Heavy builds and
VM runs are serialized across the two efforts.

The allocator runtime and transcript oracle are unchanged from `86af265`, but
the shared ELF adapter, native runtime and other sources have advanced. The old
source freeze cannot qualify this new checkpoint. Fresh evidence belongs in
`/home/nathan/Documents/Codex/2026-10-03/let/work/allocator-service-lifetime-resume`.
The unchanged guard is loaded through a narrow adapter that verifies its hash
and changes only the checkout root. Its memory policy and limits remain the
same; Cargo outputs stay inside the isolated checkout. Historical baseline
image copies remain explicitly identified as historical comparison inputs.

New qualification is in progress. No live mapping publication or additional
Linux return is claimed.

The first resumed focused scope passed formatting, its fresh 558-file freeze,
378 xtask tests and 626 kernel tests, then stopped on
`clippy::manual_range_contains` in the newer native program startup contract.
No image or guest execution followed that failure. Retain `focused-v1` as a
failed attempt. Its peak was 893,575,168 bytes; host OOM kills stayed at the
preexisting count of two and all cgroup OOM/max/high counters remained zero.
At that point, the equivalent inclusive-range check was repaired in this isolated
checkout, with the finding shared through Bot chat. A new source freeze and
focused scope were required after the repair.

`focused-v2` passed all eight jobs on the temporary range-check repair, including
378 host tests, 626 kernel tests, strict lint and image capture. Its peak was
1,809,817,600 bytes, with no new OOM or pressure abort. It did not boot a guest.
Claude meanwhile committed both the equivalent range repair and an unused test
import fix as `14e9083b369c2a909c70fc3ffa61079ac06dc22c`. The local duplicate
was removed and the isolated checkout fast-forwarded to that commit. Retain
v2 as its own successful snapshot, not qualification of the subsequently updated
source. Fresh v3 qualification will bind the committed fixes.

After the completed v2 scope, the heavy-work window was explicitly released to
Claude. Further heavy runs require acknowledgement before either agent starts;
ordinary source editing and lightweight evidence preparation remain independent.
