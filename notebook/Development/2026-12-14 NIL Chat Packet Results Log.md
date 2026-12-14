---
title: "Anomalous — NIL Chat Packet Results"
date: 2026-12-14
tags: [nil, matrix, antimatter, execution, conformance]
status: active
---

# NIL Chat Packet Results

The pinned NIL compiler at `4dad0512dfd3fa4e351f2816196cb48956f5442e`
rebuilt the original packet fixture byte for byte in both
formats. Its 152-instruction `accept-packet` body and the
20-, 21-, and 21-instruction Result helpers match the retained
Antimatter server after resolving literal indexes.

The harness supplies protocol decoder and settlement stubs. It
checks that the original callback appends two events from a
successful packet, accounts for UTF-8 bytes and records completion.
It also verifies settlement with the exact decoder error text. The
pinned VM returns 98 in both formats. Both profile 36 host paths
return 98 in 336 instructions with zero service grants.

A separate routing fixture preserves the callback and all three
Result helpers. Its distinct decoder stubs verify the flags sent
to Responses and Anthropic, as well as the resulting event content,
byte counts and completion flags. The original backlog guard accepts
a packet that brings the byte counter to 524,288. It settles the turn
on overflow while preserving the event array, counter and flags.
Both SDK formats and both host paths return 97. The host receipts
record 956 instructions with zero console effects.

An independent wire test returns 99 in 48 instructions. Mutating
a packet through its original handle is visible through
`Result.Ok`. A computed text error survives packing and
extraction. The SSE batch Result coexists with the packet type.
The retained completion callback returns 98 as a profile 35
control.

Both host paths agree on 20 pre-execution refusals and two
runtime faults. The verifier rejects an incompatible record
layout, schema, arity or Result type. A direct unwrap of the
opposite active variant reports `enum_shape`. Every
qualification receipt records zero console calls.

Profiles 14, 20 and 21–35 reproduced their receipts. The binary
corpus matched 28 invocations across 21 roots and reproduced all
45 production refusals. Both Antimatter inventories match byte
for byte.

All 18 repository checks passed against 945 frozen non-Markdown
files. The native manifest image, mixed Ny and Matrix vessel
image, and vessel transcript match the previous qualification
byte for byte.

## Decoder and stream boundaries

The real `decode-chat-packet` fixture matches all 36 retained
functions in its dependency closure, including the 174-instruction
decoder. The SDK decodes the fixture in both formats. The binary
has 11 enum rows and reaches the current profile's enum-table
bound before execution.

A separate fixture with an empty enum table reproduces the
13-instruction NILData request wrapper and exercises JSON
decoding, member extraction and a malformed reply on the SDK.
Both host paths refuse the `nildata.request` intrinsic before
execution. The fixture isolates the operation needed by the
real protocol decoder.

The SDK also runs a combined fixture with the original
`accept-stream`, `feed-sse` and `accept-packet` bodies.
A real SSE data fragment reaches the packet callback and produces
two chat events. Its decoder, completion and settlement callbacks
use stubs. The v3 edition is 77,960 bytes, 12,424 bytes over the
serialized limit. Both host paths refuse it before execution.

The compiler, VM, exact inputs and receipts are indexed in
`work/program-v3-chat-packet-results-2026-12-14`.
[ADR 0153](../../docs/adr/0153-qualify-bounded-v3-chat-packet-results.md)
