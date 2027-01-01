# ADR 0389 — Check live desktop boot records before replay

Accepted 2026-12-31 for the development image checks.

## Context

Qualifying the Uniscreen workspace package exposed two faults in the
development tools. Eight lower-priority image selectors still matched
a request that included the mixed native launch profile. A live workspace
also emitted six more boot records than the desktop verifier expected.
The Ny transcript checker required an explicit adapter record even for
archived captures that predate it.

## Decision

Keep the existing profile selection order. The direct selectors that
defer to native setup also defer to its mixed launch profile. Delegating
selectors inherit that decision.

The workspace test first verifies the no-device boot reports, including
the interrupt-time observations, using the shared verifier. It passes
the remaining records through the exact existing desktop lifecycle checks.
The captured transcript keeps every byte. This code is part of the Rust
xtask image verifier that already owns QEMU and its serial stream.

The live Ny guest continues to require the current boot sequence. Complete
line-terminated archives use the existing peer replay verifier. For
extracted rows without the final terminator, keep the explicit device
record requirement. A truncated old boot cannot stand in for a current
one.

## Tradeoffs

The two boot profiles share a verifier while keeping different interrupt
requirements. Historical evidence can still be replayed, but a live check
cannot opt into the historical format. The tool changes leave kernel
feature grants, network operations and device access unchanged.

## Verification

Run `cargo test --locked --package xtask` and `./djinn run -- workspace-smoke`.
The workspace test rejects changed network and desktop records. Check
the Ny live and replay tests with present, missing, duplicated and altered
adapter records. The profile precedence tests exercise every listed conflict.
