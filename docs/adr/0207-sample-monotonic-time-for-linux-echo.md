# ADR 0207 — Sample monotonic time for Linux echo

- Status — Accepted for the opt-in single-caller echo proof
- Date — 2026-12-21
- Extends — [ADR 0206](0206-return-the-stack-limit-and-retire-the-linux-caller.md) and [ADR 0203](0203-return-unavailable-for-the-loader-rseq-probe.md)

## Context

The silent `true` program exits after receiving the stack limits. The reviewed
`/usr/bin/echo Anomalous` launch follows a different path through libc. It
asks for eight bytes of nonblocking entropy and, when the service is
unavailable, reads the monotonic clock twice into the same stack buffer.
The kernel already counts delivered timer interrupts. The native service
can return elapsed time without knowing the Linux clock ID, output
address or timespec layout.

## Decision

Give echo an independent image, launch plan, userspace veil feature and
transcript verifier. Pin its executable and argument vector, reuse the
reviewed interpreter and libc, and keep the existing `true` scenarios and
their terminal disposition. A configured input path selects a copy of
the pinned bytes. It cannot change guest arguments or grant a new profile.

Preserve four stopping points in clean caller lifetimes. In scenario 21
hold the entropy request. In scenario 22 the veil recognizes only the
observed sequence-26 `getrandom` call after the stack reply and returns
`-ENOSYS` through scalar completion. Do not write the requested buffer or
reuse launch randomness. Stop at the first clock request. Scenarios 23 and
24 complete one and two clock requests respectively.

### Authority and timebase

Native operation 41, `caller_monotonic_operation`, accepts the current
invocation sequence followed by five zero words. Require the authenticated
service, the matching suspended request, the preceding committed result,
a closed file-service report and clear copy state. A successful sample
returns native success, the same sequence and elapsed nanoseconds. Bind it
to that invocation's correlation. Reject stale, malformed and repeated
requests without replacing the sample. No argument identifies memory or
permits setting a clock.

Read the boot timebase with interrupts disabled. Convert delivered ticks
using the PIT divisor and input frequency, widening before multiplication
and dividing only once.

```text
elapsed_ns = floor(tick × 11932 × 1000000000 / 1193182)
```

Reject a foreign or saturated timebase, an unrepresentable duration or a
backward sample. Equal successive times are valid at this resolution.
The serial verifier also requires nondecreasing time across clean launches
in the same boot. Independent boots have separate time origins.

### Linux output and retirement

The veil checks the observed `clock_gettime(CLOCK_MONOTONIC, …)` requests
at sequences 27 and 28, including the destination and predecessor. It
splits each matching result into signed little-endian 64-bit seconds and
nanoseconds. Use the existing 16-byte staged stack delivery with a separate
journal and completion for each invocation. The second write must start
with the bytes committed by the first. The supervisor checks the live
stack range, invocation, bytes and completion before returning to the
caller. Every held successor remains distinct from an accepted process
exit.

## Consequences

The last launch reaches the libc `brk(0)` query at sequence 29. Leave it
pending and retire all three tasks after observing peer progress. This
scope provides neither heap growth nor standard output. The clock follows
delivered interrupts and makes no guarantee of wall time, high resolution
or cryptographic entropy. General clock selection, random-byte delivery
and arbitrary program loading remain separate work.
