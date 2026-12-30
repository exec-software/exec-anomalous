# ADR 0356 — Qualify native Enigma prerequisite boots

Status — Accepted

Date — 2026-12-29

## Context

[ADR 0063](0063-prove-native-durable-document-storage.md) checks a closed
guest's bytes on dedicated media before booting a fresh owner. [ADR
0183](0183-qualify-ny-link-admission.md) checks a native Ny vessel's attended
link, including denied delivery and withdrawal of the send right. [ADR
0215](0215-run-an-admitted-nil-edition-in-a-native-task.md) checks admitted
NIL execution under a native interpreter. Enigma can use these proofs to
establish its Anomalous prerequisites. Current kernels
also emit network discovery and interrupt diagnostics during boot. The
ordered host validators stopped on the added records even when the native
fixture exited successfully.

## Decision

Run the link, durable document, and interpreted NIL fixtures without a QEMU
network device. Require the kernel's absent-device report immediately after
memory readiness. The durable and interpreted NIL proofs continue through
interrupt initialization and require its five additional network diagnostics
between boot readiness and the interrupt readiness record. Check the record
fields and relations while allowing the clock counters to vary with the run. Pass the remaining
records through the original ordered boot and lifecycle checks.

This change belongs in the existing Rust host oracle so it can read the same
structured serial evidence in live and retained traces. The Ny vessel, the
kernel's delivery policy and the disk format have their existing contracts.
The oracles describe dedicated QEMU fixture configurations and need an
explicit update if their boot evidence changes.

## Verification

Run `cargo test --package xtask native_durable_smoke::tests`,
`cargo test --package xtask ny_vessel_smoke::tests`, and
`cargo test --package xtask native_execution_smoke::tests` for the transcript
checks. The durable tests exercise the successful and rejected media boots
and require the complete ordered diagnostics. The vessel tests refuse a
missing, misplaced or changed report.

Run `./djinn run -- native-durable-smoke`, `./djinn run -- ny-vessel-smoke`,
and `./djinn run -- native-execution-smoke` on QEMU. The durable proof requires
both memory profiles, cold boots, the independent extent check and rejection of
blank, corrupt and already initialized media. The Ny vessel must prove
delivery, absence of delivery after withdrawal, and release of the task and
link resources. The NIL execution proof requires both memory profiles,
exact console output, attributable failures, and release of its mappings
and task. A native Enigma service still needs its own admitted link,
storage adapter and commit/recovery proof.

Both Djinn commands passed on QEMU. The durable run completed four successful
boots, three media refusals, and an independent framebuffer capture. The Ny
run completed all six scenarios and its retained transcript passed the same
validator a second time.
