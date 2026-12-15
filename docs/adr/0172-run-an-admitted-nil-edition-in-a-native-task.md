# ADR 0172 — Run an admitted NIL edition in a native task

- Status — Accepted for a default-off guest proof
- Date — 2026-12-15
- Builds on — ADRs 0092, 0101, 0103, 0104, 0131 and 0171

## Context

The Anomalous host executor matches the Matrix execution corpus.
The native manifest loader verifies a sealed package and records
admission. The next milestone requires an interpreter task that uses
the admitted witness, delivers the program's output through the
native ABI and retires with all resources released.

## Decision

Select `native_execution_test` explicitly for a separate boot image.
Build the manifest vessel with its optional `native_execution`
feature, then inspect and embed the measured profile-1 interpreter.
Reuse the native package reader, descriptor and task lifecycle.
Keep the manifest-only profile, the delivery-only profile and their
existing reports available under their original features.

The interpreter runs in userspace with an immutable witness from
manifest admission. Derive the workload console ceiling from the
task's console grant. Keep the file-read grant private to sealed
package delivery. The executor has a 64-instruction fuel budget
in the ordinary case and a 256-byte output budget. Its console adapter
checks edition identity, sequence and full acknowledgement through
the existing task-owned console. A fuel failure preserves any
previously acknowledged output.

Use a distinct versioned `ANXRPT01` diagnostic in the task's
private arena. It records admission or execution status, signed
return value, identity, read and console counters, and source line.
Keep terminal gate status zero and report the NIL result separately.
The report carries no authority. The kernel checks transport facts
and restores task, scheduler, mapping and frame accounting before
publishing the scenario record. The host oracle independently checks
the complete report against the pinned program and its expected
output.

The selected geometry has eight RX pages, two RW pages, a 128 KiB
private arena and a 32 KiB stack. Keep semantic derivation and
interpreter dispatch in separate call frames. Retain emitted stack
metadata and record the deepest touched stack word in each guest run.

## Acceptance

Boot at 96 and 320 MiB. Execute the original, compiler-authored
console edition and observe its greeting and zero return. Re-run
with two instructions of fuel to verify that acknowledged output
survives the failure. The same console package with no console grant
must refuse admission before execution. A separate admitted
arithmetic edition returns 42 without console output. Require
terminal completion, grant revocation, source release and restoration
of allocator, task and scheduler state in every case.

Inspect the artifact and exclude the interpreter payload and its
diagnostic from the normal image. Keep this proof scoped to the
admitted profile-1 operations and task-bound console. Antimatter
Next still requires the language and platform services used by its
application artifacts.
