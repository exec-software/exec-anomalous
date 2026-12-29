# ADR 0333 — Send to an address, not a wire

- Status: Accepted; a caller names a host, not six bytes
- Date: 2026-12-29
- Follows: [ADR 0332](0332-only-what-was-asked-for.md)

## Context

Everything below this layer names a **hardware** address. A caller that wanted
to send to 10.0.2.2 had to know the six bytes to put at the front of the frame
— which is the one thing a protocol address exists so that nobody has to know.
[ADR 0332](0332-only-what-was-asked-for.md) gave the kernel somewhere to keep
those six bytes. Nothing used it.

## Decision

`send_to(protocol, carrying, body)`. It finds the hardware address itself, or
refuses because it does not know one yet.

**It refuses rather than queueing.** A stack normally holds a packet while it
resolves the address. That needs somewhere to hold it, and this kernel has no
allocator: the hold would be a fixed buffer, and a fixed buffer raises every
question a queue raises — how many, what to drop, what to tell a caller whose
packet was dropped later and elsewhere. So it refuses, and **records the
question on the way out**, so a caller that tries again after the answer has
arrived succeeds. The caller keeps its own body, which it already has.

**Nothing is nested.** The address is looked up and the table released
*before* the device is borrowed. Nested borrows of two independent slots have
an order, and an order is a thing to get wrong exactly once. There is no order
here to get wrong.

`frame_to` is split from `send_to` so that laying out a frame can be tested
without a device: everything that can be got wrong about a frame is in there,
and none of it needs QEMU.

## Evidence

```
"unknown_refusal":"address_unknown","sent":true,"sent_bytes":42,
"sent_refusal":"","asked_after_refusal":"10.0.2.77","answered":true
```

Sending to a host that was never learned refuses by lookup, before any device
is borrowed. Sending to the host that answered earlier succeeds with **nothing
in the call naming a hardware address**. 42 bytes: fourteen of header and
twenty-eight of body, pinned exactly, because a frame reported longer than its
contents has the device transmitting whatever followed.

Two controls, both of which fire:

- `send_to` falling back to broadcast when the address is unknown →
  *"an empty refusal means a frame went out to an address this kernel does not
  have"*.
- the question not recorded on the way out →
  *"the table has `0.0.0.0` outstanding … the advice would be a dead end"*.

## The control that fired against the claim

The frame is sent to the learned address. **This run cannot show that the
learned address is what reached the host**, and the control is what revealed it:
the same frame sent to a hardware address no host holds is *also* answered.

Two explanations, and they had to be separated: a leftover reply from the real
send, or a backend that ignores the destination field. With the real send
removed entirely, the fictional frame was still answered — **three runs of
three**. So it is the backend. No live run against this segment can tell a
correctly addressed frame from a misaddressed one.

That the destination holds the learned address is therefore established by the
**seven host tests that read the bytes**, and the live run is reported for what
it is. The transcript check keeps the control as a **tripwire pointed the
other way**: it requires the fiction to be answered, and if that ever stops
being true it fails with *"that is the better outcome … Change the check; do
not change the kernel"*.

This is the third property in this series that this backend makes unmeasurable,
after receive exhaustion ([ADR 0330](0330-four-frames-in-flight.md)) and
unsolicited arrival. Recorded rather than worked around.

## Also found

`send_to` records the question on a miss, and **removing the line that does it
changed no live result** — the claim was real and nothing observed it. The
report now carries what the table has outstanding after the refusal, which is
what makes that line load-bearing. The refusal's advice is "try again once the
address is known"; without the recorded question nothing would ever learn it,
and the advice would be a dead end.

`cargo test --package kernel --lib` passes 1031 (up 7) and
`cargo test --package xtask` passes 743 (up 8). fmt clean, all three clippy
runs silent, pins verify, all six djinn suites pass, all three images build,
probe live ×3 and plain live ×6 pass.
