# Seed — Anomalous gigarepo extraction (2026-12-22)

> This dated record predates the public package split. For a current
> workspace, clone without recursion and run `./setup.sh`. Use
> `./setup.sh --components` for all public packages. Follow the
> [source unit guide](docs/source-units.md) when updating an existing checkout.

This file exists so a fresh agent can reconstruct the whole picture after a
token cutoff. Read it before anything else, then `docs/adr/0101`,
`docs/adr/0100`, `docs/nomenclature.md`, and
`notebook/Development/2026-12-22 Gigarepo Extraction Log.md`.

## The high goal

Anomalous is a pre-alpha operating-system research project (kernel, boot
chain, vessels, desktop stack, Ny language direction — see `VISION.md` and
`AGENTS.md`). The repository has become too large for one mono-repo, and
several supporting projects already live as their own repositories under the
`exec-software` GitHub organization (Antimatter, HAG, Beholdd, the NIL
framework family, Lambda, Cribaal).

We are restructuring into the **gigarepo** architecture: the main Anomalous
repository remains the kernel plus core specs and records; everything else
becomes its own repository under the naming scheme

```text
exec-anomalous-<category>-<name>
```

cloned into the Anomalous tree as a git submodule at `<category>/<name>/`.
This early workflow used `git clone --recurse-submodules`. The pipeline tool that
automates fetching the whole gigarepo (an Unreal-Build-style orchestrator)
is future work — not part of this session.

Categories decided so far: `vessels` (OS services), `applications`
(support apps), `grimoire` (foundational libraries). The term **grimoire**
was invented for libraries (static or dynamic): linked code other artifacts
bind against, carrying no execution authority of its own — services are
vessels, libraries are grimoires. Recorded in `docs/nomenclature.md` and
accepted by `docs/adr/0101`.

## What this session did

1. **ADR 0171** (earlier): Effigy adopted as the native still-image codec
   direction, Proposed, with hostile-input gates.
2. **ADR 0172** (this session): gigarepo layout + grimoire term, Accepted.
3. **Created two PRIVATE repos** (MIT, README, semver tag `v0.1.0`, pushed):
   - `exec-anomalous-grimoire-effigy` → submodule `grimoire/effigy/`:
     the Effigy specification moved out of
     `specs/formats/codecs/image/effigy/`.
   - `exec-anomalous-grimoire-matrix` → submodule `grimoire/matrix/`:
     the Matrix codex (Archon scanner scaffold) moved out of `archon/`.
   - Note: `oculus/` also holds Matrix source but stays bundled until the
     final pass.
4. **Updated every Anomalous-side reference**: root `Makefile`
   (`archon-smoke`/`archon-check` now `make -C grimoire/matrix`), README
   (repository map, Archon prose, clone flag in Build and boot), ADR 0092
   and ADR 0171 path references, `specs/README.md` row, `.gitignore`,
   `AGENTS.md` (submodule rules: never edit a submodule from here — commit
   inside it first, then move the gitlink), and live notebook handoff paths.
5. **Link discipline**: files inside a submodule link back to Anomalous with
   absolute `github.com/exec-software/exec-anomalous/blob/main/...` URLs so
   they resolve embedded and standalone; Anomalous-side links into submodules
   stay relative. Verified with a relative-link checker (3 remaining broken
   links are pre-existing absolute local paths in October notebook logs).
6. **Fixed a pre-existing breakage found during extraction**: on 2026-11-09
   the shared runtime renamed its tools `nycompiler`/`nyinterpreter` →
   `nilcompiler`/`nilinterpreter`, but `archon/Makefile` (now
   `grimoire/matrix/Makefile`) was never updated, so `archon-check` had been
   failing for weeks. Fixed inside the submodule (Makefile, README, roadmap,
   matrix-issues, hello.mat comment); `make archon-check` and
   `make archon-smoke` now pass from the new location. **Known remaining
   debt:** `eidolon/Makefile` and `oculus/Makefile` still reference the old
   `ny*` names and are stale the same way (left untouched — unrelated work).
