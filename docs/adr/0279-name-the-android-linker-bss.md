# ADR 0279 — Name the Android linker's BSS

- Status — Accepted for the pinned Android 16 x86-64 test
- Date — 2026-12-28
- Related — [Thread word](0234-register-the-android-linker-exit-word.md), [stack name](0272-name-the-android-linker-signal-stack.md) and [RELRO](0277-protect-the-android-linker-relro-pages.md)

## Context

Bionic names the zero-fill part of its last writable load after
protecting its RELRO pages. The first page contains initialized file
bytes. The next 28 pages began as zero-fill, but Bionic has already
written its thread ID to one of them. Checking for zeros would reject
a valid request. Clearing the range would discard live state.

## Decision

Derive the suffix from the checked launch plan. Require the last
writable, non-executable interpreter load at `0x6018c000` to cover 29
pages and its initialized source span to cover exactly the first page.
Reject any other initialized span crossing into the suffix.

Keep the first sixteen launch boundaries. In launch seventeen the veil
first proposes result 1 for the five-argument `prctl` at sequence 17.
The supervisor refuses it and snapshots all 29 live pages while the
caller is still suspended. On the zero reply it compares every byte,
checks write access and reads `.bss` including its NUL from the
initialized read-only interpreter window. Bind the name to the exact
suffix under the next ticket after RELRO. Publish all three names
together when the prepared scheduler reply commits.

On the next call, recheck the same owner, live name bytes, registered
thread word, writable pages, signal stack, guard and RELRO contents.
A resumed thread can change writable memory. Do not require those
pages to match a pre-resumption snapshot. Sequence 18 requests
read-only access for the four pages of `__dl___libc_globals`. Leave
the request pending. Drop the name before restoring RELRO on teardown.

## Tradeoffs

The Android test reserves 116 KiB of private scratch storage for an
exact comparison. The supervisor clears that copy before resumption
and on fault. The transcript contains the label and projected frame.
It omits the contents of the writable load.

Extend the existing single-page Rust observer and shared Rust xtask
replay to reuse the same scheduler receipts and frame checks. Direct
receipt comparisons preserve all three checks within the page budget.
No new operation, service or Dimension interface is needed. Raise the
Android recording limit to 352 KiB and keep the 4 KiB record limit.

This decision applies only to the pinned interpreter. Changes to libc
global permissions, signal delivery and application entry remain open.

## Verification

Use the [fixture guide](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/07d955be9f6b02e77925b11c25dabd9ea0e8d0ed/README.md).
Run `./djinn run -- android-linker-smoke` at both memory sizes. Launch
sixteen holds the name request. Launch seventeen emits a single
`bss_name_reply` and holds sequence 18 with three projected arguments.
See the [independent guest measurements](../../notebook/Development/2026-12-28%20Android%20Linker%20BSS.md).

Run `cargo test --locked -p kernel --lib --features android_linker_test`
for range, label, ticket and projection tests. Use
`cargo test --locked -p xtask android` for replay. Exercise the shared
receipt checks with Djinn's `linux-loader-entry-smoke`,
`linux-loader-echo-smoke` and `linux-loader-cat-smoke` targets.
