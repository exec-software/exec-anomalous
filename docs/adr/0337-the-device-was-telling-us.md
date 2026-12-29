# ADR 0337 — The device was telling us

- Status: Accepted; the signal is read, and nothing is delivered yet
- Date: 2026-12-29
- Follows: [ADR 0336](0336-a-device-with-no-manners.md)

## Context

Every receive in this kernel spins. The device may be able to say when it has
done something, and if it can, polling is a choice rather than a necessity —
but nobody had asked.

The temptation is to wire an interrupt: a vector, an IDT entry, the controller
unmasked, the device configured to signal. That is a lot of machinery resting
on an assumption nobody had tested, and the kernel arms interrupts at
`lib.rs:564` while the network work happens at `lib.rs:234`, so the machinery
would have to move as well.

**The narrower question comes first: is the device telling anybody?**

## Decision

Map the interrupt-status structure and read it. Take no interrupt, configure
none.

The capability that names that structure **has been decoded since this driver
was written and was never mapped**. `structure_kind::interrupt_status` exists,
`kind_of` returns it, and the probe has a string for it in a table — and no
code ever asked the device for the region. So whether this device signals was
*unknown*, not absent, and it had been unknown for every brick in this series.

`signalled()` is **read-to-clear**: reading returns the bits set since the last
read and clears them. A reader learns "something was signalled since I last
looked", never "something is signalled now". There is one reader, and two
would take each other's answers.

`signals()` and `signalled()` are kept apart: `None` is "there is nothing to
read" and `Some(0)` is "nothing was signalled". A driver that collapsed them
could not tell a device with no status byte from a quiet one.

Mapping it is **not** a bring-up requirement. A driver that polls needs nothing
from the byte, and a bring-up that failed over a byte nobody reads would be a
worse outcome than not reading it.

## Evidence

```
"described":true,"before":1,"before_read":true,"after":1,"after_read":true,
"again":0,"frames":1
```

- **`described: true`** — the device does describe a status byte. The decoding
  was of something that is really there.
- **`before: 1`** — bit zero was *already set before anything was asked of it*.
  Bring-up advances both queues, and the device signalled it. **This kernel has
  been ignoring that signal since the first brick.**
- **`after: 1`** — set again once a frame moved.
- **`again: 0`** — read twice in a row, the second read reports nothing. It
  clears on read, so every reading of it is a statement about the past.

### The control

Arm the register and then send and receive **nothing**:

```
"before":1,"after":0,"frames":0
```

Bit zero is genuinely tied to the device advancing a queue, not a bit that is
always set. Without this the `after: 1` above would support no conclusion at
all.

So: **the device raises a queue signal on every queue advance, it has been
doing so since bring-up, and nothing in this kernel has ever read it.** That
is the evidence that wiring an interrupt is worth the machinery — there is
something to deliver.

### What the rude device adds

[ADR 0336](0336-a-device-with-no-manners.md)'s double now carries a status
byte too, which reaches a case the live device cannot show: **a device that
describes the byte and never sets it.** That distinction matters, because it is
the difference between polling by choice and polling by necessity.

## What this does not do

No interrupt is taken, no vector is allocated, nothing is unmasked, and the
receive paths still spin. Reading a status byte after the fact is not delivery
— it is the measurement that says delivery is worth building. The boot-order
problem is untouched: the network work still runs three hundred lines before
interrupts are armed, and a frame arriving while nothing polls is still a frame
nobody sees.

`cargo test --package kernel --lib` passes 1053 (up 3) and
`cargo test --package xtask` passes 764 (up 7). fmt clean, all three clippy
runs silent, pins verify, all six djinn suites pass, all three images build,
probe live ×3 and plain live ×6 pass.
