# NIL framework

NIL is the Anomalous implementation-language family direction adopted by
[ADR 0016](../../../docs/adr/0016-adopt-ny-as-anomalous-implementation-language.md);
running NIL on Anomalous through a native interpreter is modeled by
[ADR 0092](../../../docs/adr/0092-run-nil-on-anomalous-with-a-native-interpreter.md).

The byte-exact and language specifications for NIL are not checked into this
repository. They live as compiled HTML in the runtime checkout under
`runtime/docs/` (gitignored):

- `runtime/docs/language-reference/` — language reference
- `runtime/docs/design/NIL-*.html` — design notes
- `runtime/docs/advanced/nil-format.html` — NIL object format
- `runtime/docs/release/v1-profile.html` — v1 profile

When a NIL specification is promoted into this repository, it belongs in this
folder. Working observations stay in
[notebook](../../../notebook/); decisions stay in
[docs/adr](../../../docs/adr/).
