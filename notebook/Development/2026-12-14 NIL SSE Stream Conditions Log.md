---
title: "Anomalous — NIL SSE Stream Conditions"
date: 2026-12-14
tags: [nil, matrix, antimatter, execution, conformance]
status: active
---

# NIL SSE Stream Conditions

The compiler at NIL revision `4dad0512dfd3fa4e351f2816196cb48956f5442e`
reproduced both editions of the stream-condition fixture byte for
byte. The three predicates at `local_chat.matrix` lines 172, 177
and 178 match 37 instructions in the retained Antimatter server
after resolving generated names and literal indexes.

The pinned SDK returns 93 for the text and binary fixtures. Both
Anomalous host paths return 93 in 417 instructions with zero service
grants. The compiler uses a boolean field and an integer fallback
for the last predicate. The joined local feeds a conditional branch
directly.

Two independent wire fixtures confirm the new behavior. The text
fixture covers equal and unequal bytes, Unicode composition,
computed concatenation, embedded NUL and isolated non-UTF-8 bytes.
It returns 94 in 65 instructions. The branch fixture exercises
boolean true, boolean false and the integer zero fallback. It returns
95 in 46 instructions. A prior-profile control returns 96 and checks
integer inequality, text equality and the existing boolean cast.
All fixtures complete in the SDK and both Anomalous host paths.

Both host paths agree on 19 pre-execution refusals across the
new profile and its profile 33 controls. The cases include mixed
comparison types, ordered text comparison, noncanonical temporary
names, an undefined edge and mixed locals used outside the guarded
branch. The complete Antimatter editions exceed the current
bounded host edition limit.

The indexed-storage, typed-choice and binary profile receipts
reproduced. The binary corpus replay matched 28 invocations
across 21 roots and reproduced all 45 production refusals.
Both retained application inventories match byte for byte.

All 18 repository checks passed against 937 frozen non-Markdown
source files. The native manifest image, mixed Ny and Matrix
vessel image, and vessel transcript match the previous
qualification byte for byte.

## Full stream loop

A separate fixture preserves all 142 retained `accept-stream`
instructions and all 230 `feed-sse` instructions. It runs the real
SSE parser and the standard Result helpers. The harness supplies a
reduced turn record and stubs the packet, completion and settlement
callbacks. A real `data:x` event reaches the packet stub, then
`[DONE]` reaches the completion stub. Both SDK formats return 94.
Both profile 34 paths return 94 in 4,697 instructions with zero
grants. Profile 33 refuses the same fixture at admission.

The 62,986-byte binary lowers to 65,343 bytes, 193 bytes below the
64 KiB bound. A larger genuine-feed fixture reaches the decoded-text
cap. The current package and decode limits cover the passing case.

The next schema gate is the retained `Chat_turn.events` field of
type `array<antimatter::local_chat::Chat_event>`. The SDK runs both
the declaration-only fixture and its text-array control. Profile
34 admits the control and refuses the nominal record-array
declaration before executing any instructions.

[ADR 0151](../../docs/adr/0151-qualify-bounded-v3-accept-stream-conditions.md)
records the host contract. The compiler, VM, exact inputs and
receipts are indexed in `work/program-v3-accept-stream-conditions-2026-12-14`.
