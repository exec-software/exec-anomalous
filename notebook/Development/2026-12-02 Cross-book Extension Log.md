# Bounded cross-book extension checkpoint

[ADR 0132](../../docs/adr/0132-qualify-bounded-cross-book-extension.md)
records the host-only NIL interpreter profile. It accepts compiler
`String` fields, exact empty concrete class declarations tied to record
layouts, and typed boolean output through builtin console calls.

The candidate returned zero from the untouched 5,180-byte
`cross-book-extension.matrix` edition after 121 instructions and issued
six acknowledged console writes. Its 27 bytes matched the pinned VM exactly.

```text
40
1
0
titlebar at 2
14
49
```

The edition SHA-256 is
`f53fd68b6699e66ab74ce8211db35c8624f363160ed34a288cb6cc742c3c2427`.
The pinned reference SDK is `4dad0512dfd3fa4e351f2816196cb48956f5442e`.

The proof replayed all 45 captured editions and rebuilt profile 15 probes
to reproduce all prior raw and production receipts. Profile 16 matches on
22 invocations across 16 of the 38 roots. The only new raw match is the
cross-book edition. All 45 production attempts refuse. The cross-book input
now reaches the authored-intent check and refuses there. Profiles 15 and
16 retain separate version tags and validation witnesses.

Two separately authored editions exercised production admission with
console authority and refused it under a zero ceiling. The plain-record
unset-field case confirms a typed refusal in Anomalous and the pinned
VM's integer-zero fallback.

The pinned compiler also built a separate Matrix edition with authored
main intent using `--no-context-registration`. Production admission with
console authority returned zero and matched all 27 console bytes from
the pinned interpreter. A zero ceiling refused it before execution.
Its SHA-256 is
`251e3e45a26abd7ab2d6bcbcc7a112212b9a1e4d4f8154900cb25ca1e68fb6f6`.
The unchanged corpus edition retains its own identity and refusal.

The source, oracle, exact edition receipts and complete replay are retained
under `work/program-cross-book-2026-12-02` in the qualification workspace.
All 18 repository checks passed on 842 frozen non-Markdown files. The
native manifest and mixed Matrix/Ny images matched the previous qualified
images byte for byte. The reference adapter reproduced 106 prior guard
receipts and passed nine additional checks.

Native execution of interpreted editions still depends on full corpus
qualification. See [ADR 0131](../../docs/adr/0131-prioritize-native-antimatter-next.md)
for the Antimatter Next milestone.

The next complete target is `cross-language.matrix`, invocation 19. Its
Matrix and Ny sources emit a concrete base, one derived class and a virtual
override. The interpreter needs to validate the class and method contracts,
retain the same object across an ancestor view, and select the override from
the dynamic class. The pinned interpreter reproduced the captured output.
