# ADR 0187 — Qualify Antimatter conversation loading on the host

- Status — Accepted for host qualification
- Date — 2026-12-20
- Builds on — ADRs 0131, 0183 and 0186

## Context

The Antimatter Next renderer asks for `conversations:load` with no
arguments. The application chooses a default for a missing document,
checks the snapshot version, revision and outer shape, then serializes
the result. A missing revision uses zero during validation. The reader
preserves the original fields and can accept documents that the writer
would reject. Access to a project tree must convey no access to messages.

## Decision

Reserve host derivation profile 60 for this query. Require exactly
`conversation_state_read` at bit 12 and console output at bit 0.
Recompute the edition identity, intent and services on admission. The
intent must be `Read the scoped Antimatter conversation state.` Check
both identical option aliases and the four compiler wrappers for the
scoped read, integer conversion, NILData and output. Only setup
completion may declare its clock and write wrappers. A shared wrapper
count cannot establish that permission.

The caller pins the application edition separately. Profile admission
verifies the program's service contract. It cannot establish that a
particular main function ran or that the program will write once.

Bind one immutable snapshot to the edition. The request identifies the
conversation kind, edition digest and sequence 1. Consume the provider
on the first attempt. Keep absence distinct from a present empty string,
invalid UTF-8 and a refused read. Pass no path, clock, setup grant, other
preference grant or write capability to the application.

Allow the read-only NILData operations `from_json`, `to_json`, `kind`,
`null`, `get`, `has` and `number`, plus `integer` for the revision
fallback. Preserve numeric text for checked integer conversion. Keep
object mutation and the desktop builders unavailable.

| Resource | Maximum |
| --- | ---: |
| Textual NIL edition | 64 KiB |
| Functions / basic blocks | 64 / 256 |
| Array descriptors / elements | 128 / 1,024 |
| Snapshot | 4,096 bytes |
| Executed instructions | 4,096 |
| Staged response | 2,048 bytes |

The usual NILData depth, node and work limits still apply within the
byte limits. Use the extended preference entry point with a bound
provider. Reject an over-budget launch before a read. Stage the reply
and publish it only on terminal success. A late fuel failure discards
even an acknowledged write. Leave the ordinary preference entry point
and earlier profiles' limits unchanged.

## Qualification boundary

Run `make conversation-preferences-proof` with the absolute private
fixture directory in `ANOMALOUS_CONVERSATION_PREFERENCES_FIXTURES`.
Pin the compiler edition, derived package, snapshots and Linux replies.
Keep reference bytes outside the provider. Compare success bodies
exactly. For Linux HTTP 422, check local result 42 for malformed JSON
and 43 for invalid snapshot shape or revision. These codes belong to
the qualification entry point. The HTTP error envelope stays on Linux.

Check wrong grants and providers, input and output boundaries, exhausted
fuel and workspace reuse. Keep the release, state and captures private.
This decision adds no renderer method, disk object or guest permission.
A guest implementation requires a freestanding memory measurement,
a launch policy and a separate read grant. Saving requires its own
revision and durability rules.
