# Bounded disjoint class inheritance checkpoint

[ADR 0135](../../docs/adr/0135-qualify-bounded-disjoint-class-inheritance.md)
records host profile 19 for up to two disjoint parent branches. The interpreter
checks the inherited layouts and method ownership before dispatch. Both
views share the same allocation and each can access its own declared fields.

The untouched `class-dispatch.matrix` edition returns zero after 102
instructions and five console writes. Its 18 output bytes match the
pinned VM at `4dad0512dfd3fa4e351f2816196cb48956f5442e`.

```text
42
99
42
7
sensor
```

The 6,528-byte edition has SHA-256
`f329e5ef7e25ab604bdfc0c6d76cb87464b0390e8bf9c2d7b25f5aaa9616ea12`.

A separate edition writes an integer through the reader view and text
through the tagged view. The original object reflects both mutations.
The override through the reader view returns 50 and the tagged method
returns `sensor` through both the tagged view and the concrete receiver.
The edition returns 42 with exact output `50\nsensor\nsensor\n40\n`.
A read of the reader field through the tagged view fails validation.
A zero ceiling refuses the intent-bearing edition before console effects.

The pinned compiler also produced a separate Matrix edition with authored
main intent and `--no-context-registration`. Production admission with
console authority reproduced the complete reference output. Its SHA-256 is
`cc2c639ac98514160068806f1214315bc62601ee9e5c15347104ac412c1cd7d9`.
The untouched corpus edition still needs authored intent.

The full replay reaches 26 of 45 invocations and 20 of 38 roots. Both lanes
reproduce 90 earlier profile 18 receipts, and all 45 unmodified corpus
editions refuse production admission. The independent oracle reproduces
137 earlier checks and passes 11 focused probes. Evidence is retained in
`work/program-disjoint-classes-2026-12-02`.

All 18 repository checks passed on 861 frozen non-Markdown files. The
native manifest and mixed Matrix/Ny images match their qualified copies
byte for byte.

The next retained target is `stdlib-choice-in-record.matrix`. It uses
concrete `Result<Item,text>` and `Option<i64>` values as record fields,
with typed payload construction, matching and extraction. It also compares
decoded text values. Antimatter Next already uses both choice families in
record fields for window commands and language-server state.

The interpreter remains in host qualification under
[ADR 0104](../../docs/adr/0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
