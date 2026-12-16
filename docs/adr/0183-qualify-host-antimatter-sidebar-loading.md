# ADR 0183 — Qualify Antimatter sidebar loading on the host

- Status — Accepted for host qualification
- Date — 2026-12-16
- Builds on — ADRs 0131, 0180 and 0182
- Amended by — [ADR 0184](0184-qualify-freestanding-antimatter-sidebar-loading.md) for sidebar array descriptor capacity

## Context

The Antimatter Next WebView calls `sidebar:load` with no arguments.
The application reads a single document, checks its version and
revision, validates the project tree and serializes a response. An
absent document selects the application's built-in default. A present
document can fail validation even when its JSON parses successfully.

The release-derived textual NIL edition contains 53 functions and
1,928 instructions. Its project validation uses a nominal array of
records, both as a parameter and inside a result. The existing desktop
profile has a different state grant and permits operations that the
sidebar does not need.

## Decision

Use host-only derivation profile 59. Require the sidebar read at bit 11
and console output at bit 0. Recompute the edition digest, intent and
service set on admission. Reject other preference imports, unrelated
grants and mismatched wrapper bodies. Leave the earlier profiles'
authority masks and limits unchanged.

The caller binds one immutable snapshot to the admitted edition. The
read request carries the edition identity, sidebar kind and sequence 1.
Consume the provider on the first attempt. Preserve the distinction
between absence, present bytes (including an empty document) and a
refused read. No path, write, clock or setup capability passes to the
program.

Check the single literal initializer for the sidebar default. Validate
the nominal project record's three fields in order and preserve its
identity across array creation, append, indexing and the result payload.
Admit the compiler's five identical option aliases only in this profile.
Reuse the checked conversion and byte access wrappers. Enable string
construction, numeric lexeme access and JSON serialization alongside
the shared read-only NILData operations. Keep object mutation and the
desktop array builders unavailable.

Limit the textual edition to 112 KiB and the control-flow graph to
448 blocks. Keep 64 functions, 128 constants and 256 labels. Execution
retains 128 array descriptors, 1,024 elements and 65,536 instructions.
Cap the supplied snapshot at 4,096 bytes and the response at 512 bytes.
The Linux application's larger storage limit does not enlarge this
provider. Refuse a response that does not fit before calling the sink.

## Qualification boundary

Run `make sidebar-preferences-proof` with the absolute private fixture
directory in `ANOMALOUS_SIDEBAR_PREFERENCES_FIXTURES`. Independently pin
the compiler edition, derived package, synthetic documents and captured
Linux responses. The snapshot provider has no access to expected replies.
Require exact bodies for default, saved, nested Unicode and boundary
examples. Distinguish malformed JSON, unsupported document structure
and invalid projects by the witness's return codes 42, 43 and 44. These
codes are local to the test entry point. Linux returns HTTP 422 for
those cases. Its error envelopes are outside this proof.

Check refusal, missing providers, changed package bytes, exhausted fuel,
workspace reuse and both sides of the input and output limits. Keep the
application, state, packages and captures private. A guest route needs
its own freestanding measurements, launch policy and response staging.
The existing renderer method set and normal image remain unchanged.
