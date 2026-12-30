# ADR 0353 — Rules, an order and a default

- Status: Accepted; the firewall has a policy
- Date: 2026-12-29
- Follows: [ADR 0352](0352-making-an-arrival-happen.md)

## Context

[ADR 0351](0351-the-gate-an-arrival-passes.md) built the seat and said plainly
that a gate with a fixed verdict is not a firewall. [ADR 0352](0352-making-an-arrival-happen.md)
removed the stated blocker — there was no way to make an arrival happen, so a
policy could not be tested. This writes the policy.

## Decision

`arrival_policy` holds up to eight rules, in order, and a default. A rule
matches on protocol, destination port and source address under a mask, each
field optional with `None` meaning any. **First match wins**, and what matches
nothing falls to the default, which is **refuse**.

The default is settable, because a default nobody can set is not a default but
a decision made elsewhere, and a run that cannot vary it cannot show it is read.

`says` returns **which rule** decided. A policy whose rules happen to agree is
indistinguishable from one that works until you can ask that.

### A rule cannot grant a capability

This is the pin the whole design is arranged around. A rule says whether this
host **wants** a packet. It cannot say whether this host can **do anything
with** one. Both have to answer yes, and they are separate checks:

- A rule allowing TCP does not make TCP work. Nothing handles it, so such a
  packet is still refused — by capability, not by policy.
- A rule refusing the address server's port does stop a lease being renewed,
  because that question is the policy's to answer.

If a rule could grant a capability, a permissive policy would read as support
for a protocol that has none, which is the worst thing a filter can claim.
There is a test on each side of it, and `says` has no field that could reach
the capability answer.

### The order of the two questions

A packet that both a rule refuses **and** nothing handles comes back refused
**by the rule**. "We did not want it" is the more useful thing to be told, and
it is the answer that stays true when a consumer is added later.

Being addressed elsewhere is checked **before** any rule, because no rule
anybody writes makes this host the one a packet was addressed to. Asking the
rules first would let a permissive policy answer on another host's behalf.

## The opening policy

An empty policy refuses everything, which is the right default and the wrong
behaviour: with no rules this host answers nothing and cannot renew its own
lease. So rules are set at boot, and setting them is a decision about what this
host is for. Two, and no wider:

1. **Control messages from this segment.** Narrower than what came before — the
   gate answered a ping from anywhere — because a source is the one thing a
   policy can say that the gate's own checks never could.
2. **Datagrams to the address server's port, from anywhere.** From anywhere
   because a lease may be offered before this host knows what segment it is on,
   and a rule assuming otherwise would refuse the message that tells it.

## What happened

```
"policy_rules":2,"policy_default_refuses":true,
"allowed_by_rule":4,"refused_by_rule":1,"refused_by_default":2
"gate_cases":7,"gate_as_expected":7
```

**`turned_away_protocol` and `turned_away_port` went to zero**, and that is the
policy working rather than the checks failing: a packet the rules refuse never
reaches the capability checks at all. The counts moved from one to the other,
which is why both are reported.

A seventh case was added to [ADR 0352](0352-making-an-arrival-happen.md)'s
battery, and it is the one only a policy can produce: a rule that **actively
refuses** something, as against the default refusing what no rule mentions. It
installs a refusing rule at the end, uses it, and takes it off again. It fires
despite two allow rules sitting ahead of it, because none of them matches that
port — **first match wins, not first rule**.

## The controls

| control | result |
|---|---|
| **the default set to allow** | **all seven cases still pass**: `refused_by_default` 2 → 0 while `turned_away_protocol` and `turned_away_port` go 0 → 1 |
| an allow-anything rule placed first | `case_refused_by_a_rule` **false**, `refused_by_rule` 1 → 0, `allowed_by_rule` 4 → 7 |

The first is the design pinned live: **a wide-open default does not make an
unsupported protocol work.** The refusals move from policy to capability and
nothing becomes reachable that was not.

The second is first-match-wins, live: a refusing rule behind a wide allow never
fires.

## A bug worth naming

The seventh case bound its baseline to `refused_before`, **shadowing the gate's
own baseline of the same name**, so `gate_refused_moved` was measured against
the policy's counter rather than the gate's. The run reported the same number
either way, because in this run both counters happened to start together — a
wrong measurement that was right by coincidence, and would have stopped being
right the moment either counter moved first. It is now `rule_refusals_before`.

## What this does not do

Nothing sets rules but the boot path. There is no way for an operator to write
a policy, which is the next thing this needs and wants a surface to be written
through, not more rule fields.

Rules do not match on source port, on an outbound direction, or on anything
stateful. A reply is allowed because a rule allows that port, not because this
host asked a question — **there are no connections here to be stateful about**.

`cargo test --package kernel --lib` passes 1184 (up 24) and
`cargo test --package xtask` passes 858 (up 5). fmt clean; three kernel builds
and four clippy runs silent, each run as its own command; one fewer warning in
the test build than the baseline and none added. Pins verify, all six djinn
suites pass, all three images build, virtio probe ×3, plain ×6 and idle ×6 pass.
