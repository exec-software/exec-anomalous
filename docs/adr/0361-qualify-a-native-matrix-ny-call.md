# ADR 0361 — Qualify a native Matrix-to-Ny call

Status — Proposed

Qualification — Passed in QEMU at 96 MiB and 320 MiB. Successful
execution dispatched 14 instructions. The exhausted task stopped after
two. Both runs observed 865,744 bytes of the guarded execution stack.

## Context

The native interpreter in [ADR 0215](0215-run-an-admitted-nil-edition-in-a-native-task.md)
qualifies a small, sealed profile-1 edition. Profile 2 already admits
direct calls to typed parameters and returns across books. A compiler-made
Matrix-to-Ny call passes the hosted profile-2 checks. Enigma needs evidence
that the same bounded edition can run in a native task before it depends
on application request/reply or durable object services.

## Decision

Add an opt-in `native_mixed_test` image. Its retained source is an exact
package built from a Matrix entry and a Ny arithmetic paragraph. The
Matrix entry passes an integer to Ny and returns the result. The native
task reads the sealed package through its task-bound edition handle. The
loader selects profile 2 with a workload ceiling of zero and uses the
existing Flow admission and execution workspaces in the private,
guarded setup arena. This extends the existing Rust interpreter route
for the proof. Its application fixture is authored in Matrix and Ny.

Run the exact same package in two separately retired tasks at different
arena bases. Allow 64 instructions in the first task and expect it to
return 42. Limit the second task to two instructions and require an
instruction-limit refusal. Verify that both tasks make zero console
calls, report the same edition identity, and restore their mappings and
authority at retirement.

## Tradeoffs

The fixture reuses the task lifecycle, sealed edition delivery, and
report validation already exercised by the interpreter. It selects one
small witness with the same input limit as profile 2. The full Enigma
provider needs a separately qualified edition and resource budget.
Request/reply, durable state, and entropy require separate task grants
and their own native proofs.

## Verification

Rebuild the retained edition from `tools/xtask/fixtures/native-mixed`
with the NIL SDK at `8445a2de` and compare the exact bytes.

```sh
fixture_output=$(mktemp)
"$NIL_SDK/nilcompiler" --quiet --no-bundle --no-stdlib \
  --no-context-registration -I "$PWD" -o "$fixture_output" main.matrix probe/math.ny
cmp "$fixture_output" mixed.nil
```

From the Anomalous root, run `./djinn run -- native-mixed-smoke`. The
runner derives the profile and manifest and verifies both tasks in QEMU
at 96 MiB and 320 MiB. The independent report check rejects altered
results, service grants, or incomplete teardown.
