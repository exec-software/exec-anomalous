# ADR 0358 — Verify boot reports by profile

- Status — Accepted for x86-64 development images
- Date — 2026-12-29
- Related decisions — [Console loading](0295-deliver-reviewed-console-programs-after-boot.md) and [idle attention](0350-listening-while-idle.md)

## Context

Device discovery now reports an absent adapter. The kernel also reports
network timing and interrupt state on the way to interrupt readiness.
Older host checks expected display readiness immediately after memory
setup. They rejected a healthy boot before reaching the lifecycle under
test. Archived runs still have that earlier sequence.

Compiling all development profiles together also exposed two assumptions.
The shell idle probe called a live network stack even in builds that omit
it. The Ny console loader and selectable peer shared a call whose launch
argument depended on the selected features.

## Decision

Run the affected QEMU profiles with no NIC. Require the absent-device
report in its exact position and, for profiles that reach interrupt
readiness, verify the five later reports. Validate order, framing, field
values and polling limits before passing the remaining bytes to the
existing lifecycle checks. Keep the original serial capture for publication.
Only explicit offline replay accepts the earlier complete sequence.

Build idle reporting only alongside the live stack. A standalone virtio
probe retains its own exit path. When the selectable peer adds a session
argument to the Ny dispatcher, a console launch denotes a single session.
The existing admission check still refuses a console and serial peer
together. No launch record, application layout or grant changes.

## Consequences and alternatives

Ignoring unfamiliar events would hide a device that opened unexpectedly.
Accepting an optional prefix on live boots would hide missing reports.
The strict check requires a matching update when the kernel adds another
report. Shared validation keeps that cost in one place. Building a combined
test kernel checks call compatibility without enabling combined profiles
at runtime.

## Verification

Run the xtask tests for missing, displaced, duplicate and private data.
Compile the combined Ny profiles and test the kernel with every feature.
Exercise a boot on each side of interrupt readiness and a live device.

```sh
cargo test --locked --package xtask -- no_device_boot
cargo test --locked --package kernel --lib --all-features
cargo clippy --locked --package kernel --features ny_console_loader_test,ny_selectable_peer_test --target x86_64-unknown-none -- -D warnings
./djinn run -- control-smoke
./djinn run -- interrupt-smoke
./djinn run -- network-idle-smoke
```
