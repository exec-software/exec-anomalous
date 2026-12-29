# ADR 0327 — The kernel opens the device

- Status: Accepted; a plain kernel brings its network device up at boot
- Date: 2026-12-29
- Follows: [ADR 0326](0326-hand-the-device-its-memory.md)

## Context

[ADR 0326](0326-hand-the-device-its-memory.md) ended by saying a plain kernel
could hold a device but not open one, because it had no frames to hand it: the
published allocator's accessor was lent to feature-only proofs. That is this
brick, and it is a change to this tree's memory policy rather than to its
network code, which is why it is not in the last one.

## Decision

**The gate on `with_frame_allocator` is gone.** Its doc called it a lend to
"one feature-only proof", and that is what the gate said too: a list of test
features and nothing else. A plain kernel published an allocator at boot and
then had no way to reach it.

What makes lending sound is not who may ask. It is the exchange inside the
function, which hands out the only mutable borrow and refuses a second caller
while the first holds it. A gate on top of that protected nothing and cost the
kernel proper the use of its own memory. Three things that go with it — the
borrowed state, the `allocator_busy` refusal, and `clear_and_verify` — lose the
same gate, because a refusal nothing can name is not a refusal.

**The kernel brings the device up at boot**, right after the allocator is
published and while interrupts are still masked, and writes one line about it.
Behind no feature of its own.

**It stands down in a probe build.** The probe brings the same device up
itself, and two drivers for one device is not something this kernel can do: the
second resets a device the first had running, and the frames the first took are
never released.

Two more things moved out of the probe, both because a second caller now
needs them and neither was ever a probe's: **the configuration ports** — how
this architecture reaches the bus at all — and **the feature bit for a device's
own address**.

## Consequences

`cargo run -p xtask -- network-device-smoke` boots the shipped image beside a
network device and checks the line. It builds with `smoke_test` and nothing
else, which is the exit harness that lets the kernel stop so a transcript can
be read; it touches nothing about the device, so the network path under test
is the shipped one.

## Evidence

A plain kernel, three runs:

```
{"schema":1,"event":"kernel.network_device","level":"info",
 "opened":true,"refusal":"","mac":"52:54:00:12:34:56","buffers":4}
```

An address read from the device, four buffers offered, frames taken from the
kernel's own published allocator. The probe's own run is unchanged across three
runs, which is what says standing the plain opener down in that build left the
probe alone.

**Controlled**: the same image with no device attached fails the check, with
`absent` — so a passing run is a device being opened and not a line being
printed.

The check's eight guards each have a test that fires them: a missing line, a
refusal, an address of zeroes, a multicast address, no buffers, the line twice,
and a device reported together with a refusal.

### The first run found a real bug, which is what the brick was for

The first plain boot reported `opened:false` with four buffers offered. Then
`refusal:"not_opened"` — which says a device did not open, something the
absence of a device already said. **The record knew which stage stopped and
`bring_up` was throwing it away.** Reporting the first stage that refused
instead gave `mac_unknown` at once.

The cause: bring-up negotiated **version 1 and nothing else**. The device's
address comes from a feature a driver has to ask for, and the probe asked for
it under a note saying *"nothing here needs a MAC address"* — true of the brick
that wrote it, and not true since the probe sent a frame. A frame needs a
source. So bring-up stopped one step from the end because it had not asked for
the one thing a sender needs.

It is worth being plain about what caught this. Not a test: every host test
passed, and the probe passed, through all of it. What caught it was **running
the thing and reading what it said** — and it only said anything useful once
the refusal reported the step rather than the outcome. A record that generalises
its own failures is a record that costs you the next hour.

### What this does not do

Nothing downstream uses the device yet. The kernel opens it, names it, and
goes on to the shell; there is no stack above it and no second queue of work
for it to do. What has changed is that the device is the kernel's, brought up
with the kernel's memory, and anything built above it now has something to
build on.

`cargo test --package kernel --lib` passes 988 and `cargo test --package xtask`
passes 715. `cargo fmt --all --check` is clean, all three clippy runs are
silent, `tools/source_units.py verify` passes, all six djinn suites pass, and
all three images build.
