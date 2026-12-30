# ADR 0366 — Protect Bionic's libc globals

- Status — Accepted for the pinned Android 16 x86-64 test
- Date — 2026-12-29
- Related — [RELRO](0277-protect-the-android-linker-relro-pages.md) and [BSS naming](0279-name-the-android-linker-bss.md)

## Context

After naming its BSS, the reference linker calls `mprotect` three times
on the same four pages of `__dl___libc_globals`. Bionic first makes the
pages read-only, briefly needs them writable during initialization,
then makes them read-only again. The ten RELRO pages must stay
read-only throughout. The registered thread word sits outside the
four pages and must remain writable.

## Decision

Keep the first seventeen launch boundaries. Add one launch for the
entire sequence so the same thread, page tables and data survive both
changes of direction. Accept only the exact 16 KiB range starting at
`0x60198000` inside the named load, with protections 1, 3 and 1 at
sequences 18, 19 and 20 respectively. Each reply must refuse result 1
before committing zero on the original scheduler ticket.

Keep the globals protection independent of RELRO. Check the live bytes
and permissions while the caller is suspended, including the writable
neighbours. A resumed caller may modify a writable page. Compare
protected bytes again at the next call and take a fresh snapshot after
the writable interval. Restore permissions in reverse order before
releasing the mappings.

Stop at the next `gettid`. It takes no arguments, so zero the six argument
slots in both the public request and the projected frame.

Allow up to 400 KiB per recording and retain the 4 KiB record limit.
On current boots without a network device the [shared verifier](0358-verify-boot-reports-by-profile.md) checks
the extra device and interrupt reports before matching application
records. Validate the clock and expiry readings on each boot since
their counters vary. Preserve earlier recordings and early boot tests
that stop before the interrupt reports.

## Tradeoffs

The two existing reduction slots suffice for this pinned load. No
general address selection or arbitrary permission change is offered.
Keep the existing single-page Rust observer and shared Rust replay
to check the same wire receipts as the earlier launches. No new
service or Dimension interface is involved.

## Verification

Run `cargo test --locked -p kernel --lib --features android_linker_test`
and `cargo test --locked -p xtask android`. Exercise
`./djinn run -- android-linker-smoke` at 96 and 320 MiB. Check the
three replies, the zero-argument successor, the earlier launch
records and resource accounting. Inspect live page permissions at
each return and repeat the Linux loader checks. Exercise the boot
report checks with `cargo test --locked -p xtask no_device`.

[Guest measurements](../../notebook/Development/2026-12-29%20Android%20Linker%20Globals.md)
