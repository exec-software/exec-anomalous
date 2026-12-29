# ADR 0295 — Deliver reviewed console programs after boot

- Status — Accepted for x86-64 development images
- Date — 2026-12-28
- Related decisions — [0257](0257-deliver-a-windows-image-after-boot.md) and [0272](0294-run-reviewed-console-vessels.md)

## Context

The first console profile embeds one program per disk. Changing the selection
or repeating a task requires a new build or a reboot. We need to test a
series of independent C and C++ executables under one running kernel while
keeping the set of approved files under the operator's control.

## Decision

Give the opt-in `ny_console_loader_test` image a read-only catalog of at
most eight approved executables. The existing Rust xtask is the owner of
ELF inspection and Threshold assembly. Extend those checks so both console
profiles use the same section and symbol policy, and verify the catalog
at its actual disk offsets. Reject any disk that also contains the original
executable segments. The [kernel contract](../../specs/system/kernel.md#post-boot-console-programs)
defines the record and frame layout.

The host sends complete ELF files over COM1 after the kernel requests them.
The kernel receives one at a time in 16 cleared, supervisor-only pages.
Reuse the serial driver and software SHA-256 dependency from the planned
peer. Only a matching digest and length can select the previously inspected
header. The kernel needs no general-purpose ELF parser. It checks the
header, copies the bounded RX range into a fresh user address space, reads
the copy back and wipes and releases the original before user entry.
Framing and identity errors release the receive lease before failing the
boot. No partial grant is issued for a refused program.

Each launch repeats the original task, grant, exit and accounting checks.
The next request follows complete retirement and restoration of the kernel
root. A nonzero application return is a normal exit. A failed admission,
protocol error or kernel invariant ends the session. The kit verifies the
whole transcript before publishing output. Each guest still starts at the
Ny entry and receives only console write and exit rights.

## Tradeoffs

A single disk supports different orders and repeated launches, including
silent tasks and application failures. Adding a new approved file requires
rebuilding the catalog. The disk fixes trusted identities without identifying
a publisher. A trusted disk and host build remain prerequisites. Serial
delivery is bounded and synchronous. The shorter serial peer budget
expired during a 20 KiB upload on a busy host. Each frame part uses the
setup bridge's finite 25 million polls across all bytes, including a
full 64 KiB body. A stalled sender can take longer to reject. The launcher
also limits the duration of the complete session. There is no concurrent
execution, persistent installation, filesystem or interactive input here.

## Verification

Run the following in an assembled checkout with approved Dimension files.

```sh
cargo test -p kernel --lib ny_console_load
cargo test -p xtask ny_vessel_artifact
cargo xtask console-loader-image "$ELF1" "$HASH1" "$ELF2" "$HASH2"
```

From Dimension run `make cc-loader` with `ANOMALOUS_ROOT` pointing to this
checkout. Check repeated launches, changed file bytes outside RX, rejected
catalogs, a 64 KiB padded ELF, release accounting, output order and the
original embedded and Ny profiles separately. The standard image must
exclude both console profiles.
