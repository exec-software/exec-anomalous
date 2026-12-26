# ADR 0223 — Qualify the Antimatter desktop query on the host

- Status — Accepted for host qualification
- Date — 2026-12-16
- Builds on — ADRs 0131, 0218 and 0222

## Context

Antimatter Next reads desktop settings during renderer startup. The
application validates and normalizes settings, shortcut bindings and
macros. The release-derived textual NIL edition contains 79 functions,
130 constants, 299 labels and 3,109 instruction rows. Its 176,376 bytes
exceed the native loader's 64 KiB edition limit. The returned data can
also exceed the 512-byte body of the version-2 renderer session.

## Decision

Admit the textual edition under host derivation profile 58. Only this
profile can request the desktop snapshot. A complete manifest requires
the desktop read bit 10 and output bit 0. Re-derive both services and
the program identity before accepting an image. Refuse unrelated
authority, including setup and appearance reads.

The caller supplies the object. The read consumes its provider on the
first attempt, carries the edition digest and desktop preference kind,
and distinguishes absence, present bytes and refusal. The snapshot
limit is 4,096 bytes. A malformed snapshot reaches the application so
that its own fallback logic determines the response. The program has
no storage path, clock, commit or renderer dispatch operation.

Keep the existing single literal initializer model and check the
desktop global by name. Validate each imported wrapper and recognize
the compiler's direct byte helpers only in the uppercase routine.
The SDK compares text lexicographically by unsigned byte, including
embedded zeros. Its runtime character helpers read the first byte or
zero and construct one byte from the low eight bits. The separate
checked byte conversion returns empty text for out-of-range input.

Accept the nominal nested text option only when the inner and outer
payloads match their declarations. Normalize a mixed Boolean/integer
temporary for a logical copy only if every use of the destination
feeds a conditional branch. Reject a use that could observe a changed
integer value. Admit the additional NILData constructors, ordered key
lookup, numeric lexeme access, array append and canonical object
updates with fixed scratch, node, work and nesting limits. Check the
extra nesting introduced by append before writing an answer.

Profile 58 permits a 192 KiB edition, 80 functions, 136 constants,
320 labels, 640 control-flow blocks and 192 cumulative array descriptors.
The 1,024 array elements, 65,536 execution steps and 512 reply bytes
remain bounded. Earlier profiles keep their admission and execution
limits. The larger tables are host-only. A guest implementation needs
separate memory and transport qualification.

## Acceptance

Use `make desktop-preferences-proof` with the private fixture directory
in `ANOMALOUS_DESKTOP_PREFERENCES_FIXTURES`. Pin the original edition,
derived image, input snapshots and Linux replies independently. Require
byte equality for absent, saved and malformed state and after workspace
reuse. Verify missing and extra grants, provider refusal, fuel exhaustion,
insufficient output space and an oversized budget before dispatch.
No failure may publish a partial body in these cases.

Recheck the existing Matrix corpus and the native setup and appearance
sessions. Keep the application, snapshots, generated images and captured
replies outside the public tree. Desktop dispatch remains on Linux.
