# ADR 0217 — Qualify scoped native Antimatter setup state

- Status — Accepted for a default-off guest proof
- Date — 2026-12-15
- Builds on — ADRs 0104, 0131, 0215 and 0216

## Context

Profile 54 runs the shared Antimatter Next setup code with a fixture adapter
that models first-run state. The saved-state path needs the same admitted
edition to consume independently provisioned bytes through its native grant.

## Decision

Profile 55 checks the zero-argument setup-state intrinsic in its exact
compiler-emitted wrapper. The wrapper exposes `Option<text>` to the
application. An absent object returns `None`. A present object returns all
of its bytes, including an empty value. The application owns JSON and schema
validation. Admission derives a snapshot grant and a separate console grant
from the edition. A missing grant refuses admission before execution.

The `native_setup_state_test` image uses a version-2 `ANPG` launch descriptor
with a scoped handle distinct from the edition and console handles. Service
bit 3 indicates that the little-endian handle at byte offset 56 is nonzero.
The layout retains the 256-byte descriptor width and the 128-byte terminal
report. The startup and report decoders for previous profiles keep their own
policies.

The kernel provisions one optional, read-only `setup.json` snapshot and
retains its source under separate ownership from the edition. The proof
imports pinned nonempty inputs from QEMU firmware configuration, and its
launch scenarios provision the absent and present-empty bindings explicitly.
Operation 6 requests one complete copy into the task's dedicated 4,096-byte
arena page. It accepts sequence 1 and offset 0. The gate
validates the task identity, grant and full destination before reading the
source. Status 7 acknowledges absent state, while a successful copy of zero
bytes identifies a present empty object. The kernel withdraws the task and
its grants before retiring the mappings and retained sources. The task supplies
no path and has no write authority for the snapshot.

The measured vessel keeps 36 RX pages, a guarded 1.25 MiB arena and a separate
guarded 1 MiB stack. The application uses the prior proof's limits of 2,048
instructions and 256 output bytes.

## Acceptance

Use one sealed edition at both memory sizes under TCG and KVM. Compare the
complete first-run and saved-state response bodies against the pinned Linux
release. Require malformed and empty snapshots to return the asserted
application error with no console output. Require both missing-grant cases
to refuse before execution. Verify task retirement, snapshot release and
normal-image exclusion.

The smoke harness accepts the pinned private inputs through the absolute
directory `ANOMALOUS_NATIVE_SETUP_STATE_FIXTURES`. Persistent application
storage and renderer hosting remain later native integration steps.
