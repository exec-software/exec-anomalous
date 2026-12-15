# ADR 0153: Qualify bounded v3 chat packet Results

- Status: Accepted for experimental host qualification
- Date: 2026-12-14
- Builds on: ADRs 0104, 0150 and 0152

## Context

Antimatter's `accept-packet` callback receives a protocol
decoder's `Result<Chat_packet,text>`. It unwraps a successful
packet to append reasoning and content events. It unwraps a decoder
error to settle the turn with the exact error text.

## Decision

Use host tag 36 through `binary_v3::chat_packet_results` and
`conformance::validate_binary_v3_chat_packet_results`. Admit the
exact serialized schema
`nil::std::core::Result<antimatter::chat_protocol::Chat_packet,text>`
with ordered `Ok` and `Error` variants. The Ok payload resolves
to the declared nominal packet layout. The Error payload is text.

Check wire signatures, construction, variant tests and extraction
against this schema. The lowered signature uses the existing
typed choice validator. Execution uses the existing nominal record
handle and text value representation. A direct extraction of the
inactive payload reports `enum_shape`.

The binary type table can carry one packet Result alongside the
existing SSE choices. The new forms derive zero service grants.
Edition identity, authored intent and the caller's service ceiling
govern admission.

## Acceptance

Compare the original callback and the three specialized Result
helpers with the retained Antimatter edition. Run both outcomes
against the pinned VM with bounded decoder and settlement stubs.
Check aliasing, exact error text, coexistence with the SSE batch
Result and rejection of layout or operand mismatches. Replay
earlier profiles and boot continuity. Native interpreter
deployment follows
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
