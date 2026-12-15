---
title: "Anomalous — Binary NIL v3 Execution"
date: 2026-12-03
tags: [nil, matrix, ny, antimatter, execution, conformance]
status: active
---

# Binary NIL v3 Execution

The pinned SDK at `4dad0512dfd3fa4e351f2816196cb48956f5442e` compiled
the qualified Matrix and Ny source programs to five-section binary v3
editions. Both retain their authored main intent. Compilation without
`--debug-info` preserves encoded instruction lines in the function
bodies.

| Exact v3 edition | Bytes | Return | Console |
| --- | ---: | ---: | --- |
| Authored Matrix meter | 1,409 | 7 | `meter\n21\n`, 2 writes |
| Authored Ny escaped literals | 577 | 0 | 20 bytes, 3 writes |
| Matrix meter without intent | 1,325 | 7 on the raw path | `meter\n21\n`, 2 writes |

The authored binaries and their text companions match the pinned VM.
The Ny output distinguishes decoded tabs and newlines from literal
backslashes and quotes. The raw witness accepts the unannotated Matrix
edition. Production admission refuses it before execution. A zero console
ceiling refuses both authored binaries with no output.

Tag 22 binds the original bytes through validation and execution.
Wrong format and wrong profile refuse.
Both exact Antimatter Next package editions refuse execution at the
64 KiB cap. The v5 replay reproduced all 90 prior raw and production
receipts, including 28 corpus matches across 21 roots.

All 18 repository checks passed against 887 frozen non-Markdown files.
An interrupted regression runner resumed at the interrupt boot.
The native manifest and mixed Matrix/Ny boot images and the mixed vessel
transcript match their qualified copies byte for byte.

The next measured Antimatter instruction forms are the runtime
`_int_to_string` and `_int64_to_string` calls. Each target appears twice
per package edition. The pinned and shipping VMs format the supplied
signed 64-bit value in both helpers. The explicit `CAST i32` in the
producer performs the 32-bit narrowing. Qualifying those exact interop
signatures can reuse the bounded integer-to-text operation.

The compiler, VM, byte identities, effect receipts and regression results
are indexed in `work/program-binary-v3-execution-2026-12-03`.
[ADR 0139](../../docs/adr/0139-qualify-bounded-binary-nil-v3-execution.md)
records the bounded host contract. [ADR 0104](../../docs/adr/0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md)
continues to govern native interpreter deployment.
