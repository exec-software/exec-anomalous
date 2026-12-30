# ADR 0367 — Recheck Bionic's thread identity

- Status — Accepted for the pinned Android 16 x86-64 test
- Date — 2026-12-30
- Related — [Libc globals](0366-protect-bionic-libc-globals.md)

## Context

After initializing its libc globals, the pinned linker calls `gettid()`
twice at the same instruction. The calls have different stack pointers.
A trace of the syscall number and return value alone cannot establish
that both requests ran or that the original thread registration survived.

## Decision

Keep the first eighteen launches. In launch nineteen, require a fresh
scheduler ticket for each call at sequences 21 and 22. The observer
proposes a different ID first. Check the live word against the original
registration without consuming the ticket. Before returning the registered
ID, check that word again under the prepared reply. Keep the choice of
ID in the observer. A query cannot register a new word or install TLS.

Publish one `thread_reply` per call with its own refusal, projected frames,
and current and next correlations. Zero all six argument words and omit
scratch registers from each projected frame. Retain the full saved frame
in the supervisor. Check the guard, thread pointer, names, RELRO and libc
globals through retirement.

Hold sequence 23 at the one-page anonymous `mmap`. Only the exact tuple
`(0, 4096, 3, 0x22, 0xffffffff, 0)` qualifies. Retire the caller without
staging that allocation. Increase the recording limit to 448 KiB per boot
and retain the 4 KiB per-record limit.

## Tradeoffs

The extra launch preserves the earlier stop before either query, at the
cost of another interpreter startup and a larger recording. Extend the
existing Rust observer and replay verifier because they share a fixed
single-page executable and a measured binary protocol with the kernel
test. This adds no service, general thread API or Dimension contract.
A multithreaded program will need its own identity and lifetime model.

## Verification

Run `cargo test --locked -p kernel --lib --features android_linker_test`,
`cargo test --locked -p xtask android` and
`./djinn run -- android-linker-smoke`. At 96 and 320 MiB check each
refusal and return, the original word and read-only pages, both stack
pointers and the exact unanswered allocation. Compare the first eighteen
launches against the previous test and require full resource restoration.
Mutate each receipt and the held request independently to test replay.

[Guest measurements](../../notebook/Development/2026-12-30%20Android%20Linker%20Thread%20Queries.md)
