# ADR 0175 — Enforce authority at every link of a transaction

- Status — Proposed
- Date — 2026-12-23
- Builds on — ADRs 0004, 0005 and 0040
- Architecture note — [Transaction authority](../../specs/system/transaction-authority.md)

## Context

[ADR 0040](0040-separate-entity-identity-authentication-and-authority.md) separates entity,
authenticator, session, execution subject and grant. That answers *who is asking*. It does not
say where the asking happens, and in a system whose unit of composition is smaller than the
program, where is most of the question.

Anomalous is a harness. Programs expose functionality; what sits behind an export is a node;
a workspace is assembled by connecting nodes that different vendors wrote. The boundary that
used to be the process is therefore gone by design, and a check performed once at admission
secures nothing that happens after admission — which, in a composed workspace, is everything.

The Antimatter prototype ran this model in anger for a year of development. Its
`lambda/sdk/permission.ts` specifies five separately enforced links;
`lambda/core/policy.ts` implements the fifth against a real control surface with a real
ledger, used by both the pointer and the agent path. The findings worth carrying across are
specific, and none of them are about which model is trusted:

- **Attendance decides most cases.** Whether a person can see and stop what is happening
  predicts the right answer better than any trust score, and is a fact rather than an opinion.
- **One vocabulary or it drifts.** The prototype deliberately refused a separate agent API.
  The cost of the second path is not the code; it is that every capability added to one and
  forgotten on the other becomes a hole or a gap.
- **Grants need reasons.** A verdict without a readable sentence is unsupervisable, and an
  unexplained refusal trains people to retry until something works.
- **The ledger must record grants.** After an incident the useful question is what succeeded.

The kernel today has `sigil`: fixed-capacity task-local authority bindings with
send/receive/delegate/revoke, a kernel-only record and lineage. That is a sound mechanism for
the third link and is not itself any of the five. Neither the five links nor the attendance
distinction exists anywhere in this repository.

## Proposed decision

Authority is checked at **every link of a transaction**, not once at its edge. Five links,
each a distinct question asked of distinct evidence, each enforced separately, and none
implying another: `expose`, `emit`, `connect`, `use`, `act`.

A value carries its own classification and origin, and both survive conversion and
forwarding. Authorization never depends on where a value is stored, because storage location
is a human filing convenience and a copy launders it.

Actors are people, agents and the host, under **one model and one vocabulary**. A person's
actions are checked and recorded on the same path as an agent's. An unattended actor may
perform operations that are visible and reversible — `arrangement`, `preference` — and may
not perform `execute`, `outward` or `destructive`, because those three cannot be undone by
noticing afterwards and noticing afterwards is the only safeguard an unattended session has.

Every verdict carries a reason a person can read, for grants as much as refusals, and a
remedy where one exists. The ledger records grants as well as refusals.

The kernel enforces; it does not hold the policy. What the policy *says* is decided above the
kernel, consistent with ADR 0040 placing identity policy outside it. `anomalous-abi` remains
data layout only.

## Consequences

A new privilege boundary, so this ADR is required before implementation and is Proposed, not
Accepted. **All five links now have bounded kernel implementations.** No performance claim here is
measured.

Link 5 is `kernel/src/act.rs`, asked from `rite::validate_call` after every other check, with a
bounded per-incarnation ledger that records grants as well as refusals and counts what it has
forgotten. Every grant that exists today is the host's, so it refuses nothing that was qualified
before it: 692 kernel lib tests pass, as do all fifteen smoke targets AGENTS.md requires.

Links 1, 2 and 3 are `kernel/src/connect.rs`. Link 1 is an exposure per circle — how many ports a
program may declare and the minimum classification each must carry — checked at admission and on
every declaration. Link 3 is asked from `ipc::send_authorized` beside the
sigil check and separately from it, default-deny, re-asked on every carriage. Link 2 is the port
table that produces labels: a label has no public constructor, so a sender cannot write its own,
and the compiler rather than a convention enforces it. Link 4 is a purpose rule per purpose, asked at receive, in the preflight so that a refusal leaves
the message in the queue. It is the link that required the label to survive delivery:
`ipc_message` now carries it, stored whole rather than decomposed, because a `from_parts` that
rebuilt a label would reopen link 2's forgery hole as plumbing. 723 kernel lib tests pass, as do
all fifteen smoke targets.

Fourteen unit tests cover the fifth link's decision and ledger, twenty-eight cover exposures,
ports, bonds and purposes, and eight cover the seam. Three of those five
were each confirmed to fail when the call they check is removed — the mechanism is reached, not
merely present. That discipline earned itself immediately: the module registration first landed
inside an existing `#[cfg(any(test, ...))]` block, so `cargo test --lib` was green while the
kernel proper did not contain the module at all, exactly as AGENTS.md warns for this crate.

Cost: a check per link on paths that currently have none, including one in the data path of
every bond. The architecture note records that re-asking cost as an open question rather than
assuming it away; a performance claim about any of this needs measured proof like any other.

Benefit: composition becomes safe to offer. A kit whose pieces can be connected by anybody is
only shippable if the connection itself is the thing being authorized, and link 3 is that.

Risks, recorded plainly. An exposure is keyed to a circle, and **binding a circle to a program
image is not modelled** — so the kernel enforces what a program was admitted as, and what admits
it is still outside this; `anomalous-program-manifest` is where that join belongs and it is not
built. **Attendance is asserted rather than observed**: it can be claimed, and an asserted
attendance is a lie an unattended agent can tell. **The unauthorized `send` is still reachable**
and carries an unlabelled value, which the fourth link correctly permits every use of — correct
for the value, wrong for the system. **Purposes are opaque numbers** to the kernel; a layer above
that names them wrongly produces rules that read correctly and mean something else. Whether the kernel can observe attendance truthfully — and what a
false claim costs — is unresolved and is listed as open. Until it is resolved, attendance
bounds honest actors and does not resist dishonest ones, and no part of this should be read
as claiming otherwise.

## Alternatives considered

**Check at admission only.** Cheapest, and the current shape. It secures the program image
and nothing a composed workspace does afterwards, which is the part this system is for.

**Process-boundary isolation, as a conventional kernel does.** Well understood, and
incompatible with the premise: the thing being composed is smaller than a process, so a
boundary at the process is a boundary around the wrong object.

**A separate, narrower agent API.** Tempting, and rejected by the prototype on evidence. Two
systems drift, and an agent confined to a subset is a tourist in a system meant to be run
from either side.
