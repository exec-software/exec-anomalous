# ADR 0175 — Qualify scoped Antimatter setup completion

- Status — Accepted for host qualification
- Date — 2026-12-15
- Builds on — ADRs 0104, 0131 and 0174

## Context

The renderer's Finish action calls `setup:complete`. The shared Matrix
implementation reads `setup.json`, sets a Unix-millisecond completion time
and clears the startup flag. It returns success after persistence. If the
file already records completion, the implementation returns the existing
state without sampling the clock or changing the file.

## Decision

Use derivation profile 56 for the pinned textual compiler edition. The
admission checker retains the edition and checks the exact setup snapshot,
commit, console and NILData wrappers. Matrix lowers the time expression to
`TIME_NOW`. Check and omit the compiler's inert helper and reserve its name.
The admitted program derives separate grants for snapshot reads, wall-clock
reads, setup commits and console output.

The profile admits the bounded NILData constructors, canonical rendering
and member updates used by the unchanged application paragraphs. They use
the existing JSON workspace and interpreter fuel accounting. A narrow normalization
recognizes the SDK's Boolean literal at its Boolean helper call. Earlier
profile grammars and grant ceilings retain their policies.

Use caller-provisioned services for one snapshot read, one signed
Unix-millisecond sample and one full-object commit. The application
supplies the commit bytes through the checked wrapper. The provider owns the
store and object identity. The snapshot and commit share the 4,096-byte
transfer limit. A definite refusal produces a typed application error. An
uncertain commit stops execution before it can report success or retry.

The host proof owns a disposable directory containing one setup object.
It synchronizes the staged file, renames it into place and synchronizes
the directory before acknowledging persistence. It exercises refusal
before publication and an uncertain outcome after publication. The guest
launch descriptor and read-only snapshot service retain their current
contracts. Guest durability needs a separately qualified provider.

## Acceptance

Capture the pinned Linux release's first-run and saved-state completion,
idempotent repeat and reopened responses. Feed the observed wall-clock
samples into the independently admitted Matrix edition. Compare the
complete success response and saved file bytes. Verify that repeated
completion preserves file identity and invokes neither clock nor commit.
Verify malformed state, missing grants and both publication failure
boundaries. Compile the core for the freestanding target and replay the
earlier native proof.

The public proof consumes the pinned local inputs through
`ANOMALOUS_SETUP_COMPLETION_FIXTURES`. Application source, raw responses
and saved files stay local.
