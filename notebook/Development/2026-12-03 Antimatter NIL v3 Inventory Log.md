---
title: "Anomalous — Antimatter NIL v3 Inventory"
date: 2026-12-03
tags: [nil, matrix, ny, antimatter, execution, conformance]
status: active
---

# Antimatter NIL v3 Inventory

The host inspector walked both unchanged editions in the qualified Linux
Antimatter Next package under a 3 MiB inspection cap. Each complete report
matched the NIL SDK at `4dad0512dfd3fa4e351f2816196cb48956f5442e`
byte for byte. The SDK helper checks its flat and structured readers and
compares the legacy rows with the previously retained inventory.

| Measured in the editions | Desktop | Server |
| --- | ---: | ---: |
| Bytes | 640,949 | 2,944,609 |
| Functions | 502 | 1,165 |
| Encoded instructions | 14,574 | 63,462 |
| Structs and fields | 20 / 65 | 66 / 351 |
| Enums and variants | 55 / 136 | 127 / 266 |
| Function annotations | 127 | 161 |
| Direct interop sites | 140 | 185 |
| Unique interop targets | 127 | 156 |
| Unique interop signatures | 132 | 160 |

The desktop has 117 `intrinsic`, 10 `runtime`, 9 `std_sys` and
4 `std_time` sites. The server has 154 `intrinsic`, 10 `runtime` and
21 `std_time` sites. These are encoded references across complete
editions. The desktop includes twelve different WebView targets. Both
editions retain function annotations describing intrinsics and interop.

The server's type-annotation flag preserves `@nil_tuple` on
`tuple<text,i64>`. The inspector checks both ordered field types, ordinal
field names and the ordinal field operands in its instructions. The desktop
repeats 9 identical enum rows across 3 names and the server repeats 65
across 10 names. Exact repetitions stay visible in the inventory. An
incompatible repeat fails type inspection.

A byte budget one byte short refused each edition without any report
output. A late malformed instruction and an inconsistent tuple field type
also withheld the report. The library returns section-relative offsets for
incomplete or unsupported records. A fresh execution replay separately
reproduced all 28 qualified corpus matches across 21 roots and all 45
production admission refusals.
All 18 repository checks passed against 881 frozen non-Markdown files.
The native manifest and mixed Matrix/Ny boot images and the mixed vessel
transcript match their qualified copies byte for byte.
The retained proof, SDK sources and candidate reports are indexed in
`work/antimatter-nil-v3-2026-12-03`.

[ADR 0138](../../docs/adr/0138-inspect-antimatter-binary-nil-v3.md) records the
host inspection contract. The smallest execution checkpoint recompiles the
authored Matrix and Ny fixtures without `--debug-info`. The pinned compiler
then writes v3 and keeps the function-scoped main intent. Shared decoding
can feed the existing bounded execution plan and console ceiling.
[ADR 0100](../../docs/adr/0100-qualify-native-program-console-transport.md)
records the native console transport.

The shipped package's runtime is pinned to
`9b0649588bc85a9bea040895f0a34e7ce7282d2f`. Its service audit will need
separate contracts for monotonic time, Unix epoch time and deadline waits.
The inventory also identifies the runtime conversions and WebView calls
that need provider mapping. The application-scale verifier and native
service mediation have separate gates.
