# ADR 0339 — The first thing we did not ask for

- Status: Accepted; an interrupt is delivered and serviced
- Date: 2026-12-29
- Follows: [ADR 0338](0338-which-way-it-would-arrive.md)
- Plan: [network-interrupt-sequencing](../plans/network-interrupt-sequencing.md)

## Context

[ADR 0337](0337-the-device-was-telling-us.md) found a status byte nobody read.
[ADR 0338](0338-which-way-it-would-arrive.md) found the device on INTA#, line
11, **with its pin already asserted** and nothing servicing it, and measured
that reading the status byte is what lowers that pin.

Everything in this driver so far happened because the kernel asked. This is the
first thing the hardware caused.

## The claim that was wrong

Three write-ups said the network work runs at `lib.rs:234`, interrupts are
armed at `lib.rs:564`, and this brick would have to **move boot order**.

`lib.rs:564` is `console::draw_text_fallback()`. External interrupts are armed
at `lib.rs:681`. The gap is 234 → 681 and it runs the right way round: **the
device is brought up long before interrupts are armed, so nothing had to
move.** The arming is added after `enable_external_interrupts`, and the order
above is untouched.

## Decision

### The handler must not take the device's lease

The obvious route to the status byte is `published_network_device`, which hands
the device out under a borrow flag. **An interrupt handler must never take
it.** The handler can fire while the main path holds the borrow; the borrow
would be refused; the byte would go unread; the pin would stay asserted; the
interrupt would re-enter at once — and the main path would never get to finish
the work that releases the borrow. A lock-ordering deadlock whose outer loop is
the interrupt controller.

So `network_interrupt` holds the status byte's *address*, published once at
bring-up and read with no flag, no lock and no refusal. It is a distinct region
from the rings, so reaching it needs no coordination with them.

This has a cost worth stating: the byte is read-to-clear, ADR 0337 noted there
is one reader, and **once a handler is the reader, that reader is the handler.**
Anything on the main path that reads it after the line is unmasked competes for
the same clear and will see zero while believing the device went quiet.

### The line is derived, never assumed

`placement_for` turns a line into a vector, a controller and a **bit**. On the
second controller line 11 is bit 3, and `1u8 << 11` is zero — an unmask that
unmasks nothing, indistinguishable from a device that never interrupts. A line
outside 0–15 is refused rather than shifted by, including `0xff`, the value
firmware writes for a line it did not assign.

### Order is the mitigation, not a check

The handler is given what it needs **before** the line is unmasked, because the
pin is already asserted and the interrupt arrives on the first instruction
after the unmask. There is no window afterwards in which to install a handler,
and an unhandled vector is a triple fault rather than a wrong number.

Masks are cleared bit by bit rather than written whole: the timer and keyboard
are a policy `restrict_to_*` owns, and writing a mask byte here would silently
revoke whichever was armed. The result is read back from the controllers rather
than inferred from the write having been issued.

## What happened

```
"published":true,"line":11,"unmasked":true,"serviced":1,"unreadable":0,
"last_signal":1,"pin_asserted":false,"still_unmasked":true
```

A handler ran. It read the byte and got **1** — bit zero, a queue the device
advanced, so it saw a real signal rather than merely running. The pin is down,
and the line is still unmasked afterwards.

## The controls

| control | result |
|---|---|
| publish the handler, never unmask the line | `serviced:0`, `pin_asserted:true` — nothing delivered, pin stays up |
| unmask the line's bit, leave the cascade closed | `unmasked:false` — caught by the read-back before anything ran |
| **handler acknowledges the controller but never reads the status byte** | **the run dies on its deadline** |

The third is the one the whole design rests on. With the status read removed the
kernel never gets past the interrupt: it re-enters forever on a level-triggered
line, exactly as predicted, and the smoke's deadline is what notices. The
`pin_asserted` guard is what will notice if that protection is ever lost.

One reporting hazard found while controlling: on an early return the later
fields keep the value they were initialised with, and **a guard that did not
check `unmasked` first would pass on them vacuously.** The checks are ordered
accordingly.

## What this does not do

No MSI-X, though the device offers it and it is the better mechanism — no
sharing, no level-triggered acknowledge dance. It needs a table mapped and an
address and vector written into the function, and it should not be built in the
same change that first proves delivery works at all.

And nothing **waits** on this interrupt. The handler counts and acknowledges;
the receive paths still poll. Turning a delivered interrupt into a wake-up
needs something to wake, and nothing in this kernel sleeps yet.

`cargo test --package kernel --lib` passes 1069 (up 8) and
`cargo test --package xtask` passes 779 (up 8). fmt clean, all three clippy
runs silent, no new warnings in any build, pins verify, all six djinn suites
pass, all three images build, probe live ×3 and plain live ×8 pass.
