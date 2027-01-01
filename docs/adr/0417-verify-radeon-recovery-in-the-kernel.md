# ADR 0417 — Verify Radeon recovery in the kernel

- Status: Proposed
- Date: 2027-01-01

## Context

The [hosted checks](0416-qualify-the-radeon-aperture-policies.md) run
the real Vesper policy. An operating system also needs to keep physical
resources reserved through an interrupted move, detect an obsolete
authorization and withhold success after a lost result. The current
Djinn kernel has no physical Radeon resource owner. The earlier
[firmware review](https://github.com/exec-software/exec-anomalous/pull/92)
exercises a simulated endpoint in a different platform build.

## Decision

Port the bounded PCI ledger and its configuration adapter into an opt-in
kernel check. Keep the transaction in the separately versioned
[Vesper Ny driver](https://github.com/exec-software/exec-anomalous-vesper-radeon/tree/d10af34d8865a5e30ea8314f0bae1ccc73a51c29).
A single boot processor calls it synchronously between memory publication
and device setup. The two fixtures have no PCI transport. One models
device actions and the other models their individual register effects.

1. Bind one parent window, occupied spans and original BAR0 to the exact
   reference function and generation. Consume an increasing, single-use
   approval for the complete request. Select only the smallest supported
   growth that satisfies it. Permit in-place expansion or disjoint
   relocation inside the same parent, with both extents held.
2. Require independent ownership, display detachment, idle engines,
   blocked submissions, absent mappings, DMA fencing, masked interrupts
   and an independent recovery display. A simulated owner supplies these
   conditions. A caller cannot declare them through a driver argument.
3. Require a PCI Express version 2, type 0 endpoint and compare the entire
   capability header on every sample. Require two matching observations
   of the conventional and extended links, identity, BARs, supported
   lengths, neighboring descriptors and assignment. Recheck the same
   lease and device state under exclusion before each effect.
4. Change only memory decoding in the 16-bit command register. With
   decoding off, relocate at the smaller size, then grow. Shrink before
   returning to the old address. Verify each effect and the independent
   assignment before restoring decoding. Never treat a missing response
   as proof that an effect did not happen.
5. Accept a final result only when the driver's receipt, sealed outcome
   and fresh observation agree. A contradictory or missing result keeps
   both reservations charged and prevents new work, including after
   apparent rollback. For in-place restoration only the extension is
   released. A new approval or a repeated receipt cannot lift quarantine.

The test image selects the driver by reviewed gitlink and pairs the
generated object with an exact freestanding runtime archive. The builder
rejects cross-pairs, checks all three interface symbols and inspects the
entire linked executable for non-scalar instructions. The normal image
check rejects the interface and the simulated result marker. The kernel
accepts no new request from a program or a device. Dimension retains
read-only, separately authorized hosted observations.

## Tradeoffs

Requiring matching build digests means requalifying changed output even
for a compatible SDK. The simulated endpoint deliberately excludes other
valid PCI topologies. Neither this test nor a hosted render proves a safe
hardware mapping. A physical provider still needs independently verified
bridge windows, complete resource and alias accounting, isolation,
quiescence, reset, fallback scanout and a recovery path that outlives a
failed driver. Destroying a fixture between cases models separate machines.
A real owner may never discard the ledger to clear an uncertain result.

## Verification

Run the [guest check](../djinn.md#verify-radeon-recovery-in-qemu), then
run `cargo test --locked -p kernel --lib --features radeon_owner_test`
and `cargo test --locked -p xtask radeon_owner_smoke`. The host tests
cover conflicting assignments, stale authorizations, malformed endpoint
headers, interrupted effects, seal loss and receipt replay. The q35 run
must report seven endpoint cases and three register cases together, then
continue to framebuffer and interrupt readiness. Its result must identify
simulation and deny hardware access. The launcher verifies the mounted
Cargo members and Radeon before running the build.
