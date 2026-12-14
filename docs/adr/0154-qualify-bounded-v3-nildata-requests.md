# ADR 0154: Qualify bounded v3 NILData requests

- Status: Accepted for experimental host qualification
- Date: 2026-12-14
- Builds on: ADRs 0104 and 0153

## Context

Antimatter's real chat protocol decoder uses NILData to read JSON.
The SDK compiler emits an annotated 13-instruction wrapper for
`nildata.request`. It accepts three text arguments and an i64 index
and returns a two-element text array.

## Decision

Use host tag 37 through `binary_v3::nildata_request` and
`conformance::validate_binary_v3_nildata_request`. Verify the exact
wire operation and argument types. When the compiler annotation is
present, validate the wrapper signature and the ordered argument
loads before lowering it.

Qualify `from_json`, `kind`, `has`, `get`, `size`, `at`, `text`
and `null`. Parse JSON iteratively, retain exact number spellings
and emit compact JSON with object members ordered by decoded key.
Reply cells carry the diagnostic and value, in that order. A success
has an empty diagnostic, while a JSON or lookup error has an empty
value. A valid request for a known operation outside the qualified
set reports `nildata_operation`.

Each request stages up to 64 KiB of decoded inputs and walks up
to 1,024 nodes using the SDK's nesting rule. The workspace charges
scanning, ordered comparisons and rendering to a run-local budget
of 1,048,576 work units. Exceeding these profile bounds reports
`nildata_limit`. Commit the reply through the existing text and
array arenas. The executor clears budget and scratch with the rest
of its run-local state.

The operation derives zero service grants. Edition identity,
authored intent and the caller's service ceiling govern admission.

## Acceptance

Check the retained wrapper against the pinned VM and compare exact
replies for compact JSON, text extraction, lookups, malformed inputs
and Unicode diagnostics. Exercise unsupported operations, typed
operand refusals, resource limits and scratch reuse. Replay earlier
profiles and boot continuity. Native interpreter deployment follows
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
