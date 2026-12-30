# ADR 0355 — The rules as data

- Status: Accepted; a run reports which rules are in force, not only how many
- Date: 2026-12-29
- Follows: [ADR 0354](0354-a-surface-for-the-policy.md)

## Context

[ADR 0354](0354-a-surface-for-the-policy.md) gave the firewall a surface, and
`firewall show` printed the rules to the screen. That told a person and nobody
else. Anything that wants to **show** this — a settings pane, a reader of a run
— needs the rules themselves, and **a count is not the rules**.

The desktop side was built against this gap and says so on its face: with no
rules to read it shows nothing rather than an example, because an example
policy on a settings page reads as the policy in force.

## Decision

One record per rule.

```
{"schema":1,"event":"bootstrap_shell.firewall.rule","level":"info",
 "when":"opening","at":0,"allows":true,"protocol":1,"to_port":null,
 "from":"10.0.2.0","from_prefix":24}
```

**One flat record each rather than one record carrying a list**, because the
reader on the other end takes scalars and refuses an array outright. That turned
out to be a limit worth keeping: a rule per line stays greppable, and a run with
four rules reads as four lines rather than one long one.

### `null` is any

Not a zero, and not an absent field. There is no spare value in a protocol or a
port, so a zero standing for "any" would be a rule about whatever number got
picked — and an absent field cannot be told from one a writer forgot. The
reading side is pinned to match: a test puts `"protocol":0` in a transcript and
expects it read back as protocol 0 rather than as any, because **a reader that
turned null into zero would make a rule look narrower than it is.**

### `when` says which moment

`opening` for the policy the boot path set, `asked` for an answer to somebody
typing `show`. Without it two readings are indistinguishable, and a reader
cannot tell the policy in force from the one this host started with. It was
added after a live run emitted the same rule twice with nothing to tell the
copies apart.

## What a run now pins

The opening policy's **content**, which until now lived only in source:

```
"when":"opening","at":0,"allows":true,"protocol":1,"to_port":null,"from":"10.0.2.0","from_prefix":24
"when":"opening","at":1,"allows":true,"protocol":17,"to_port":68,"from":null,"from_prefix":null
```

Two rules, exactly the two [ADR 0353](0353-rules-an-order-and-a-default.md)
argues for. The verifier holds them by value, in order, and refuses a third, a
widened one, a refusing one where an allowing one belongs, and numbers out of
order — because first match wins, so **the numbers are the policy**.

The source says what this host was *built* to open with. A run says what it
*did*.

## The control, and why it matters more than the others

The opening ICMP rule's source was changed from `10.0.2.0/24` to anywhere, and
the run was read:

```
xtask: opening rule 0 reported `true 1 null null null`,
       and this host is built to open with `true 1 null 10.0.2.0 24`
```

**Every other field in that run was identical.** The attention record matched
byte for byte: all seven gate cases passed, `every_one` was true, every counter
agreed. The firewall had been opened to every sender on earth and **nothing
else noticed**.

The reason is worth stating plainly, because it is the general case rather than
an accident of this segment: nothing off-segment ever arrives here, so widening
the rule changed no verdict, and a check that watches verdicts cannot see a
policy get wider than the traffic. **Only a pin on the rule itself catches a
widening that nothing exercises** — which is most of them, on a quiet network,
and all of them until the day somebody hostile is on the wire.

## What this does not do

Still nothing carries these records to the desktop. The pane reads a shape this
now produces, and joining them is a channel nobody has built; that is the next
thing, and it is not a firewall change.

A reader still cannot ask for the rules. They arrive when this host opens and
when somebody types `show`, both of which are the kernel's choice of moment.

`cargo test --package kernel --lib` passes 1202 and
`cargo test --package xtask` passes 874 (up 8). fmt clean; three kernel builds
and five clippy runs silent, each run as its own command; three fewer warnings
in the test build than the baseline and none added. Pins verify, all six djinn
suites pass, all three images build, virtio probe ×3, plain ×6 and idle ×6 pass.
