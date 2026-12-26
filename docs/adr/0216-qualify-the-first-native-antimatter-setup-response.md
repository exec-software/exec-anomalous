# ADR 0216 — Qualify the first native Antimatter setup response

- Status — Accepted for a default-off guest proof
- Date — 2026-12-15
- Builds on — ADRs 0104, 0131, 0154, 0155 and 0215

## Context

The profile-1 native interpreter can execute a sealed console package
and retire its task. Antimatter Next's first-run `setup:get` response
requires typed calls, Result and Option layouts, and a Boolean lookup
from JSON. Its Linux release supplies the observed reference bytes.

## Decision

Select profile 54 for the bounded textual NIL edition of the setup
witness. Retain the complete compiler output and authored main intent.
Check the exact textual console and NILData wrappers, and verify
redundant compiler Option declarations against the canonical layout.
Allow the existing NILData reader to retrieve Booleans as `true` or
`false` in this profile. A different JSON kind returns the typed SDK
error. Keep the earlier profiles' admission and operation policies.

Run the shared application setup paragraphs against a fixture state
adapter. The adapter recognizes the setup root and filename and
supplies the first-run fallback when modeling absent state. Independent
adapters supply malformed JSON and an invalid startup flag to the same
application code. Compose the application success body and emit its
bytes through the existing task-bound console.

Select a separate `native_setup_test` image. Its vessel admits sealed
profile-54 packages in userspace. Carry the result through the existing
execution report layout under the setup fuel policy and keep the
terminal gate status at zero. Reserve 2,048 instructions and 256
output bytes for each admitted task. Use 36 RX pages and a guarded
1.25 MiB arena for package storage and Flow workspaces. The measured
workspace constructors require a separate 1 MiB guarded stack in this
proof. The scalar interpreter keeps its existing geometry.

## Acceptance

Observe the exact Linux response from the pinned release with a
disposable profile. In the guest, compare the complete 113-byte body
before serial framing. Verify both invalid-state results, pre-dispatch
denial under a file-read-only launch, and resource restoration in all
four cases. Run both memory sizes under TCG and KVM and verify
normal-image exclusion.

Keep the private application inputs and response capture in the
local fixture directory. The public smoke harness accepts that
directory through `ANOMALOUS_NATIVE_SETUP_FIXTURES` and verifies the
input hashes before deriving the proof packages. Production application
startup, persistent state access and renderer hosting remain later
native integration steps.
