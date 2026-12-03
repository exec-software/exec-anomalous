# Bounded cross-language dispatch checkpoint

[ADR 0133](../../docs/adr/0133-qualify-bounded-cross-language-dispatch.md)
records host profile 17 for concrete classes with one direct base edge.
The validated plan separates the static receiver view from the dynamic
object and binds virtual slots to implementations with exact signatures.

The unchanged `cross-language.matrix` edition runs 136 instructions,
returns zero, and commits seven console writes. All 33 bytes match the
pinned VM.

```text
42
secondary
84
primary
40
42
42
```

The 5,980-byte edition has SHA-256
`5fd166bae018b0a57784d359ee368a451b86f69acd9eeac38bdcc4df85fa2594`.
The SDK reference is `4dad0512dfd3fa4e351f2816196cb48956f5442e`.

A separately authored edition places the inherited field at a different
index in the derived layout, writes through the base view, and reads the
new value through the original derived handle. It returns 42 with output
`3\n6\n49\n41\n`. The final pair
distinguishes the override from the base implementation. A zero ceiling
refuses the edition before any console effect.

The pinned compiler generated a separate Matrix/Ny edition with authored
main intent and `--no-context-registration`. It passed production admission
with console authority and reproduced all 33 bytes. Its SHA-256 is
`5d6156d84bcb3ee03a0134df0434be2a09e0aaaaa53e23948929a1f4b2c7c511`.
The original edition still refuses production admission for missing intent.

The full replay reaches 23 of 45 invocations across 17 of the 38 roots.
Both lanes reproduce all 90 earlier profile 16 receipts. All 45 unmodified
editions still refuse production admission. The independent oracle
reproduces its 115 prior guard results and passes ten new dispatch probes.
Evidence is retained in `work/program-cross-language-2026-12-02`.

All 18 repository checks passed on 849 frozen non-Markdown files. The
native manifest and mixed Matrix/Ny QEMU images match their qualified
reference images byte for byte.

The interpreter stays in host qualification under
[ADR 0104](../../docs/adr/0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
See [ADR 0131](../../docs/adr/0131-prioritize-native-antimatter-next.md)
for the Antimatter Next milestone.

The next two retained targets are `classes-twin.ny` and `classes.matrix`.
They require abstract virtual slots, inherited nonvirtual calls and
single-parent ancestry two edges deep. The critical call is inherited
`Reader::relay`. Its frame receives a Reader view of the original concrete
object, so its nested virtual call still selects the concrete override.
Type-checking an abstract slot requires its signature before selecting a body.
