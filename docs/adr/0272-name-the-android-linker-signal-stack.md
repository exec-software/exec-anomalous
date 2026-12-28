# ADR 0272 — Name the Android linker's signal stack

- Status — Accepted for the pinned Android 16 x86-64 test
- Date — 2026-12-28
- Related — [Random-state name](0261-name-the-android-linker-random-state.md), [stack guard](0267-protect-the-android-linker-stack-prefix.md) and [signal stack registration](0270-register-the-android-linker-signal-stack.md)

## Context

Bionic names its alternate signal stack after registering it. The
allocation spans twelve pages, but the first four are inaccessible.
The existing random-state label covers an entire allocation. Reusing
that rule here would either reject the request or name the guard too.

## Decision

Keep the first fourteen launch boundaries. In launch fifteen the Linux
veil checks the five arguments of the naming request. A proposed result
of 1 must leave the caller suspended on the same ticket, with its
registration active and the suffix still unnamed.

For a zero reply, derive the eight usable pages from the published
guard. Check the caller, observer, incarnation, root, FS base, range
and next ticket against the thread registration. Read all 20 bytes of
`thread signal stack`, including its NUL, from the original initialized
interpreter window. Bind the label to the exact suffix in the stack
mapping. Advance the registration and the earlier random-state label
under the same prepared scheduler reply. Naming grants no memory access.

At the next suspension, reread both names and verify the registration
and guard again. Only three arguments of the new `mprotect` request
are public. Its range must match the ten initially writable,
non-executable interpreter pages at `0x60180000`. Retire the thread
without answering that request. Releasing the stack drops its label.

## Tradeoffs

This extends the existing one-page Rust observer and shared Rust xtask
replay to keep both profiles on the same frame and ticket checks. It
reuses the current native protocol and adds no service or Dimension
contract. The label and range are specific to the pinned interpreter.
Arbitrary renaming, signal delivery and applying RELRO remain open.

A complete boot now exceeds 256 KiB. Allow up to 288 KiB per Android
recording and retain the 4 KiB record limit. Replay checks projected
frames and retained inputs. The guest checks private memory.

## Verification

Follow the [pinned guide](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/a417407d5d580c2526723fc1e23ec9632fc12200/README.md).
Run `./djinn run -- android-linker-smoke` at both memory sizes. The
fourteenth launch holds sequence 15. The fifteenth emits one
`stack_name_reply` and holds sequence 16 with an unchanged frame.
See the [live observations](../../notebook/Development/2026-12-28%20Android%20Linker%20Signal%20Stack%20Name.md).

Run `cargo test --locked -p kernel --lib --features android_linker_test`
for the range, ticket, ownership and projection tests. Run
`cargo test --locked -p xtask android` for the replay checks.
