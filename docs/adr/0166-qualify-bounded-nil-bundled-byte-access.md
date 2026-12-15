# ADR 0166 — Qualify bounded NIL byte and character access

- Status — Accepted for experimental host qualification
- Date — 2026-12-15
- Builds on — ADRs 0104, 0131 and 0165

## Context

The 356,067-byte `byte-access.matrix` edition includes the SDK's core,
collections and text catalogue. Its application calls five SDK wrappers
for byte access, length, construction and character conversion. The
catalogue also includes unused string-vector specializations.

## Decision

Select host profile 48 through `bundled_byte_access` and cap its textual
editions at 352 KiB. Authenticate the complete stock catalogue ranges
and preserve the edition bytes in the admission witness. Validate the
five exact wrappers as ordinary callable functions. Require the pinned
instruction positions for byte indexing, byte construction, byte
length and Unicode conversion. Referencing an inert declaration fails
validation, including in an unreachable body.

Use the existing text arena. Byte offsets and lengths refer to stored
bytes. Out-of-range reads return `-1`, and constructing a byte outside
`0..=255` returns empty text. The authenticated character wrapper narrows
the input to signed `i32` and encodes a valid Unicode scalar as UTF-8.
Invalid scalars fail with `scalar_conversion`.

Apply the existing console grant and authored main intent requirements.
Keep the earlier host admission routes available through their
established profiles.

## Acceptance

Compare the complete unchanged edition with the pinned SDK. Compile an
independent program to check byte bounds, Unicode width, signed narrowing
and invalid scalar outcomes. Verify that changed catalogue bytes and
unauthenticated instruction uses fail before dispatch. Guest execution
remains gated by
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
