---
title: "Eager workspace CPU qualification"
date: 2026-10-05
status: in-progress
domain: userspace
---

# Eager workspace CPU qualification

The next retained-workspace prerequisite is explicit eager x87/MMX/SSE2 CPU
ownership, matching the independent native reference editor and durable service.
[ADR 0068](../../docs/adr/0068-qualify-eager-workspace-cpu-ownership.md) records
the proposed boundary and qualification contract. Base commit: `53e9490`.

Evidence is retained outside the repository at
`/home/nathan/Documents/Codex/2026-10-03/let/work/owned-workspace-cpu/`.
The preceding owned-workspace admission evidence remains untouched.

## Plan and limits

- Preserve `owned_workspace_test` as the GPR-only baseline. Select the new CPU
  mechanism explicitly without inheriting the unrelated dispatcher feature.
- Reuse the existing retained application CPU owner and qualify the real
  workspace's rite, idle/IRQ, fault, teardown and relaunch paths.
- Keep native editor bridge pixels off the existing 64 KiB user stack; this
  slice does not enable that bridge or its by-value frame storage.
- Serialize heavy work with the copied memory watcher and a distinct systemd
  unit prefix. Other projects, their processes and the user's VM stay untouched.
- Record actual emitted bounds, CPU probe coverage and cleanup evidence before
  marking this checkpoint qualified. Product Milestone 1 remains open.

## Coordinator findings retained for the next slice

The current two-task native proof assumes `1 - selected` and closes all routes
when either task retires. A three-role coordinator must replace both assumptions.
Four explicit directions suffice: workspace to editor actions, editor to
workspace results/observations, editor to service document requests, and service
to editor replies. Physical input/display belong only to the workspace; the
editor owns the session; the service owns disk access.

Focus safety requires a desktop publication barrier while a submitted action
is unresolved. The workspace must keep running to drain routes. Exact editor
action resolution or trusted terminal route withdrawal can release the barrier;
transport acknowledgement and timeout cannot. A save action may resolve after
reserving its exact snapshot, independently of the later durable reply.

Service retirement closes only document routes and leaves the editor/workspace
route alive. Editor retirement revokes its incident routes and permits explicit
terminal window withdrawal. Workspace retirement revokes new input while the
editor may finish an already submitted save; losing display cannot imply save
success or confirmed close.
