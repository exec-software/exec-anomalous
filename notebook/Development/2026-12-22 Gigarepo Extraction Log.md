# Gigarepo Extraction Log — 2026-12-22

## What happened

The repository is too big for one mono-repo, and the vocabulary for
library-shaped projects did not exist. In one session:

- **Term: grimoire.** Anomalous's word for a library (static or dynamic):
  linked code other artifacts bind against, carrying no execution authority of
  its own. Services are vessels; libraries are grimoires. Recorded in
  `docs/nomenclature.md` and accepted with
  [ADR 0172](../../docs/adr/0172-adopt-the-gigarepo-layout-and-the-grimoire-term.md).
- **Gigarepo layout.** Repositories are named `exec-anomalous-<category>-<name>`
  and clone into the Anomalous tree at `<category>/<name>/`: `vessels/`,
  `applications/`, `grimoire/`. The main repo stays the kernel plus core specs
  and records. An Unreal-Build-style pipeline tool that fetches everything is
  future work — not built yet.
- **Two private repositories created** under `exec-software`, MIT-licensed,
  README'd, tagged `v0.1.0` (the organization's semver scheme):
  - `exec-anomalous-grimoire-effigy` → `grimoire/effigy/`: the Effigy
    specification (README, format-draft-1, hostile-input-plan) moved out of
    `specs/formats/codecs/image/effigy/`.
  - `exec-anomalous-grimoire-matrix` → `grimoire/matrix/`: the Matrix codex
    (Archon scaffold: source, fixtures, roadmap, issues) moved out of
    `archon/`.
- **Anomalous now pulls both as submodules.** The root Makefile's
  `archon-smoke` / `archon-check` targets point at `grimoire/matrix`; the
  codex Makefile defaults `NY_RUNTIME_DIR` to `../../runtime` (its embedded
  depth) with an override for standalone use. Cross-references from
  submodule files back into Anomalous use absolute
  `github.com/exec-software/exec-anomalous` URLs so they resolve embedded and
  standalone; Anomalous-side links into submodules stay relative.

## Decisions taken without a fresh owner prompt

- Repo names use the singular category segment (`grimoire`), matching the
  direct substitution of the user's `exec-anomalous-*library*-effigy` template
  with the nomenclature term; folder `grimoire/` parallels `vessels/`.
- The Matrix codex means `archon/` only. `oculus/` also holds Matrix source
  and stays bundled until the final pass.
- Private until audited and release-candidate, matching the stated policy;
  the main Anomalous repo is public, so outside clones see an incomplete
  tree until then.
- Historical notebook logs that mention `archon/` in prose were left as
  written; only live handoff paths were rewritten.

## Open items

- **Final pass:** the pipeline tool that fetches the whole gigarepo, the
  remaining supporting projects (Antimatter, HAG, Beholdd, NIL framework
  family, Lambda already live as repos — check what is still bundled),
  category review (Applications, Beholdd, Axiom, Lambda, HAG), and whether
  the Matrix codex stays under `grimoire/`.
- **Effigy oracle** (original task) now belongs in
  `exec-anomalous-grimoire-effigy`: golden encode vectors and the
  hostile-input corpus against `format-draft-1.md`.
- **Push blocker (unchanged):** local `main` tracks the archived read-only
  `private-history` remote (403) and has no merge base with
  `origin/main`, so Anomalous-side commits from this session stay local
  until the repository history question is settled. The two new submodule
  repos pushed cleanly.
- **Validation:** `make check`, the archon targets from their new path, and
  the smoke suite; boot changes none this session, so no VirtualBox run.
