# ADR 0409 — Name Bionic's first allocator page

- Status — Accepted for the Android 16 x86-64 fixture
- Date — 2027-01-01
- Related — [Allocator page](0403-map-bionics-first-allocator-page.md) and [random state](0261-name-the-android-linker-random-state.md)

## Context

After the linker receives a 4 KiB page, it asks to name the mapping
`bionic_alloc_small_objects`. Returning success causes Bionic to use
that page and call `mmap` again at the same instruction. The two
allocation calls have the same stack pointer and all six arguments
match. Only the first call has a result.

## Decision

Keep the first twenty launches unchanged. Launch twenty-one publishes
the page at sequence 23. The observer checks sequence 24, the five
arguments to `prctl` and the masked spare register. It proposes 1 and
must see a refusal before 0 can complete the same pending call.

Bind the exact page and the 27 initialized bytes, including the NUL,
to the ticket immediately following publication. Prepare this change
with the three older names. Publish all four on the same scheduler
transition. On sequence 25, read the name again from the original
interpreter window and verify the page, both neighbours, the protected
image ranges, thread registration and the signal stack guard. The
caller may write to its page. Keep its contents out of the transcript.

Retire the caller without staging or returning a second page. Remove
the first page and its name before restoring image permissions. Never
use a matching argument tuple to substitute one ticket for another.

## Tradeoffs

This handles one known linker path. The second request will need a
separate allocation policy. Sharing the observer's exact name and
allocation checks keeps it in one executable page. Explicitly select
Linux-only services in the dispatch gate so the Android kernel fits
its existing resident limit regardless of whether the compiler inlines
the observer checks. The 578-record transcript needs more than 512 KiB.
Allow 576 KiB for this profile and retain the 4 KiB record bound.

## Verification

Run `cargo test --locked -p kernel --lib --features android_linker_test`
and `cargo test --locked -p xtask android`. Exercise the published
profile with `./djinn run -- android-linker-smoke` at both RAM sizes.
Check 25 requests, 24 returns and 104 native calls in launch twenty-one.
Replay must reject a copied earlier ticket, a different label or span,
a fabricated second result and a missing or reordered receipt.
Run the Linux loader entry, echo and cat guest checks after dispatch
changes.