7. **Validation state**: link check clean (minus pre-existing), `archon-check`
   ✓, `archon-smoke` ✓, and the full AGENTS smoke list ✓ (15/15: smoke,
   fault, circle, control, rite, scheduler, supervision, shell-vessel,
   memory, interrupt, input-wait, shell, semantic-surface-transport,
   semantic-presentation, normal-exclusion). `make check` cannot go green on
   this host for TWO pre-existing reasons unrelated to this change:
   - the pinned `/usr/bin/true` / `ld-linux` hash gate
     (`xtask: installed true/interpreter hashes changed`) — documented as an
     environment mismatch in the prior Effigy session log;
   - the intermittent xtask test
     `desktop_dev::tests::graphical_run_copy_outlives_build_lock_and_isolates_concurrent_launchers`
     (panics at `desktop_dev.rs:938` re-acquiring the workspace flock) — a
     pre-existing fork/fd-inheritance race: it passes in isolation and under
     some full runs, fails under parallel load. Fixing either is separate
     work. Everything up to those gates compiles and passes.

## Blockers and standing decisions

- **Push blocker (unchanged, pre-existing):** local `main` tracks an
  archived read-only `private-history` remote (403) and has NO merge base
  with `origin/main`. Anomalous-side commits stay local until the repository
  history question is settled. The two new submodule repos push fine.
- Both new repos are **private until audited and release-candidate**, by
  explicit owner policy; the main Anomalous repo is public, so outside
  clones see an incomplete tree until then.
- Versioning follows the Execute scheme: semver `vX.Y.Z`, release candidates
  `vX.Y.Z-rc.N` (sometimes short `vN` aliases; antimatter is at v66).

## The plan going forward (owner-stated)

Done in this session (marked ✓):

1. ✓ `seed.md` in each repo — this file, plus `grimoire/effigy/seed.md`,
   `grimoire/matrix/seed.md`, and `exec-anomalous-linux-a2eruntime/seed.md`.
2. ✓ Finished the matrix extraction: validation (archon targets, link
   check, full smoke suite) and commits; Anomalous-side commits are local
   (push blocker above).
3. ✓ **`exec-anomalous-linux-a2eruntime` — PUBLIC repo created and seeded**
   (README, seed, CONTRIBUTORS, CONTRIBUTING, MIT, `v0.1.0`): a Wine-like
   framework for running Anomalous ABI programs on Linux, fundamental to
   cross-debugging. No code yet — implementation is a later owner session;
   it is not yet an Anomalous submodule (wires in at `linux/a2eruntime/`
   when code exists).
4. ✓ Added contributor lists to Anomalous, Effigy, Matrix and A2E Runtime.
   See [Contributors](CONTRIBUTORS.md) for the current Anomalous credits.
   Each new repository also received a contribution guide.
5. **Deferred on purpose:** building the Effigy reference oracle — instead a
   `seed.md` was placed in the codec repo to get it ready for later. Oracle
   = golden encode vectors (opaque RGBA8, one zstd tile) + deterministic
   hostile-input corpus from `hostile-input-plan.md` + measured PNG
   comparison, per ADR 0171 gates.
6. **Final pass (owner's, later):** the pipeline tool, moving remaining
   supporting projects, category review (Applications, Beholdd, Axiom,
   Lambda, HAG), deciding whether Oculus moves, short `vN` tag aliases,
   wiring a2eruntime in as a submodule, and the two pre-existing
   `make check` blockers (hash gate pins; xtask flock race).

## Vocabulary quick reference

- **grimoire** — library (static or dynamic). Category folder `grimoire/`.
- **vessel** — service running on the kernel (existing term).
- **codex** — a body of Matrix source + docs in its own repo (Archon codex,
  Effigy spec codex).
- **gigarepo** — the whole multi-repo structure described in ADR 0172.
- Occult terms: exactly as in `docs/nomenclature.md`.
