# ADR 0408 — Return a bounded result from a reviewed console task

- Status — Accepted for the x86-64 development loader
- Date — 2027-01-01
- Related decisions — [0294](0294-run-reviewed-console-vessels.md), [0295](0295-deliver-reviewed-console-programs-after-boot.md), [0296](0296-bind-a-snapshot-to-one-console-launch.md) and [0372](0372-expand-the-reviewed-console-map.md)

## Context

A filter can receive a 64 KiB snapshot. Its binary reply can exceed
the capacity of fifteen 511-byte UTF-8 console writes. Even a small
encoded file competes with diagnostics for those records. A file name
chosen by the host must stay under the host's control.

## Decision

Let the operator request one binary result with the `ELF3` framing
defined in the [kernel specification](../../specs/system/kernel.md#per-launch-result).
Accept only an approved expanded executable and a recipient-bound input
snapshot with room for the result descriptor. Reject a prefilled result
tag before task creation. Keep the original catalog, boot receipts,
CPU profile and three user mappings.

Store the occurrence index and approved digest in supervisor memory.
A successful application can replace the beginning of its private
snapshot with a descriptor covering up to 64 KiB of its own state.
After verifying the terminal gate and closing the channel, read that
descriptor through the kernel's alias of the stopped task. Bound both
ends of the range by the expanded state. Emit the selected bytes and
their digest before releasing and clearing the task. A nonzero exit
skips this operation entirely. Defer a result error until after
retirement and accounting checks.

The host must verify the complete session before publishing any bytes.
Dimension implements the C and C++ file interface and the host-side
choice of destination. No storage, directory or host path operation
is added to the guest's grant.

## Alternatives

Increasing the console write limit would change the act ledger and
the observation budget on the privilege path. Splitting work across
boots would require replaying the application and its side effects.
A separate shared mapping would cost another mapping and would need a
new lifetime contract. The existing task lease already retains exactly
the memory needed until retirement.

## Consequences

The operator and the approved application can both see the result.
Serial transcripts contain the full payload. The digest detects changes
during transport and conveys no authority over a destination. The extra
serial traffic costs time and the result buffer consumes task state.
Only an opted-in launch can deliver a result. This interface supports a
single bounded batch result and provides no persistent guest filesystem.

## Verification

Run `cargo test --locked -p kernel --lib` and `cargo fmt --check -p kernel`.
Run `cargo clippy --locked -p kernel --target x86_64-unknown-none --features ny_console_loader_test -- -D warnings`
and repeat with `ny_console_fp_loader_test`.

Run Dimension's `make cc-result` against the assembled OS. Compare
empty, partial, exact-chunk and 64 KiB results with the hosted programs.
Check rejection of a stale descriptor on input and a result crossing
the state boundary. A failed task must leave the previous destination
intact. Repeat legacy launches on the same loader and confirm the
original console limits and restored task accounting.
