# ADR 0147: Qualify bounded v3 text from byte

- Status: Accepted for experimental host qualification
- Date: 2026-12-04
- Builds on: ADRs 0104, 0141 and 0145

## Context

Antimatter Next's SSE parser builds the three-byte UTF-8 BOM and
searches event IDs for NUL using NIL's `text.from_byte` intrinsic.
Each call constructs a byte before concatenation or comparison.

## Decision

Use host tag 30 through `binary_v3::text_from_byte` and
`conformance::validate_binary_v3_text_from_byte`. Admit the exact
`INTEROP_CALL intrinsic text.from_byte 1 i64` record and the exact
annotated `nil.std.text` compiler wrapper after checking its name,
signature, marker and seven-instruction body. The operation
consumes an i64 and returns text with zero service grants.

An input from 0 through 255 creates a text value containing one raw
byte, including NUL and bytes that cannot form complete UTF-8 on
their own. Each successful construction consumes one byte of the 64 KiB text arena.
An integer outside that range returns empty text and uses no arena
capacity. A valid byte at capacity reports `text_limit`. The
existing console policy still requires its grant and valid UTF-8
without disallowed control characters.

Keep the original edition bytes in the identity. Authored intent
and the caller's ceiling continue to govern production admission.

## Acceptance

Compare the SDK-compiled SSE byte fixture and an independent
all-byte wire fixture with the pinned VM at zero grants. Check
BOM removal, NUL detection, signed bounds, arena exhaustion, and
publication of valid reassembled text. Replay earlier profiles
and boot continuity. Native interpreter deployment follows
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
