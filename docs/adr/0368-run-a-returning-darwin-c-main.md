# ADR 0368 — Run a returning Darwin C main

- Status — Proposed
- Date — 2026-12-29
- Related decisions — [0240](0240-implement-restricted-foreign-abis-ourselves.md), [0313](0313-initialize-darwin-library-dependencies.md), [0314](0314-discover-darwin-images-at-boot.md) and [0358](0358-verify-boot-reports-by-profile.md)

## Context

The external programs in ADR 0314 call a private entry point, provoke
`EBADF`, retry with exactly ten bytes and call `_exit` themselves. Even
an ordinary C hello program has to know the test sequence. The Ny
service already handles a first successful write, but its assembly
entry expects a refusal before it will resume the service.

## Decision

Keep the two-provider discovery disk and the existing Darwin selectors.
Give the [runtime](https://github.com/exec-software/exec-anomalous-grimoire-darwin/tree/8cd88102d9f132937c26bdab2eb15c2213c7ec14)
responsibility for calling `int main(void)` after initialization and
passing its 32-bit result to `_exit`. The
[public example](https://github.com/exec-software/exec-anomalous-dimension/blob/a4b7c34db09958044ef1ae6564895294d3ca9e0b/code/tests/darwin_main.c)
imports only `write`. An optional call to `__error` gives the executable
a direct dependency on the reply library. Both graphs use the same
initializers and the same guarded errno cell.

Select the contract from the resolved executable. The
[adapter](https://github.com/exec-software/exec-anomalous-crates-macho-adapter/tree/bbdab3bcdc2cea1c1fe5839719d1a082c5200e1a)
recognizes the initializer sequence, the call into client code, the
status transfer and the call through the resolved exit stub. At the
write, check both the C call site and the live return address back to
the shim. At exit, the shim must have reused the same stack slot for the
exit call. The two observations avoid depending on a particular frame
pointer convention in C.

Permit a single complete stdout write of 1 to 256 bytes. Read the bytes
from the admitted constant section and exclude only its final NUL.
Bound the copy before dispatch. The [Ny service entry](https://github.com/exec-software/exec-anomalous-vessels-darwin-veil/tree/31c4b742bfe8675fec6a3765b21cffabd4b609a1)
accepts a success either immediately or after one refusal. The kernel
checks the specific sequence selected for that client.

Extend the existing Rust host verifier alongside the kernel so that
live runs and offline replay share the Mach-O resolver and the boot
record checks. A second implementation of the resolver in a new tool
would give the same log two possible interpretations. The Ny service
still owns the call policy.

## Alternatives and consequences

A digest allowlist would require an OS change for every program.
Choosing a path from the first observed trap would also let a missing
refusal silently change the contract of an older client. Recognizing
one entry sequence admits separately compiled programs while retaining
the old checks. A different startup sequence needs its own review.
The stack samples establish the expected call state at two points.
They are neither a complete control-flow trace nor proof of authorship.

This test supplies no arguments, environment, general C library or
exit handlers. Success requires a zero status and resource restoration.
A nonzero return reaches the exit trap and fails the test. The 256-byte
limit and single write keep the existing bounded capture and service
lifetime.

## Verification

Follow [Returning from Darwin C main](../optional-runtime.md#returning-from-darwin-c-main).
Run the kit at 96 and 320 MiB, check the 15 output bytes and replay each
log with the other discovery client. Exercise both dependency graphs
and the 1- and 256-byte limits. Reject empty and 257-byte messages,
an incorrect count, a second write and a nonzero status. Change either
return address or remove the network records and require replay to fail.
Run the original discovery and startup checks to cover the refusal path.
