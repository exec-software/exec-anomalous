# ADR 0416 — Qualify the Radeon aperture policies

- Status: Proposed
- Date: 2027-01-01

## Context

A renderer can produce a correct frame while the CPU sees only part of
video memory. The hosted renderer also runs with Linux managing the GPU.
Its pixel comparisons cannot establish that Anomalous can move the live
BAR0 mapping or recover a partially completed move.

## Decision

Select Vesper Radeon v19 as one independently versioned unit under
[ADR 0386](0386-a-version-is-only-a-number.md). Keep the Workspace, Oculus
and runtime selections intact. Run the driver's own Ny policy fixtures
through two explicit Djinn commands. The same table supplies the command
list, the requirement to verify the Radeon gitlink and the selected script.
Only the fixed `smoke` operation is available through these entries.

The first fixture checks the observed aperture and proposed size. The
second checks a simulated transaction with old and proposed reservations.
An uncertain result must retain both reservations until ownership can be
established. A fixture failure is returned directly to the caller.
No new kernel operation, device grant or application interface is exposed.

## Tradeoffs

A developer can check the same pinned policy on a host without a Radeon.
The checks require a matched compiler, assembler and freestanding runtime.
They cannot establish device isolation, quiescence, a trustworthy parent
resource window, safe reset or a working fallback display on a physical
machine. Those remain prerequisites for hardware changes.

## Verification

Run both [aperture checks](../djinn.md#check-the-radeon-aperture), then run
the existing SDMA policy and memory fixtures. Run the Djinn tests in
`tools` to check exact component selection, rejected arguments, unavailable
probe names and failure propagation. With the full public components and
guest runtime, run `./djinn run -- uniscreen-radeon-reference` under Mesa
software rendering. Compare guest frames and restored Canvas and desk
selections against the preceding driver. Reverting the pin requires the
matching inventory and removal of the new commands in the same change.
