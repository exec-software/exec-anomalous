# Bounded choice record fields checkpoint

[ADR 0136](../../docs/adr/0136-qualify-bounded-choice-record-fields.md)
records host profile 20. It binds canonical `Option` and `Result` forms
to exact nominal layouts and preserves their typed payloads in record
fields. Text equality compares decoded bytes through the existing bounded
text storage.

The 8,024-byte `stdlib-choice-in-record.matrix` edition returns zero after
192 dispatched instructions. Six console calls write all 69 bytes expected
from the pinned VM at `4dad0512dfd3fa4e351f2816196cb48956f5442e`.
The original edition has SHA-256
`76453d91db920c6fbf339e992b5bdb425abf7c1ebde1a501c88bf88a047dc28f`.

```text
WIDGET x12
unknown sku: GHOST
WIDGET x12
7
unknown sku: GHOST
absent
```

The independent alias fixture copies a success and an absence, replaces
both fields, and confirms the original values stay usable. The old success
still refers to the same mutated record. A computed tab and an escaped
literal tab compare equal. The fixture returns 42 with exact output
`42\n1\n0\n7\n1\n`. Unwrapping an absent payload returns `enum_shape`.
An unset choice field returns `record_uninitialized` before any effect.
The oracle records two policy contrasts. The pinned VM supplies integer
zero for an unset choice field and returns the actual payload when a typed
unwrap requests a different payload type. Profile 20 refuses both cases
under its exact field and extraction contracts.

The pinned compiler produced an intent-bearing copy of the corpus program
and a separate fixture using `Option<Command>` and `Result<text,text>`.
Both passed production admission with console authority and matched the
pinned VM. The second emitted `Open\nfailure\nnone\nready\n` using
the choice shapes found in Antimatter Next's window host and language server.
A zero ceiling refused both before dispatch.

The replay matches 27 of 45 invocations and 21 of 38 roots. Both lanes
reproduce all 90 earlier profile 19 receipts. All 45 unchanged corpus
editions still refuse production admission. The choice record target
now reaches the authored main-intent requirement.
The independent oracle reproduces 148 inherited checks and passes 13
additional positive, negative and policy-contrast probes.

All 18 repository checks passed against 867 frozen non-Markdown files.
The native manifest and mixed Matrix/Ny boot images and the mixed
vessel transcript match their qualified copies byte for byte.

The retained proof and inputs are in `work/program-choice-records-2026-12-02`.

The next retained target is the 3,158-byte binary NIL v5 edition at
invocation 5. Its textual counterpart already runs and emits `14\n`.
A bounded binary reader can share the common header and section contracts
with the v3 programs in the retained Antimatter Next package. The larger
application editions still require their own size, resource and authority
qualification.

The interpreter remains in host qualification under
[ADR 0104](../../docs/adr/0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
