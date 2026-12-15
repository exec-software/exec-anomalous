---
title: "Anomalous — NIL Chat Event Arrays"
date: 2026-12-14
tags: [nil, matrix, antimatter, execution, conformance]
status: active
---

# NIL Chat Event Arrays

The pinned NIL compiler at `4dad0512dfd3fa4e351f2816196cb48956f5442e`
reproduced the text and binary fixtures byte for byte. The 90
instructions in `acknowledge-events` and two 24-instruction
append sequences from `accept-packet` agree with the retained
Antimatter server after resolving literal indexes and generated
temporary names.

Both SDK formats return 95 for the authored fixture. Both host
paths return 95 in 670 instructions at a zero service ceiling.
The fixture verifies event order, UTF-8 byte accounting when
acknowledging events, and mutation through a retained record
alias after replacing the array field.

The previous fixture with the exact `accept-stream` body and
a `Chat_turn.events` initializer now returns 94 in 1,535
instructions on both host paths. That fixture stubs the feed
and application callbacks. The declaration-only fixture and
its text-array control also return 94.

The wire test returns 96 in 88 instructions. It forces array
relocation beside a live text array, updates a record through an
array alias and replaces the field while keeping the old array
readable. The capacity fixture stores 1,024 record handles, reads
the final one and returns 97. The next append reports `array_limit`.
An unset field reports `record_uninitialized`, and invalid
indexes report `array_bounds`. No test invokes a console service.

The host paths agree on six return fixtures, 17 pre-execution
refusals and four runtime faults. The declaration, constructor and
append cases reject mismatched nominal layouts. The full Antimatter
editions exceed the bounded host edition limit.

Profiles 14, 20 and 21–34 reproduced their receipts. The binary
corpus matched 28 invocations across 21 roots and reproduced all
45 production refusals. Both Antimatter inventories match byte
for byte.

All 18 repository checks passed against 941 frozen non-Markdown
files. The native manifest image, mixed Ny and Matrix vessel
image, and vessel transcript match the previous qualification
byte for byte.

## Stream and callback integration

A separate fixture combines the exact 142-instruction
`accept-stream` and 230-instruction `feed-sse` bodies with
initialization of `Chat_turn.events`. Its 63,015-byte edition
passes a real `data:x` event and `[DONE]` through the decoder.
The harness stubs the packet, completion and settlement
callbacks. Both SDK formats and both host paths return 94.
The host receipts record 4,699 instructions at a zero service
ceiling. Simplifying the harness assertions kept this case
within the existing decode bound.

The original 16-instruction `complete-turn` callback runs in a
separate fixture with settlement stubbed. Both host paths return
98 in 104 instructions. The pinned VM also runs the retained
152-instruction `accept-packet` callback with protocol decoders
and settlement stubbed. Profile 35 stops at its
`Result<antimatter::chat_protocol::Chat_packet,text>` schema.
The diagnostic pins the full callback and its three Result
helpers for the next slice.

The compiler, VM, exact inputs and receipts are indexed in
`work/program-v3-chat-event-arrays-2026-12-14`.
[ADR 0152](../../docs/adr/0152-qualify-bounded-v3-chat-event-arrays.md)
