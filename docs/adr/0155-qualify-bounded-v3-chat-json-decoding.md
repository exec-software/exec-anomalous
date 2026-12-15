# ADR 0155: Qualify bounded v3 chat JSON decoding

- Status: Accepted for experimental host qualification
- Date: 2026-12-14
- Builds on: ADRs 0104, 0153 and 0154

## Context

Antimatter's retained `decode-chat-packet` uses NILData to read
JSON and `convert.try_to_i64` to parse an array size. Its closure
declares typed standard-library choices, including a Result that
holds an Option of a nominal NILData value. The compiler also
serializes repeated aliases for that Option.

## Decision

Use host tag 38 through `binary_v3::chat_json_decoder` and
`conformance::validate_binary_v3_chat_json_decoder`. Admit the
exact decoder choice schemas and bind each payload to its exact
integer, Boolean, text, record or nested Option identity.
`Result<Chat_packet,text>` uses the profile 36 layout.

Lower up to four identical Value Option aliases to one canonical
layout. Accept either retained alias spelling from the focused
decoder or application entry module. Require the canonical Option
and reject mixed aliases, record collisions and altered variants.
The maximum 15 raw rows cover the previous choices and these
specific additions.

Verify the four-instruction conversion wrapper and the exact
typed intrinsic. The checked plan selects the edition's declared
`Result<i64,text>` layout. Execution parses signed decimal text
in byte order and returns the integer or the pinned SDK diagnostic.
Checked accumulation preserves the signed i64 limits and the first
error. The request and conversion derive zero service grants.

## Acceptance

Run the exact retained decoder closure and its combined callback
fixture against the pinned VM. Check Boolean and nested Option
payloads, alias validation, signed limits, and the order of
malformed input and overflow. Replay earlier profiles and native
boot continuity. Native interpreter deployment follows
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
