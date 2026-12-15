# ADR 0141: Qualify bounded v3 text byte reads

- Status: Accepted for experimental host qualification
- Date: 2026-12-03
- Builds on: ADRs 0104, 0138, 0139 and 0140

## Context

Both retained Antimatter Next editions contain the `text.byte_at`
wrapper and `STRLEN` instructions. The pinned VM reports byte length
and uses zero-based byte offsets, including offsets inside multibyte
UTF-8 characters.

## Decision

Use host tag 24 through `binary_v3::text_bytes` and
`conformance::validate_binary_v3_text_bytes`. Include the profile 23
instructions and permit these two additional wire forms.

```text
STRLEN
INTEROP_CALL intrinsic text.byte_at 2 i64
```

Length consumes text and returns its decoded byte count. Indexing
consumes a text value and a signed i64 index. It returns the unsigned
byte value in an i64 or `-1` for a negative or out-of-range index. The
validator checks operand kinds before publishing a plan. Read borrowed
literals through the existing escape decoder. Read computed text
from its committed byte span. Both operations use the existing text
storage without allocating a new text value.

Recognize the passive `@intrinsic("text.byte_at")` marker on the exact
annotated `nil.std.text` wrapper after checking its signature and
complete body. The two operations require no service grant. Retain
original-byte identity, authored intent, the console ceiling and
the current execution bounds.

## Acceptance

Match a compiler-authored Ny edition and a wire fixture against the
pinned VM. Cover multibyte positions, decoded escapes, computed text,
empty text and signed index boundaries. Exercise both admission paths
under a zero ceiling. Refuse malformed types and call shapes before
dispatch. Replay earlier profiles and run repository regressions.
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md)
continues to govern native interpreter deployment.
