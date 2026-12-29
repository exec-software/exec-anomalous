# ADR 0328 — Keep the device that was opened

- Status: Accepted; the kept device answers a caller that did not open it
- Date: 2026-12-29
- Follows: [ADR 0327](0327-the-kernel-opens-the-device.md)

## Context

[ADR 0327](0327-the-kernel-opens-the-device.md) had the kernel open its
network device at boot and report the address it read. Then it dropped it.

The device stayed *up* — its queues are installed in memory the frame
allocator will not hand out again, and nothing resets it — but nothing could
reach it. There was no way to send a frame, because nothing was left holding
the thing that sends. A kernel that opens a device and keeps no way to speak
to it has a device in the same sense that a locked room has a chair in it.

## Decision

**The device is published**, the way this kernel publishes its allocator: one
slot, one state, and a borrow that cannot be handed out twice. A caller asks
for the device, is lent it for the length of one call, and gives it back.

A borrow and not a handle a caller keeps, because two callers each holding a
device would each believe they owned its queues — and the available index is a
single number both would advance. The borrow is what makes "the device" one
thing.

**Publishing refuses a second device** rather than replacing the first.
Replacing it would leave whatever was using the old one holding queues the new
one knows nothing about, and this kernel brings a device up once.

**Two refusals, told apart**: `absent` means nothing was ever published, and
`busy` means somebody else holds it. A caller that finds the device busy should
try again; one that finds it absent never should, and a kernel that could not
tell them apart would retry forever against a bus with no device.

**`kept` is reported separately from `opened`**, because they are different
claims. The first version of this record carried only the first — and an
opened device that was dropped reads exactly like one that was kept, right up
until something tries to send.

## Consequences

There is now something for a network stack to call. `with_network_device` is
the whole interface: everything above it gets a device for one call and has no
way to hold on to it.

## Evidence

A plain kernel, three runs, the same both lines:

```
{"event":"kernel.network_device","opened":true,"refusal":"",
 "mac":"52:54:00:12:34:56","buffers":4,"kept":true}
{"event":"kernel.network_device.speech","borrowed":true,"refusal":"",
 "sent":true,"received":64,"polls":1,"answered":true}
```

The second line is the one this brick exists for. It is written by a call that
did not open the device: it borrows the published one, asks the segment who
holds the gateway's address, and reads the answer. ARP because it is the one
question that needs nothing agreed first — no address of our own, no server,
no protocol above the frame. What is being proved is the borrow; the probe
proved the protocol.

**`answered` is three checks and not a byte count.** Addressed to this
interface, so a broadcast somebody else sent does not count; carrying ARP, so
an unrelated protocol does not; and an ARP *reply*, so the question coming
back does not either. A byte count alone would have been satisfied by anything
at all.

**Two live controls, each run and each failing the check:**

- The device opened but not published: `the kept device could not be borrowed:
  absent`. The message names where the fault is — the call that opened it is
  the one that publishes it, so failing to borrow it back is that publication
  and not the bus.
- `answers` looking for an ARP request instead of a reply: `64 bytes came back,
  but not an answer to what was asked`. The byte count was unchanged, which is
  exactly the hole the check was written to close.

Fifteen tests cover the two records between them, including the guards added
here: a device not kept, a kept device never spoken to, one that cannot be
borrowed back, a question with no answer, a frame that is not the answer, and
an answer that arrived in no polls at all.

### What this does not do

Still no stack. The kernel opens a device, keeps it, proves it can be spoken
to, and goes on to the shell. Nothing above it decides what to send or what
an arriving frame means — which is the next thing, and the first thing that
could reasonably be called Atoma rather than groundwork for it.

`cargo test --package kernel --lib` passes 990 and `cargo test --package xtask`
passes 722. `cargo fmt --all --check` is clean, all three clippy runs are
silent, `tools/source_units.py verify` passes, all six djinn suites pass, and
all three images build.
