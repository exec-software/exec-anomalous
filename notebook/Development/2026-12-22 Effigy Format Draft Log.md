# 2026-12-22 Effigy Format Draft

## Intent

Evaluate whether a purpose-built still-image format is worth more than PNG
for Anomalous — security at the data level, HDR and alpha as first-class
channels, and transfer addressed in the schema rather than patched on
afterwards — then draft the spec and get the repository's document tree into
shape to hold it.

## Starting state

- Commit: `822e7a2` (specs/ tree + Effigy draft already checkpointed this
  session, before this log was written).
- Known gaps: no image decoder of any kind exists in the repository; RGB8 is
  the canonical boundary format (ADR 0024); HDR/alpha/color management are
  recorded non-goals in ADRs 0017, 0026 and 0038; HAG has no code here.
- Assumptions: a codec-level design can be evaluated against PNG without an
  implementation; the ADR 0017 parser doctrine transfers to a second codec.

## Work completed

- **Surveyed** how image data actually enters the system: raw RGB8 over the
  Rite patch, window surfaces, and the framebuffer; strict P6 PPM as the only
  parsed image file (Eidolon); PNG header-checked only in VirtualBox proof
  scripts; zero third-party image crates in `Cargo.lock`.
- **Evaluated** the two premises: embedded-data attack classes (metadata,
  polyglots, appended payloads, bombs) are eliminable by schema design, while
  decoder memory-safety bugs are not — they are addressed by the ADR 0017
  budget/fail-closed/fuzzing doctrine instead. PNG's inability to express HDR
  is structural.
- **Reorganized** normative specs into a new `specs/` tree by category
  (`system/`, `languages/`, `frameworks/nil/`, `tooling/antimatter/`,
  `formats/codecs/...`), moved `docs/architecture/` and `eidolon/docs/` into
  it, and rewrote every inbound and outbound link (1,084 relative links
  verified, zero broken). Updated AGENTS.md routing and the README repository
  map.
- **Drafted Effigy** at `specs/formats/codecs/image/effigy/` (since extracted
  to `grimoire/effigy/` in `exec-anomalous-grimoire-effigy`, ADR 0172): byte-level
  draft-1 (fixed 64-byte header, 16-byte tile directory, independent raw/zstd
  tiles, per-tile stored + decoded CRC32C, contiguous gap-free layout, four
  channels only, HDR formats with transfer/primaries tags, fail-closed
  budgets) plus the hostile-input plan and ADR 0171 (Proposed) with
  nomenclature entry.

## Evidence

| Check | Result | Artifact or command |
| --- | --- | --- |
| Link verification | 1,084 relative links resolve, 0 broken | Python walk over all `*.md`, URL-decoded targets |
| `make check` | 137 test suites `ok`; fmt and proof tests pass; fails at `xtask build-linux-loader-entry` on pinned SHA-256 of host `/usr/bin/true` and `ld-linux` — pre-existing environment gate, zero non-markdown files touched | `/tmp/opencode/make-check.log`; `tools/xtask/src/linux_loader_entry_artifact.rs:530` |
| Smoke/VM suites | not run — docs-only change | — |
| Push | blocked: `private-history` archived (403); `origin/main` shares no merge base with this branch | `git push`, `git merge-base main origin/main` |

## Decisions and discoveries

- **Observed:** the repository had no spec tree at all; the only true format
  specs were `eidolon/docs/` (nearly orphaned: 2 inbound files) and the
  gitignored `runtime/docs` HTML for NIL.
- **Observed:** local `main` tracks an archived `private-history` remote and
  has no merge base with `origin/main`; pushing is a decision for the
  repository owner, not a routine checkpoint.
- **Proposed:** Effigy as the format name (user-selected over Aether,
  Tincture, Shroud); ADR 0171 records direction with explicit acceptance
  gates — oracle, hostile-input corpus, measured PNG comparison — before the
  ADR or the nomenclature term can be accepted.
- **Decided:** specs live in `specs/`, decisions in `docs/adr`, observations
  here; PNG/JPEG/AVIF become import-only adapters; provenance stays in
  Reliquary, never in codec flags.

## Remaining work

- Reference oracle with golden vectors (Python first, Ny route later, per
  ADR 0016 gates).
- Execute the hostile-input plan; record fuzzing budgets and campaigns.
- Measure ratio/time against PNG on a named corpus before any "better than
  PNG" claim leaves the notebook.
- Decide the decoder isolation boundary (host tool → unprivileged vessel).
- Repository-owner decision on the push strategy for the diverged remotes.

## Handoff

Next concrete action: build the Effigy reference oracle against
`grimoire/effigy/format-draft-1.md`, starting with golden
encode vectors for opaque RGBA8 and one zstd tile, and wire the deterministic
corpus from `hostile-input-plan.md` as its first tests. Trap to not
rediscover: `make check` fails on this host at the pinned `/usr/bin/true` /
`ld-linux` hash gate regardless of the change under review — read that as an
environment mismatch, not a regression, until the pins are explicitly
reviewed.
