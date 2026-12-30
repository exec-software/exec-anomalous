# ADR 0356 — Half a channel

- Status: Accepted; the rules travel out, and nothing travels in
- Date: 2026-12-29
- Follows: [ADR 0355](0355-the-rules-as-data.md)

## Context

[ADR 0355](0355-the-rules-as-data.md) made the rules data. The desktop side
reads that shape and shows nothing, because nothing carries the records from
one to the other.

## Decision

`xtask firewall-rules <transcript>` reads a captured run and writes the rules
as the shape a reader wants:

```json
{"rules":[{"when":"asked","at":0,"allows":true,"protocol":1,"to_port":null,
"from":"10.0.2.0","from_prefix":24},{"when":"asked","at":1,"allows":true,
"protocol":17,"to_port":68,"from":null,"from_prefix":null}],
"otherwise":"refuse","writable":false}
```

### It is half a channel, and it says so

The rules come **out**. Nothing goes back in, and `writable: false` carries
that fact to whatever reads it, so a reader can show a policy without offering
controls that do nothing. **A control that looks live and does nothing teaches
somebody they have changed a firewall when they have not**, which is worse than
no control at all. The desktop side now hides its controls on that word rather
than disabling them.

A way in is a separate decision with its own argument, deliberately not taken
here. The shell reads a keyboard, not this port, and **a serial port that
accepted commands would be an unauthenticated way to set a firewall on anything
that could reach it.** That is not a thing to add as a convenience on the way to
a settings pane. It is also why this is not simply "the other half, later": the
other half needs an argument about who is allowed to ask, and that argument has
not been had.

### A transcript is a history, not a state

One run reports its rules more than once — what it opened with, and what it
answered when asked. Those are different moments, and the policy may differ
between them. So this reports **one reading**, the last in the transcript, with
the default from the record that reading came with, and refuses rather than
blending two: a display assembled from the rules of one moment and the default
of another is **a policy that was never in force**.

For the same reason a later change to the default wins over an earlier reading
of it, and a change that was *refused* does not count. Both are tested.

Rules with no default at all are refused rather than defaulted. The same rules
behind a refusing default and an allowing one are different machines, and
guessing which would be guessing the most consequential field.

## What happened

A real run, end to end: the kernel booted under QEMU, wrote its rules to its
serial port, the transcript was captured, and this command read it. Then that
command's stdout, unedited, went through the desktop's own reader:

```
{"rules":["allow icmp from 10.0.2.0/24","allow udp port 68"],
 "otherwise":"refuse","writable":false}
```

Those are the words the kernel's own shell prints for the same two rules, and
nothing on the path shares code with the thing that prints them.

**Where that agreement is held, and what it does not prove.** The two
repositories cannot test each other. The kernel side pins what it writes, the
desktop side pins what it reads — as the exact bytes this command produced,
labelled as such — and either moving alone fails one of them. That is not the
same as a harness running both: nothing checks that the kernel still emits this
today, so a change to that fixture is a reason to re-run the tool rather than a
reason to edit the string, and the note above it in the test says so.

## What this does not do

Nothing watches a run as it happens. A transcript is read after the fact, so a
reader shows a policy as of whenever the capture ended.

Nothing carries this to the desktop *automatically*. It is a command that
prints, and something still has to run it and hand the result over.

`cargo test --package xtask` passes 886 (up 12). fmt clean; three kernel builds
and five clippy runs silent, each run as its own command. Pins verify, all six
djinn suites pass, all three images build, virtio probe ×3, plain ×6 and idle ×6
pass.
