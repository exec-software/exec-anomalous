# ADR 0400 — Map Bionic's first allocator page

- Status — Accepted for the Android 16 x86-64 fixture
- Date — 2026-12-31
- Related — [Thread queries](0367-recheck-bionic-thread-identity.md) and [additional stacks](0263-map-the-android-linker-additional-stacks.md)

## Context

Bionic requests a private anonymous page after its two thread queries.
The caller already owns nine launch regions and three runtime mappings.
The newest of those mappings contains an inaccessible guard followed
by the registered signal stack. Attaching a fourth allocation makes
the guarded mapping an interior member of the page-table walk.

## Decision

Keep the first nineteen launches. In launch twenty, accept the exact
sequence 23 request for a 4 KiB page at a supervisor-selected address
of `0x1c0000000`. Require the observer to try an incorrect length, a
duplicate stage and a completion naming the existing stack allocation.
Each refusal leaves the same caller blocked on the same ticket.

The Android caller needs thirteen mappings only after this publication.
The veil retains three. Check all three older owners and the original
tree, including the missing stack leaves. Check every byte of the new
page for zero before allowing user access. Use the same prepared reply
to advance the three live names and publish the page as writable and
non-executable. Retain its data lease and four table frames until all
tasks have retired.

Hold the next naming request. Validate the five input words and the
initialized name, suppress the spare register, and leave the allocation
unnamed. Detach the new page before the stack, random state and thread
storage. Invalidate stale translations and verify the accounting after
each withdrawal.

## Tradeoffs

This adds one bounded composition to the existing Android profile.
Each allocation occupies a separate page-directory-pointer slot and
costs four private table frames. A general allocator will need denser
placement. Keep the existing Rust observer and replay verifier together
because they check the same fixed binary protocol and executable page
budget. No new service or SDK operation is required.

## Verification

Exercise the four-owner walks and current and suspended copy bindings
with `cargo test --locked -p kernel --lib --features android_linker_test`.
Run `cargo test --locked -p xtask android` and
`./djinn run -- android-linker-smoke`. Check both RAM sizes, the first
nineteen execution paths, the new page, the older guard, both protected
ranges and the original free frame counts. Repeat the Linux entry,
echo and cat guest tests.
