# ADR 0338 — Which way it would arrive

- Status: Accepted; the mechanism is known, and no handler is built
- Date: 2026-12-29
- Follows: [ADR 0337](0337-the-device-was-telling-us.md)

## Context

[ADR 0337](0337-the-device-was-telling-us.md) established that the device
signals every queue advance and nothing reads it. The next step is delivery,
and delivery needs a mechanism: a vector, an entry, a controller input
unmasked.

**Which mechanism is not a choice this kernel gets to make.** It is a property
of the function, and a different one for each of the three ways PCI delivers an
interrupt — a wired pin, message-signalled interrupts, or the extended kind.
Building the wrong one is work spent on a mechanism the device does not have,
and the only way to know is to ask the function.

## Decision

Read how the function can be made to interrupt, and write nothing.

`device_interrupts` reads the pin, the line firmware wired it to, whether the
pin is disabled, whether it is asserted, and whether either message-signalled
capability is present. The module deliberately **cannot** enable anything: the
write that would is not in it.

Two distinctions it keeps:

- **A pin with no line is not wired.** Firmware leaves a line byte behind on
  functions with no pin, and believing it would have this kernel unmask a
  controller input nothing will ever assert.
- **The pin and the line are different halves of one word**, as are the command
  and status bits. A reader that took either pair from the same half would
  report a function on INTA# wired to line 11 as a function on *pin* 11, which
  is not a pin at all.

## What the device said

```
"found":true,"pin":1,"line":11,"pin_disabled":false,"pin_asserted":true,
"message_signalled":false,"message_signalled_extended":true,
"wired":true,"possible":true
```

Both mechanisms are available: INTA# wired to line 11, **and** MSI-X. The
function is not forbidden from using its pin.

And **`pin_asserted: true`** — the pin is asserted *right now*. ADR 0337 found
a status byte nobody reads; this finds a physical interrupt line the device is
holding up with nothing servicing it.

## The acknowledgement, and the control that nearly went the other way

A handler cannot be written without knowing what lowers the line. So the pin is
read again after the status byte has been read down to zero:

```
"again":0,"frames":1,"pin_asserted_afterwards":false
```

**Reading the virtio status byte is what lowers the PCI interrupt pin.** On a
level-triggered input, a handler that does not read it will re-interrupt
forever.

That is a causal claim, so it was controlled — and **the first control was
wrong in a way that would have recorded the opposite conclusion.** It suppressed
two of the three status reads and left the third, so the byte was still read,
the pin still fell, and the result looked like "the pin falls on its own". With
*every* read suppressed:

```
"before":0,"before_read":false,"after":0,"after_read":false,"again":0,
"frames":1,"pin_asserted_afterwards":true
```

The pin stays up. **A control that leaves one path open measures nothing**, and
this one was within a hair of being written down as a finding.

## What this does not do

No vector is allocated, no entry is made, nothing is unmasked, and no handler
exists. Which mechanism to build on is now a measured fact rather than an
assumption, and that is all this is. The boot-order problem is untouched: the
network work still runs at `lib.rs:234` and interrupts are armed at
`lib.rs:564`, so the first brick that actually delivers one has to change the
order rather than add to it.

`cargo test --package kernel --lib` passes 1061 (up 8) and
`cargo test --package xtask` passes 771 (up 7). fmt clean, all three clippy
runs silent, pins verify, all six djinn suites pass, all three images build,
probe live ×3 and plain live ×6 pass.
