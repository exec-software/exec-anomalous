---
title: "Anomalous — Binary NIL v5"
date: 2026-12-03
tags: [nil, matrix, ny, execution, conformance, antimatter]
status: active
---

# Binary NIL v5

The pinned Matrix execution corpus uses two encodings for its source-debug
check. The unchanged binary at invocation 5 has 3,158 bytes and SHA-256
`e0bbd8408193c3c4991ab7e3104db032de77e0b7de0157b7c38f114c72c19887`.
Profile 21 returns zero after 28 instructions with one console write
containing `14\n`. The raw receipt matches the unchanged text edition at
invocation 4. Both match the pinned VM, including 23 source locations and 17
lexical bindings. The binary plan's instruction lines match the encoded
source lines. The binary corpus edition lacks authored main intent, so
production admission refuses it before execution.

The pinned SDK emitted separate authored-intent Matrix and Ny pairs. The
Matrix binary returns 7 and writes `meter\n21\n` with 32 source locations
and 42 binding snapshots. The Ny binary makes three writes totalling 20
bytes and preserves decoded tabs, newlines, literal backslashes and quote
characters. Both pairs match their text editions and the pinned VM. A zero
console ceiling refused the authored Matrix binary on both paths.

The new replay matches 28 of 45 invocations and 21 of 38 roots. Both lanes
reproduce all 90 profile 20 receipts and all 45 unchanged editions still
refuse production admission. The adapted VM oracle also reproduces 189
prior textual receipts. Framing checks refuse incomplete section coverage,
unknown versions and unknown flags before execution. Unit checks cover exact
opcode boundaries, authored intent, original-byte identity, insufficient
scratch and mismatch between the manifest and binary-derived authority.
A raw backspace in a binary constant refuses admission and raw validation.
The textual NIL escape represents a literal backslash and `b`, so lowering
it would change the value.

The retained Antimatter Next binary v3 desktop and server editions pass
the same framing reader with an explicit 3 MiB inspection limit. Their
sizes are 640,949 and 2,944,609 bytes. The desktop has 502 functions and
flags zero. The server has 1,165 functions and the type-annotation flag.
Both exceed the current 64 KiB execution limit. The SDK parser independently
reproduces the earlier static inventories in the inspection run.

The next application checkpoint is a streaming v3 inspection pass over the
types, function bodies and service operands in both exact package editions.
The previous SDK inventories provide parity checks. The server exercises
`@nil_tuple` type annotation metadata. The 17 remaining corpus refusals are
text editions and require separate qualification.

All 18 repository checks passed against 875 frozen non-Markdown files.
The native manifest and mixed Matrix/Ny boot images and the mixed vessel
transcript match their qualified copies byte for byte.

The retained evidence is in `work/program-binary-v5-2026-12-03`.
[ADR 0137](../../docs/adr/0137-qualify-bounded-binary-nil-v5.md) records the
bounded host contract. Native interpreter deployment remains gated by
[ADR 0104](../../docs/adr/0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
