# ADR 0336 — A device with no manners

- Status: Accepted; four of the five unmeasurable properties are now measured
- Date: 2026-12-29
- Follows: [ADR 0335](0335-whatever-arrives-goes-somewhere.md)

## Context

[ADRs 0330](0330-four-frames-in-flight.md)–[0335](0335-whatever-arrives-goes-somewhere.md)
recorded **five** properties of this driver as unmeasurable, because the only
segment available answers politely: it applies back-pressure rather than
overrunning a queue, sends nothing unsolicited, addresses nothing elsewhere,
and ignores the destination field. Each was written down rather than worked
around, which was right at the time and is not a resting place.

The obvious answer is a second backend. It was considered and **rejected**: a
tap device needs `CAP_NET_ADMIN` and creates a real interface on the host, and
`-netdev socket` opens a host listener. Both cut against the constraint this
whole series has worked under — native transport only, nothing reachable off
this machine, no host socket. Neither is worth relaxing for a test.

## Decision

Write the rude device **in process**, and point the driver at host memory.

A device written here has no manners. It publishes completions the driver did
not ask for, overruns the queue, names descriptors that do not exist, claims
lengths longer than the buffer it wrote into, and addresses frames elsewhere —
none of which needs a network, a privilege, or a host interface.

### What made it possible

`copy_out` built a window **per frame** with `device_window::new`, which
refuses any address above the 4 GiB identity map — and host allocations are
above it. So the receive path could not be driven from host memory at all.

The device is now **handed its buffer extent as one window at bring-up**. That
is a better shape independent of testing: it stops a bounds check against the
identity map on every frame that arrives, to produce a window over memory the
device was given once and has not moved since. The buffers become a region the
device holds rather than a number it re-derives.

It also moves a refusal earlier: a region the identity map does not cover is
now a bring-up failure with a name on it (`buffers_outside_region`) instead of
a frame that quietly never arrives.

### The off-by-a-base that change invites

The read offset was `start` — correct while the window began at the buffer,
and wrong the moment it spans every buffer, because then **every descriptor
reads buffer zero**. Caught before it shipped, and controlled live:

```
xtask: 10.0.2.15 was offered and nothing was acknowledged:
not_an_acknowledgement. An offer is not a grant
```

The DHCP acknowledgement came back as the stale *offer* still sitting in buffer
zero. A frame of the right length that is the wrong frame.

## Evidence

Nine host tests, and four mutations of the driver run against them:

| mutation | caught |
|---|---|
| the buffer offset ignored, every frame from buffer zero | yes |
| a short completion read as a frame | yes |
| the taken counter never advanced | yes |
| the buffer not handed back when the caller had no room | **only after a fix** |

That last row is the finding. The first version of the test read two frames
with a queue of four and **passed even with the republish removed** — there was
slack, so nothing stalled. Worse, the double could not have noticed: it wrote
the used ring and never *read* the available one, so a buffer the driver kept
was invisible to it.

Fixed by making the double read the available ring and by exhausting the queue
— refuse as many frames as there are buffers, then count what the driver has
offered. The mutation now fails with *"the queue shrank: 0 buffer(s) were
handed back out of 4"*. A fake that replays one side of a protocol tests less
than it appears to.

### What is now measured, and what still is not

Reachable at last: receive overrun (sixteen frames over four buffers, all
taken), unsolicited arrival, a frame addressed elsewhere reaching the driver
and being refused by `deliveries` rather than silently dropped, a completion
naming a descriptor that does not exist, and a completion longer than the
buffer it names.

**Still not measured:** that the destination address the driver writes is what
gets a frame delivered. That is a property of the *peer*, and a double written
here would honour the field by construction — proving only what the host tests
already prove by reading the bytes. One of five stays open, and it is the one
no in-process device can close.

`cargo test --package kernel --lib` passes 1050 (up 9) and
`cargo test --package xtask` passes 757. fmt clean, all three clippy runs
silent, pins verify, all six djinn suites pass, all three images build, probe
live ×3 and plain live ×6 pass.
