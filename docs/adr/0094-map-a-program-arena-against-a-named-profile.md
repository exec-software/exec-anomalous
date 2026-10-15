# ADR 0094: Map a program arena against a named profile

- Status: Proposed; review and qualification pending
- Date: 2026-10-15
- Builds on: ADRs 0049, 0090, 0092 and 0093
- Scope: How the kernel's owned-mapping core decides what arena a task may be
  given, and how a program-bearing task gets one larger than a native
  application's.

## Context

ADR 0092 selects a native interpreter as the execution route for NIL and
Matrix programs. ADR 0093 requires the thing being executed to state its
authority before it runs, and `program_descriptor` now carries that statement
across the launch boundary in an `ANPG` wire form. The remaining gap is
physical: no kernel path can map the task that would read one.

The owned-mapping core admits one arena geometry, and it admits it by literal:

```rust
// owned_execution.rs
if task_count != 2
    || arena_bases.iter().any(|base| !matches!(*base, 0x804000 | 0x814000))
{ return Err("owned_arena_profile"); }
```

`prepare_native_arenas` therefore admits exactly two tasks at exactly two
addresses, `prepare_profile` admits `code_pages` of 1 or 8, the arena's length
is the native application's fixed `arena_byte_count` of 32 KiB rather than a
parameter, and the entire `arena_bases` argument exists only under
`#[cfg(feature = "native_runtime_test")]`.

A program-bearing launch does not fit that, and not by accident.
`minimum_arena_bytes` is 64 KiB because an interpreter sizes its own heap,
where a native application's needs are known at build time and fixed. The
arena is a **bounded range** in `program_descriptor` for the same reason. So
the descriptor cannot be satisfied by the only geometry the kernel can map.

Retrofitting a scenario into `native_runtime_profile` was tried and does not
work: that profile grants 32 KiB per task, with `arena_frames` of 66 and
evidence pinned to `data_frames` 48, `leases` 12 and `zeroed_bytes` 262144.
Widening it cascades through all of those, and it contradicts the direction
already recorded for the interpreter's launch -- a new profile rather than a
widened bounded one.

## Decision

Make the arena geometry a **named profile** that the mapping core validates,
rather than a pair of addresses it recognises.

**1. Geometry becomes an explicit, validated parameter.** A profile names the
arena's base and length, the code page count, and the task count. The core
admits a launch by checking it against a profile rather than by matching
literals.

**2. A profile is checked before it maps anything.** Page-aligned, non-empty,
within the user address limit, and disjoint from the image, data, descriptor
and stack regions it will sit beside. That check runs *before* the task's own
extents are considered, so an incoherent profile is reported as the profile's
fault rather than as the task's -- the discipline ADR 0093's deployment
profile already established for the ELF image boundary.

**3. Existing geometry is one named profile and does not change.** The current
two bases, 32 KiB arena and eight code pages become the native application's
profile, holding the numbers it already has. A test asserts that the existing
entry point admits exactly what it admitted before, by comparing it against
that named profile rather than by restating the numbers.

**4. A program launch is a distinct profile, not a widened one.** It carries a
single task, a 256-byte `ANPG` launch region, and an arena bounded by
`minimum_arena_bytes` and `maximum_arena_bytes`. It is gated by its own
feature, so a kernel image built without it cannot map a program task at all.

**5. This record does not set the interpreter's arena size.** Consistent with
ADR 0093, the shape is decided here and the number comes when there is an
edition to measure. The profile bounds it; the build chooses it.

## Consequences

- A program-bearing task becomes mappable, which is what ADR 0092's execution
  route and ADR 0093's manifest both require before either can be exercised.
- The owned-mapping core gains a parameter and a validation step. It is shared,
  security-critical code reached by every profile family, so the equivalence
  test in decision 3 is the control that matters: no existing launch may be
  admitted by different bounds than before.
- A new feature means a new kernel image configuration and its own smoke, and
  one more build the qualification set has to cover.
- An arena base stops being self-evidently safe by being one of two constants
  and becomes safe by being checked. That is a better property, but it moves
  the guarantee from inspection to validation, so the validation is the thing
  to review.
- Because a profile is refused as a whole, a launch cannot be partially
  admitted: a geometry that does not cohere maps nothing rather than mapping
  what happened to pass.

## Alternatives

- **Lower `minimum_arena_bytes` to 32 KiB** so a program launch fits the
  existing geometry. Rejected: it weakens a published bound to suit the test
  harness rather than the workload, and ADR 0092's interpreter will exceed
  32 KiB regardless, so it buys an immediate demonstration and defers the same
  problem in a worse position.
- **Widen the native application's arena for every task.** Rejected: it
  charges every bounded application for the interpreter's needs, and the fixed
  32 KiB is a property worth keeping for a task whose requirements are known
  at build time.
- **Add a scenario to the existing runtime profile.** Rejected on measurement:
  the cascade through frame counts and pinned evidence above, and a recorded
  decision against it.
- **Prove the launch contract host-side only.** Not rejected as a step, and
  cheap, but it leaves unproven the one thing that is actually in doubt --
  whether the kernel can map and launch such a task.
- **Let the descriptor's arena range drive the mapping directly**, with no
  profile. Rejected: the descriptor is launch data written into a task's
  writable memory, and ADR 0049's precedent is that what the kernel admits is
  what the kernel inspected. A profile is the kernel's statement; a descriptor
  is the launch's.

## Follow-ups

- The program vessel, its kernel profile, and its smoke.
- `console_transport` over an application channel, once a granted console
  handle exists on the far side of a real launch.
- The interpreter's arena and image sizes, with its build profile (ADR 0092).
- Whether the native application's two arena bases should remain literals in
  its own profile or become ordinary validated values once the named-profile
  path has qualified.

Written for the NIL-on-Anomalous runtime work. ADR 0092 selects the execution
route, ADR 0093 states what the executed thing must say about itself, and this
one makes the task that would run it mappable.
