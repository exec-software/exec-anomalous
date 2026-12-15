---
title: "Anomalous — NIL Bundled File Time"
date: 2026-12-15
tags: [nil, matrix, conformance, file-time, stdlib]
status: active
---

# NIL bundled file time

Profile 53 returns zero from the unchanged 249,553-byte
`file-time.matrix` edition and matches all 12 SDK console bytes.
It dispatches 134 instructions and seven file requests. The two writes
supply exactly `first` and `second and longer`. The replacement
reports 17 bytes. The final timestamp query observes the deleted file.
Each request carries the edition's SHA-256, a sequence and the
single filename selected by the caller.

The pinned SDK rebuilt the unchanged edition and the authored
variant byte for byte. Runs in fresh scratch directories match the
expected output and leave the fixture absent. The trace records the
two truncate writes, metadata queries and deletion. SDK file times
are signed Unix milliseconds.

The authored fixture returns 123 and matches all 29 SDK output bytes
with 12 file requests in both host lanes. It checks typed write
success, size and timestamp success or absence, successful deletion
and `Ok(false)` on the second delete. Both ceiling grants are
required. Missing providers and out-of-scope paths issue zero
requests. Provider refusal preserves the typed failure. Literal and
catalogue mutations, direct intrinsic references and dormant wrapper
calls are checked before dispatch. Additional cases cover an empty
write, an oversized write, the request limit and the cumulative
write budget.

The frozen probes match all 45 raw corpus invocations across 38 roots
and reproduce 2,861 earlier receipts across profiles 14 and 20 through
52. All 45 unchanged editions require authored entry intent in the
packaged lane. The test provider holds its single file in memory.
Native interpretation now needs a measured, admitted execution that
delivers output, retires and releases its resources in the guest.

All 18 repository and VM checks passed on the first attempt against
the same 1,032 inventoried source files. Both native boot images and
the Ny boot transcript match the previous checkpoint byte for byte.
Linux loader checks used the retained hash-pinned inputs.

The pinned inputs and receipts are indexed in
`work/program-bundled-file-time-2026-12-15`.
[ADR 0171](../../docs/adr/0171-qualify-bounded-nil-file-time.md)
