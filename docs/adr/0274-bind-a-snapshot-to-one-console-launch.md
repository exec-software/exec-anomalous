# ADR 0274 — Bind a snapshot to one console launch

- Status — Accepted for the x86-64 development loader
- Date — 2026-12-28
- Related decisions — [0184](0184-one-root-and-tagged-files.md) and [0273](0273-deliver-reviewed-console-programs-after-boot.md)

## Context

The console loader admits exact executables. A C program needs to process
different data on successive runs without changing its code or receiving
authority over a host directory. In particular, the same HAG Info entry
can report different captured device records. The kernel has no business
interpreting a DRM record or a host pathname.

## Decision

Keep the original program-only frame. A second frame type lets the
operator offer an opaque snapshot for one launch. After the complete ELF
passes catalog and header checks, the kernel requests data by launch index
and ELF digest. The host verifies both before sending a byte. The response
repeats this binding and carries a separate data length and SHA-256.
See the [wire and memory contract](../../specs/system/kernel.md#per-launch-input).

Use a second, cleared supervisor buffer only when needed. Check the frame
before preparing any user mappings. Extend the fresh task's private RW/NX
extent past its mailbox as in the planned peer. Read the copy back and
release both supervisor leases before entry. The existing mode cell carries
a tag and byte count. The ordinary three mappings, stack guards, gate
continuations, console and exit grant and retirement checks still apply.
Unmapping the writable extent wipes its input pages too.

Dimension's C adapter presents a read-only stream named `input`. The
adapter owns that spelling. No path, file descriptor, device or storage
protocol crosses the privilege boundary.

## Tradeoffs

The 64 KiB snapshot fits a bounded serial transfer. A task can change its
private memory, including the copy. Nothing writes those changes through
to the source. Selecting a program without another attachment gives it
no data from an earlier task. The loader trusts the operator to choose
a suitable recipient. Digests detect mismatches and do not authenticate
the operator. The selected program can print anything it reads.

This does not implement the native object store, directory discovery,
interactive input, persistent writes or live GPU access. It costs up to
sixteen additional staging pages and sixteen private pages during a launch.

## Verification

Run `cargo test --locked -p kernel --lib ny_console_load` and
`cargo clippy --locked -p kernel --target x86_64-unknown-none --features ny_console_loader_test -- -D warnings`.
Use Dimension's `make cc-input` in an assembled checkout. Supply an empty
input, a full binary file and no input to successive tasks. Check the
reported digests and restored free-frame counts. Change the frame tag,
length, recipient index or digest, body and trailer one at a time. Each
refusal must precede entry of the affected program. Repeat the original
`make cc-loader` checks and confirm normal-image exclusion.
