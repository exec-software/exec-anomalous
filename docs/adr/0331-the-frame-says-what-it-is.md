# ADR 0331 — The frame says what it is

- Status: Accepted; the first thing above the device
- Date: 2026-12-29
- Follows: [ADR 0330](0330-four-frames-in-flight.md)

## Context

[ADRs 0324](0324-the-interface-the-kernel-asks-for.md)–[0330](0330-four-frames-in-flight.md)
built the device: found, opened with the kernel's own memory, kept where
others can reach it, sending without corrupting itself, bursting without
serialising, returning its receive buffers. Nothing above it.

A frame was read where it arrived, by indexing its bytes. **Two** places did
that — the probe's report and the kernel's check that the segment had answered
— and the second had to be written knowing that Ethernet puts the destination
first and the type at twelve. That is not something a caller should need to
know in order to ask "is this for me?".

## Decision

Two readers, and only readers.

**`ethernet_arrival`** says who a frame is addressed to, who sent it, what it
carries, and where the body starts. It does not act, and it does not drop: a
frame addressed elsewhere is *reported* as addressed elsewhere, because a
kernel being handed one is worth knowing.

**`address_resolution`** reads the one protocol that needs nothing agreed
first: no address of our own, no server, nothing above the frame. A host asks
who holds an address and the holder answers with its hardware address, which
is what a frame to that host has to be sent to.

Reading only. Writing a request already exists next door, and a kernel that
*answers* other hosts' questions is a decision about what this machine presents
to a segment — not something to slip in alongside a reader.

The sender is named **twice**, in the frame's header and in the resolution
body, and the two can legitimately differ when a host answers on another's
behalf. Both are reported and neither is preferred; a caller that wants them
to agree has to say so.

No state and no device: a frame is bytes, and reading it is a function of
those bytes alone. That makes these the first part of this work **wholly
exercised on the host** — 17 tests, no QEMU.

## What this bought, immediately

**The kernel now checks a fourth thing, and reports a fact it could not state
before.** Its check that the segment answered used to confirm an ARP reply
addressed to us had arrived. Any reply, from anybody, about anything, would
have satisfied it. It now also requires that the host which answered is **the
host that was asked about** — and returns the hardware address it learned.

Live, the plain kernel reports `"learned":"52:55:0a:00:02:02"`: the first fact
it has learned *from* the segment rather than about its own device, and the one
thing without which a stack cannot send a packet anywhere.

Controlled by checking the reply against an address never asked about:

```
xtask: 64 bytes came back, but not an answer to what was asked: an ARP reply
addressed to 52:54:00:12:34:56
```

The check also refuses an all-zero or broadcast address, and refuses learning
*this interface's own* address — the shape a reflected question would take.

**The probe's reader is now the same reader.** Its hand-indexing is gone and
what is left is the reporting, which is all it was ever for. It still learns
the gateway (`52:55:0a:00:02:02`) and all three runs pass, which is what says
the fold changed nothing.

## Evidence

Every guard mutated in turn, host tests run against each:

| mutation | caught |
|---|---|
| the type read little-endian | yes — 9 tests |
| the address-length check dropped | yes |
| the protocol-pair check dropped | yes |
| the sender taken from the header, not the body | yes |
| the group bit checked before our own address | yes |
| **our own address checked after broadcast** | **no** |

The last one is recorded rather than fixed. It is unobservable because it only
matters to an interface whose own address *is* the broadcast address, and no
device has one. The doc comment now says which two thirds of that ordering are
behaviour and which third is only there to read in the order a caller thinks —
rather than claiming all three matter, which is what it said before the
mutation showed otherwise.

`cargo test --package kernel --lib` passes 1007 (up 17) and
`cargo test --package xtask` passes 729. fmt clean, all three clippy runs
silent, pins verify, all six djinn suites pass, all three images build, probe
live ×3 and plain live ×5 pass.
