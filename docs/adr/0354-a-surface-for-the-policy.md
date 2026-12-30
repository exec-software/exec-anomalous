# ADR 0354 — A surface for the policy

- Status: Accepted; rules can be read and written from the shell
- Date: 2026-12-29
- Follows: [ADR 0353](0353-rules-an-order-and-a-default.md)

## Context

[ADR 0353](0353-rules-an-order-and-a-default.md) gave the firewall rules, an
order and a default, and ended by saying what it did not do: nothing set rules
but the boot path, so the policy in force was one baked into the kernel rather
than one anybody made. It also said the next thing wanted was a surface and not
more rule fields.

## Decision

A `firewall` command in the bootstrap shell.

```text
firewall                        show what is in force
firewall allow <match>          add a rule, at the end
firewall refuse <match>         add a rule, at the end
firewall default allow|refuse   what happens to what no rule matches
firewall forget                 take the last rule back off

<match> := anything | <clause> [<clause> ...]
<clause> := icmp | udp | tcp | port <number> | from <a.b.c.d>[/<bits>]
```

Not behind a development feature. A policy nobody can read is a policy nobody
can check, and this one is in force in every build that has a network.

### The grammar refuses rather than guesses

A rule nobody meant is worse than no rule. So every word has to be one of the
words, every number has to fit, and **anything left over at the end is an error
rather than a thing ignored** — a trailing word nobody read is a clause nobody
applied, which is the quietest way to end up with the wrong policy.

Two refusals are judgement calls worth stating:

- **The same clause twice is refused**, rather than taking the last. A line
  saying two different things about one field was not understood by whoever
  typed it, and guessing which they meant is how a policy ends up being one
  nobody set.
- **`anything` has to be spelled out.** A bare `firewall allow` would be the
  most dangerous rule anybody could write and the shortest to type by accident,
  so the rule that matches everything says so in its own words. `anything`
  alongside a clause contradicts it and is refused too.

Setting the default to allow says so on screen in as many words, because a
packet then arrives accepted on the grounds that no rule objected. It still
does not open a protocol nothing handles — capability is a separate check,
which [ADR 0353](0353-rules-an-order-and-a-default.md) pinned and measured.

### A shape of its own at the boundary

`firewall_rule` is not the policy's own `rule`. The policy is reached through a
borrow, and the shell holds what it reads for as long as it takes to print it;
handing out the internal type would hand out something whose lifetime is the
borrow's. `None` stays `None` across that boundary rather than becoming a zero,
because neither the protocol nor the port field has a spare value — a sentinel
there would be a rule about whatever number got picked.

## What happened

Typing at it, live, through `dispatch` rather than straight into the command:

```
"did":"show","rules":2,"room":8,"default_refuses":true
"did":"add","allows":true,"added":true
"did":"refused","why":"unknown_word"
"did":"forget","dropped":true
"did":"default","refuses":false,"set":true
"rules_before":2,"added":true,"as_typed":true,"unread_changed_nothing":true,
"forgotten":true,"default_opened":true,"default_closed_again":true,
"as_found":true,"every_one":true
```

It goes through `dispatch` because the thing under test is whether the **word**
gets there. The grammar has its own tests and the policy has its own tests, and
**neither shows that the word reaches them**: `classify` has to return the verb,
the match arm has to exist, and the arch functions have to be exported — three
joins, every one of which compiles clean while doing nothing.

The probe leaves the policy as it found it. A probe that widened the live
policy and left it widened would be a hole opened by the thing meant to check
there was not one.

## The controls

| control | result |
|---|---|
| the verb unwired from `classify` | `added` false, `as_typed` false, `default_opened` false, `every_one` **false** |
| the parser reads the port clause and drops it | **`added` still true**, `as_typed` **false**, `every_one` false |

The second is the one that earned a field. A clause dropped between the words
and the rule leaves a rule in the policy and the count correct, so **a probe
that counted rules would have passed it** — and the rule in force would not be
the rule anybody typed.

The first is worth reading carefully: with the verb completely unwired,
**three of the seven fields are still true.** `unread_changed_nothing`,
`forgotten` and `as_found` are all satisfied by nothing happening at all. They
are kept, because each catches something the others do not, but only
`every_one` is worth gating on, and the verifier names each separately so a run
says which.

## What this does not do

**Nothing here survives a restart.** The rules go back to what the boot path
sets every time, so this is a surface for trying a policy, not for keeping one.
A rule somebody relies on belongs in the boot path until there is somewhere to
write one down — and that is now the next thing, not another rule field.

There is no way to remove a rule from the middle, only the last. Indices are
what a run reports, and renumbering them under a reader would make a report
about rule 3 a report about nothing.

The virtio probe build has no policy, so **it has no word for one either**. A
verb gated one way and called the other breaks that build; that is the
`count_a_question` fault again, and it is how this one was found.

`cargo test --package kernel --lib` passes 1202 (up 18) and
`cargo test --package xtask` passes 866 (up 8). fmt clean; three kernel builds
and five clippy runs silent, each run as its own command; three fewer warnings
in the test build than the baseline and none added. Pins verify, all six djinn
suites pass, all three images build, virtio probe ×3, plain ×6 and idle ×6 pass.
