# ADR 0352 — Making an arrival happen

- Status: Accepted; every verdict the gate can reach is exercised by a run
- Date: 2026-12-29
- Follows: [ADR 0351](0351-the-gate-an-arrival-passes.md)

## Context

[ADR 0351](0351-the-gate-an-arrival-passes.md) ended on a measurement rather
than a plan. A gate that **always said yes** produced a run identical to the
real one, field for field: on a restricted segment nothing refusable ever
arrives. Every refusal the gate can reach was exercised by unit tests and by
nothing a run could see.

That record concluded the next thing a firewall needs is not more rules but **a
way to make an arrival happen**, and that it is a tool rather than a feature.
This is that tool.

## Decision

`test_the_gate` hands this kernel frames as though they had arrived, and checks
what becomes of each.

**Only `receive` is faked.** A frame goes into the same delivery table the idle
loop builds, through the same ethernet reader, the same gate and the same
handlers. The device never touched it — so this says nothing about whether such
a frame would be *delivered by the device*, and that is the whole of what it
does not say.

Six cases, one per verdict the gate can reach: a control message for this host
and a datagram on the port it answers, which must be allowed; a packet
addressed elsewhere, a protocol nothing handles, a port nothing answers, and
something that is not a packet, which must not be.

Each case is reported **by name**, so a failure says which one. And the gate's
own counters are read around the battery: a battery that built no frame at all
would otherwise pass every case by never testing one.

No shipped image builds any of it.

## What happened

```
"gate_cases":6,"gate_as_expected":6,"case_echo_for_us":true,
"case_datagram_on_our_port":true,"case_addressed_elsewhere":true,
"case_protocol_unhandled":true,"case_port_unhandled":true,
"case_not_a_packet":true,"gate_accepted_moved":2,"gate_refused_moved":4
```

Two accepted, four refused, six offered, six counted. Every verdict the gate
can reach is now reached by a run.

## The controls

The point of this record is that the control which measured **nothing** in
[ADR 0351](0351-the-gate-an-arrival-passes.md) now measures something:

| control | ADR 0351 | with the battery |
|---|---|---|
| a gate that always says yes | **identical run** | `as_expected` 6 → **2**, `refused_moved` 4 → **0**, four cases false by name |
| the DHCP port off the answered list | `turned_away_port:1` | `as_expected` 6 → **4**: both port cases flip, from opposite sides of the same knob |

The first is the whole justification for building this.

## What the first run of it found

The battery reported `given_up_on: 2` where the run had always shown 1.

The injected packets carried **this host's own address as their source**, so
the echo case answered itself: the reply went to an address needing resolution,
held a packet, and the sweep gave up on it. An injected frame has to look like
it came from another host, and now does.

A tool for making arrivals is worth little if its arrivals are not shaped like
arrivals. That this showed up as one wrong number in an unrelated counter is
the argument for reading the whole record and not the fields under test.

## What this does not do

It does not exercise the device. A frame the device would drop, truncate or
split across buffers reaches the gate here regardless, and nothing in this
record says otherwise.

It does not test ARP, which does not pass the gate.

There is still no policy. The verdict remains fixed and the port list has one
entry, with a test pinning that. **What has changed is that a policy can now be
tested when it is written** — which was the stated blocker, and is the only
thing this record set out to remove.

`cargo test --package kernel --lib` passes 1160 and `cargo test --package xtask`
passes 853 (up 5). fmt clean; three kernel builds and four clippy runs silent,
each run as its own command; one fewer warning in the test build than the
baseline and none added. Pins verify, all six djinn suites pass, all three
images build, virtio probe ×3, plain ×6 and idle ×6 pass.
