# ADR 0186 · Withdraw rights between supervised rites

Accepted for the architecture-neutral channel and the x86-64 Ny fixture on 2026-12-25.

## Decision

A supervisor that owns the channel can remove a nonempty subset of its
current rights for the exact running task and circle incarnation. The channel
must be idle. A missing bit, unknown bit, stale task, pending read or closed
channel rejects the entire change. A pending operation must settle before the
supervisor retries. No sequence, ledger entry or guest-visible callback is
created by the withdrawal itself. A new grant requires a new admission.

This is a supervisor operation in the kernel. The guest ABI stays unchanged.
A guest can still present the old mask. The next assessment consumes a
sequence and rejects that mask before the payload copy and actor check.
The withdrawal does not undo earlier effects, retract a queued message or
destroy an endpoint.

## Evidence

Extend the [link fixture](0183-qualify-ny-link-admission.md) with a third
launch of the same linking branch. The supervisor keeps attendance true,
allows the port declaration, then removes only `endpoint_send`. The effective
mask changes from 1796 to 1284 after sequence 2. The guest observes its
send denied at sequence 3 and uses its retained exit right at sequence 4.
No send body was copied. Queue depth stays zero.

The actor ledger holds sequences 1, 2 and 4. In the unattended comparison
the rights remain intact, so the actor check does run at sequence 3 and
records a refusal. The boot verifier checks both transcripts, including the
withdrawal's position and mask. Run `make ny-vessel-smoke` for the live
comparison and `cargo test -p kernel --lib rite::` for the channel rules.

## Limits

The fixture supplies the decision and its timing. Normal boot has no general
package launcher or authenticated permission interface. A revocation request
while a call is pending needs a supervisor that coordinates cancellation or
settlement and retries. Persistent audit, sign-in, policy transport and
revocation across several channels remain separate work.
