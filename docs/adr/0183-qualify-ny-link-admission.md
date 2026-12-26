# ADR 0183 · Qualify link admission in the Ny vessel

- Status: Accepted for the bounded x86-64 fixture
- Date: 2026-12-25

## Context

[ADR 0175](0175-enforce-authority-at-every-link-of-a-transaction.md) separates
five authority decisions. [ADR 0176](0176-give-programs-rites-for-the-links-and-keep-the-decisions-with-people.md)
defines three calls a program can issue. A kernel table test alone cannot
tell us whether a user-mode program gets the decision back or whether a
refused receive consumes the message.

## Decision

Run one inspected Ny image twice in the same linking mode under the
`ny_vessel_test` feature. Its supervisor assigns an agent with the same
rights and consequence classes at each launch. Only attendance changes.
The program cannot set attendance, grant an exposure, bind endpoints or
choose the permitted purpose. The test treats a send as outward while
keeping all traffic on a private loopback.

The supervisor admits one task with a fresh circle and checks the active
address space at the gate. It provisions two task-owned IPC endpoints,
one destination sigil, one exposure and one bond. The channel checks the
actor before copying the body. The link service then checks the admitted
body against the corresponding tables. Record an actor decision separately
from the result of the link operation.

| Check | Evidence required by `make ny-vessel-smoke` |
| --- | --- |
| Expose | Reject an unlabelled port, then accept classification 1 at the provisioned origin. |
| Emit | Derive the outgoing classification from the port. |
| Connect | Carry the value on the granted bond to the destination under the task's sigil. |
| Use | Refuse purpose 99 with queue depth one. Deliver exactly `hello` once for purpose 7 and return to depth zero. |
| Act | With identical rights, refuse the unattended send before copying its body. The queue stays empty. |

The attended guest exits 43 after comparing the received text. The
unattended guest exits 22 after observing the denial. Retire the channel,
shut the port, revoke the bond, withdraw the rules, sigil and endpoints,
then check task, mapping and frame accounting on each exit.

Keep the gate and bounded native text adapter in the existing freestanding
binding. The private inspected header now has fourteen 64-bit words, including
three return sites for these calls. This is an internal fixture format.
The shared rite layouts stay unchanged. Extend the existing Rust artifact
inspector and transcript verifier so live and replayed boots use the same
checks. The program logic remains in Ny and Matrix.

## Alternatives

A mock callback would miss the privilege transition and IPC queue. Granting
every operation to an attended host would miss the actor check. Allowing
the guest to request its own attendance would let it decide its own policy.

## Consequences

The proof uses one fixed image and fresh private tables. The normal image
excludes it. It establishes neither communication between independent
packages nor a general loader. Production admission still needs authenticated
package editions, principals and decisions, live grant revocation, an
observable attendance source and durable policy and audit storage.
