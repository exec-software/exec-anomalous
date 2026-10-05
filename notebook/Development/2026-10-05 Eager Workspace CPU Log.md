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

## Development attempts

The first tooling run passed 271 host tests. Kernel tests passed, but the first
strict lint rejected a duplicate assembly entry declaration with `*mut` instead
of the existing `*const` frame argument. Importing the canonical application
entry/resume declarations fixed that mismatch. The next artifact inspection
rejected the target's existing `SHF_X86_64_LARGE` text flag; the new inspector
now requires the exact `.entry` and large-model `.text` flags and rejects
unexpected write/TLS/metadata flags. These failed attempts remain in the evidence
folder and are not qualification passes.

The first native candidate is preserved in `artifacts/` with its original
`source-freeze.json`. Kernel ELF SHA-256:
`90ffccacbe3386af0474ed58afe1e9660c13333ccadd72d590fdeb6390b8116f`;
user ELF SHA-256:
`99c76ec874bb35ae93f9cb7af7d8d0d95b844187ba33d349310a94051a9b3d74`.
Its TCG startup stopped at the third CPU probe before reaching the original
workspace canaries, so the later cleanup check reported
`owned_workspace_wide_probes`. Two isolated debugger boots retained the actual
earlier `user_fault` gate rejection: phase two had completed, x87 timer checks
passed, and the third gate carried the exact expected RIP, magic and phase.

The saved image contained the correct MMX 64-bit values, control word, tags and
MXCSR, but retained the earlier x87 exponent bits instead of the required
`ffff` in each aliased register. The installed emulator reports QEMU 10.2.1.
The observed behavior is consistent with its
[MMX entry helper](https://raw.githubusercontent.com/qemu/qemu/v10.2.1/target/i386/tcg/fpu_helper.c)
and [MOVQ translation](https://raw.githubusercontent.com/qemu/qemu/v10.2.1/target/i386/tcg/emit.c.inc):
the former changes TOP/tags and the latter writes the 64-bit payload. This is a
probe setup discrepancy; no CPU owner restoration failure was established.

The correction explicitly seeds all eight 80-bit x87 slots during the permitted
transition phase, then resets the environment and installs the MMX values.
Both user and kernel continue to require the same complete expected register
bytes. The inspector admits only the exact extra FLDT form and its bounded
immutable ten-byte literal. The corrected artifact and its qualification must
be retained separately from this failed candidate.

## Corrected candidate checkpoint

The deterministic exponent setup passed the focused CPU inspector/oracle tests,
all-target xtask lint, image build, and a diagnostic Intel TCG 96 MiB boot. The
boot reached the desktop, matched the previous initial framebuffer exactly, and
retired the guard, NX and desktop owners with restoration evidence. This is a
first-boot checkpoint, not full qualification. The interactive VM matrix, final
emitted-artifact reviews, required regression suite and isolated VirtualBox proof
remain pending.

Accepted candidate inputs are retained under `artifacts-v2/` and
`source-freeze-v2/` in the evidence root. Boot image SHA-256:
`12d2885c2e634492e174b2a822680630035b6be1a2b0c6fbcb7e9e3195b5cde1`.
The corrected RX span is 89,914 bytes. The original failed artifacts and debugger
traces remain separately retained. The candidate-v2 scope peaked at 497,106,944
bytes, with zero soft/hard/OOM events and no host OOM-kill increase.
