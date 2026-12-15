---
title: "Anomalous — NIL Bundled Standard-Library Map"
date: 2026-12-15
tags: [nil, matrix, stdlib, maps, conformance]
status: active
---

# NIL bundled standard-library maps

The unchanged `stdlib-map-construction.matrix` edition returns zero and
emits the SDK's three lines and 17 bytes in 639 Anomalous instructions.
Validation holds the original 246,899 bytes. Seven pinned catalogue
ranges account for 223,544 bytes. They include the unused collection
helpers and preserve three live Option layouts between the core enums.

Raw matches rise from 38 to 39 across 45 invocations and from 31 to 32
across 38 roots. All 45 unchanged editions refuse packaged admission.
The 44 other raw and packaged receipts match the previous ledger.
The final binaries also reproduce 2,075 earlier probe receipts.

Both authored bundles return 117 and write 38 bytes in the raw and
packaged paths. The fixture tests first insertion, replacement without
length growth, the old record returned during replacement, lookup
through the new record alias and the missing-key case. The compiler's
generated map and vector helpers execute through the existing plan.

The executor tests check that indexed replacement updates the shared
array and preserves references to the original record. Invalid record
layouts fail before mutation. The vector helper checks logical bounds,
and an out-of-range call to the array setter is a no-op. Admission
refuses altered catalogue ranges, dead calls to inert helpers and an
inconsistent Option alias or payload.

A review reproduced a length-cell width mismatch outside the original
fixtures. In the final profile both admission paths read back
`-2147483648` after writing `2147483648` through an alias, matching the
SDK. An ordinary wide array fails validation as a vector length cell.
The initial checks were stopped and restarted against the corrected
source.

All 18 repository and VM checks passed on the corrected revision using
the same 1,001 inventoried source files. Both native boot images and
the Ny boot transcript match the previous checkpoint byte for byte.
Linux loader checks used the retained, hash-pinned inputs. Older
replay binaries were archived and compared with their original files
to free workspace space.

The next pinned edition is `byte-access.matrix`. Its 356,067 bytes
include a larger catalogue. Six functions are reachable through
direct calls, using the console and three pure text or character
intrinsics. The exact SDK output is 35 bytes.

The pinned inputs and receipts are indexed in
`work/program-bundled-stdlib-map-2026-12-15`.
[ADR 0165](../../docs/adr/0165-qualify-bounded-nil-bundled-stdlib-map.md)
