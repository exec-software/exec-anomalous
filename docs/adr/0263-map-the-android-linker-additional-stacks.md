# ADR 0263 — Map the Android linker's additional stacks

- Status — Accepted for the pinned Android 16 x86-64 test
- Date — 2026-12-28
- Related — [ADR 0238](0238-map-the-android-linker-random-state.md), [ADR 0261](0261-name-the-android-linker-random-state.md) and [ADR 0262](0262-return-the-android-linker-scheduling-policy.md)

## Context

Bionic already has three pages of thread storage and one page of named
random state when it asks for 48 KiB of anonymous memory. Replacing either
allocation would invalidate pointers in the running interpreter. A
successful return also advances the ticket that owns the mapping name.
The next request can use fewer argument registers than `mmap`.

## Decision

Keep the first eleven launches. In the twelfth, require receipt 11
and the exact sequence 12 request for private anonymous read/write
memory. Reuse the observer's anonymous mapping operation. Refuse a
16 KiB proposal, a duplicate stage and a completion that tries to
return the random-state address. Preserve the caller and the staged
allocation through both latter refusals.

Plan the new extent at `0x180000000` with both existing extents occupied.
Use the existing three-allocation page-table and copy checks. Only
this Android launch needs room for twelve mappings in its circle.
Check all 49,152 bytes for zero before publication. The twelve data
pages and four table frames require two leases. Attach the third
extent to the same root under the prepared reply that advances the
name. Keep write permission and exclude instruction execution.

At the successor, check all three extents, both thread links, the
registered word, the stack guard and the full label. Require syscall
10 with the third base, length 16,384 and protection zero. Hold the
request. No pages lose access in this launch. The supervisor checks
the full frame and projects the three arguments for the observer and
replay. Clear the other argument slots and six saved registers in the
public frame. The preceding mapping reply still exposes all six inputs.

After returning to the bootstrap root, detach the stack allocation
first. Invalidate its translations and check the remaining owners before
freeing it. Repeat for the named allocation and then the thread storage.
Check accounting at each step and again after all three tasks retire.

## Consequences

The existing Rust observer shares its mapping and receipt checks to fit
the new exchange in one executable page. Extending it and its Rust
replay checker keeps the same protocol and the earlier launch checks.
This adds no SDK operation or service. Replay now requires twelve
launches, at most 192 KiB per boot and 4 KiB per record.

The placements and size are specific to this fixture. General allocation,
changing permissions within a live extent and registering an alternate
signal stack remain open. The pinned interpreter supplies comparison
evidence under [ADR 0240](0240-implement-restricted-foreign-abis-ourselves.md).
Its bytes stay outside the repository and the normal image.

## Verification

Use the [pinned inputs](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md). Run
`./djinn run -- android-linker-smoke` and compare the eleventh and
twelfth launches. Verify the refusal counters, return address, live
owners, pending protection request and resource restoration. Run
`cargo test --locked -p kernel --lib --features android_linker_test`
for the three-owner mapping and copy tests and
`cargo test --locked -p xtask android` for replay checks. See the
[guest measurements](../../notebook/Development/2026-12-28%20Android%20Linker%20Additional%20Stacks.md).
