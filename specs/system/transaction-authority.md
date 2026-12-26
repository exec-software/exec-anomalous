# Transaction authority: the five links

- Status: Proposed; all five links have bounded kernel implementations
- Date: 2026-12-23
- Decision: [ADR 0175](../../docs/adr/0175-enforce-authority-at-every-link-of-a-transaction.md)
- Prototype: Antimatter's `lambda/sdk/permission.ts` and `lambda/core/policy.ts`

[ADR 0040](../../docs/adr/0040-separate-entity-identity-authentication-and-authority.md)
and [identity-and-authority](identity-and-authority.md) answer *who is asking*: entity,
authenticator, session, execution subject, grant. This note answers the question that
begins where that one ends — *and where is that checked* — and it is a different question
with a different answer.

## Why one check at the edge is not a security model

The moment one vendor's module can hand data to another vendor's module, and an agent can
arrange that on somebody's behalf, "is this allowed" stops being a question with one answer
in one place. A system that answers it once, at admission, will cheerfully move anything
anywhere afterwards on the say-so of a model — because by then nothing is asking.

Anomalous is a harness: programs expose functionality, what sits behind an export is a node,
and a workspace is built by connecting nodes that different people wrote. That is the whole
value, and it is also the reason the boundary that used to be the process is gone. When the
unit of composition is smaller than the program, the unit of authorization has to be smaller
than the program too.

So authority is checked at every link of a transaction, and a link that is not checked is not
secured by the links on either side of it.

## The five links

Each is a different question, asked of different evidence, and enforced separately. They are
not a sequence to be short-circuited: passing one says nothing about the next.

| # | Link | The question | Asked when |
| --- | --- | --- | --- |
| 1 | `expose` | May this program offer this capability at all? | Admission, and on every change to the program image |
| 2 | `emit` | May this value leave the program that holds it? | Each time an export port produces |
| 3 | `connect` | May this flow from here to there? | When a bond is made, and re-asked while it carries |
| 4 | `use` | Does the value itself permit this purpose, wherever it has reached? | At each consumer |
| 5 | `act` | May *this actor* do this, unattended? | Last, and separately |

Link 3 is the one with no precedent in a process-boundary system, and the one the design
exists for. Neither vendor knows about the other, so neither can have agreed to the flow. The
person did, and the kernel is what makes that agreement specific: this port, to that port,
carrying this label, for this long.

Link 5 is asked last and separately on purpose. An operation can be entirely within a
program's rights and still be one that should not happen with nobody watching.

## Labels travel with the value, not with its location

A classification is a property of the thing, not of the directory it was sitting in. Filing
systems launder classification: a copy out of a protected folder is an unprotected file, and
every system that has tried to fix that with inherited directory permissions has lost to the
first program that wrote a temporary file.

So a value carries its own tags and its origin, and both survive conversion and forwarding.
This is the same argument as "data is shapes": what a value *is* has to be carried by the
value, because the place it is kept is a human filing convenience and not a fact about it.

## Attendance carries most of the policy

The prototype's finding, and the one thing here that is cheap to implement and expensive to
leave out: the decisive property of an actor is not which model it is, or how much it is
trusted, or what it is called. It is whether a person can see what is happening and stop it.

A person watching can stop anything. An unattended agent at three in the morning cannot be
stopped by anybody. That difference does more work than any trust score, and unlike a trust
score it is a fact about the world rather than an opinion about a program.

So an unattended actor may do what is visible and reversible, and may not do what is neither:

| Consequence | Meaning | Unattended |
| --- | --- | --- |
| `arrangement` | Changes how things are laid out. Reversible, local, immediately visible. | Yes |
| `preference` | Persists, affects one surface, easily put back. | Yes |
| `execute` | Runs code, or starts something that runs code. | No |
| `outward` | Leaves the machine, or is seen by somebody else. | No |
| `destructive` | Destroys something a person would have to recreate by hand. | No |

Not because an agent is untrusted. Because those three cannot be undone by noticing
afterwards, and noticing afterwards is the only safeguard an unattended session has.

## One model for people and for agents

A person dragging a wire between two modules and an agent arranging the same connection are
the same operation, and go through the same check with the same vocabulary and the same
refusals.

This is not politeness toward agents. A permission system for people with an agent exception
bolted beside it is two systems, and two systems drift: every capability added to one and
forgotten on the other is either a hole or a gap, and the quiet accumulation of both is where
the incident comes from. It also fails the harness premise outright — an agent that cannot
reach what a person can reach is a tourist in a system it is supposed to be running.

The corollary is that a person's actions are checked and recorded too. A ledger that records
only what the agents did is not an account of what happened to the machine.

## A verdict is a sentence, and a grant is recorded

Every decision carries a reason a person can read, for grants as much as refusals, and where
there is an answer to "what would make this allowed", it carries that too.

A permission system nobody can read is a permission system nobody supervises, and supervision
is the entire reason to have one. A refusal that cannot say why trains people to retry until
something works, which is the behaviour the system is supposed to prevent.

The ledger records what was allowed, not only what was refused. A record of refusals
describes the things that did not happen; after an incident the useful question is what
succeeded, and that must have been written down before anyone knew to look for it.

## What exists

### Link 1, in `kernel/src/connect.rs`

An **exposure** is what a program was admitted to offer: how many export ports it may declare,
and the minimum classification every one of them must carry. Recorded per circle, which is the
kernel's protection domain, and checked both at admission and on every `declare` — a declaration
made later is still the program saying what it offers, and checking only at install time would be
the admission-time check this design exists to replace.

**The question is a floor, not a ceiling.** The dangerous direction is under-declaration. A
program that tags everything `personal` is being conservative and costs somebody an unnecessary
consent; a program that handles personal data and declares its ports unclassified has quietly
removed the classification from every value it touches, and links 2 and 3 will then do exactly
what they are told. So an exposure records the minimum, and a program cannot launder a
classification by forgetting to mention it.

**It cannot live in the program image.** The image would be stating its own floor, which is the
problem link 2 already solved once for values. An image may *propose* what it handles; what it is
*admitted* as handling is a decision made about it, by somebody else, kept somewhere it cannot
reach.

Default-deny: a program nothing admitted offers nothing. Exporting nothing is the right answer
for most programs rather than a degenerate one, and `ports: 0` says it directly.

An exposure is replaced by readmission rather than amended, because quietly widening a live
admission is how a program grows rights nobody granted. Withdrawing one stops further
declarations and does **not** shut the ports already open — that is `port_table::shut`, and a
caller who confused the two would believe a flow had stopped.

Admitting a program requires an attended actor, like making a bond.

### Link 2, in `kernel/src/connect.rs`

An **export port** is a hole in a program's side, and the port table is the register of them. Two
questions live there, usually confused with each other:

- **May anything leave at all.** A port can be shut, and a shut port emits nothing however well
  bonded its far end is. This is the program's own boundary — the thing a process used to be.
- **As what.** A port declares the classification of everything leaving through it, once, where a
  person can read it. Every value it emits carries exactly that.

The second is why this link has to exist for the third to mean anything. **A label has no public
constructor.** Its fields are private and the only way to one is `port_table::emit`, so a sender
cannot write its own — enforced by the compiler, not by convention. If it could, link 3 would be
enforcing the sender's opinion of itself: an access check that asks the applicant to fill in their
own clearance.

So a classification is a fact about where a value came from rather than a claim by whoever is
carrying it. A program that wants its values classified differently has to change the
*declaration*, where a person can read it, instead of the value, where nobody can.

Shutting a port and revoking a bond are different withdrawals and both are needed. Shutting stops
the value leaving its program at all; revoking stops it reaching one destination. A program
withdrawing a capability wants the first; a person withdrawing an agreement wants the second.

### Link 3, in `kernel/src/connect.rs`

A **bond** is a kernel-owned record that a value carrying *these* classifications may cross from
*this* endpoint to *that* one. Not "these two programs may talk": the authorization names what may
cross, because "connected" and "may carry anything" are different permissions, and conflating them
is how a reasonable connection becomes an exfiltration path.

Default-deny. A bond permits nothing it was not asked to permit, and two endpoints with no bond
between them carry nothing at all.

Asked from `ipc::send_authorized`, the authorized send path, alongside but separately from the
sigil check. The sigil answers *may this sender reach that endpoint* — authority the sender holds.
The bond answers *may this value cross from here to there* — an agreement neither vendor could
have made. A sender holding every right in the system still carries nothing without a bond, and a
bond carries nothing for a sender that was never authorized. The two refusals are distinct values,
because collapsing them would lose the distinction the design turns on.

Re-asked on every carriage, not only when the bond is made. A bond is a standing permission and
the value crossing it is different every time; a check performed once, at the moment two things
were connected, authorizes everything that follows forever — which is the admission-time check
this design exists to replace.

Tags are an opaque host-assigned bitset. The kernel stores bits and has no idea what any of them
means, deliberately: a kernel that knew `personal` from `telemetry` would be holding policy.

Bonds are directional, bound to exact endpoint incarnations rather than slots, and revocable —
with revocation taking effect on the next carriage and doing nothing about what already arrived,
which is the limit of what revocation can mean and is said rather than implied.

Making a bond requires an attended actor. Establishing a flow between two vendors is not an
arrangement change; it is the creation of a path that did not exist, and it cannot be undone by
noticing afterwards once something has crossed. That is the fifth link's rule applied to the third
link's act, not a second policy invented beside it.

### Link 4, in `kernel/src/connect.rs`

A **purpose rule** records which classifications may be used for a given purpose. The receiver
states what it wants the value *for*; the answer comes from the classification the value has been
carrying since it left its port, not from anything either party says about it now.

This is where "the label travels with the value" stops being a phrase and becomes a field.
`ipc_message` carries its label through the queue, and the queue stores it **whole**: a label is
never taken apart into flat fields and rebuilt, because a `from_parts` that reassembled one would
hand every caller in the kernel the forgery that field privacy exists to prevent — and it would
look like plumbing rather than a hole. The cleared state is `label::void()`, which no port can
produce. Provenance says where a value came *from*; the label says what it *is*, and three
programs later only the second is still true.

**The other four links govern movement; this one governs use.** That is not redundancy. Arriving
somewhere legitimately is not the same as being usable for anything the receiver happens to want:
a diagnostic bundle a person agreed to send to a support tool may be read by that tool and not fed
to a model. The bond authorized the journey, and the journey is not the purpose.

**An unclassified value restricts nothing.** Default-deny is right for movement and wrong here, and
the difference is worth being exact about. Links 1 to 3 ask whether somebody permitted this, so
silence means nobody did. This link asks what the *value* permits, and a value carrying no
classification carries no restriction — refusing it would be inventing a restriction nobody
expressed. A classified value is the other way round: only purposes a rule names.

**A refused purpose leaves the message where it was.** The question is asked in the preflight,
before the queue head is consumed, so a receiver that asked for the wrong thing has not destroyed
somebody's data in the process of being told no. A refusal that also loses the value converts a
policy question into data loss, which is worse than not checking at all, and the caller cannot
retry with an honest purpose.

### Link 5, in `kernel/src/act.rs`

`kernel/src/act.rs`, asked from `rite::validate_call` — the single admission
point every vessel rite passes through. A grant carries the actor it was made to and what it says
each of its rights costs; admission asks the attendance question after the rights check and
separately from it, and a refusal is `rite_status::denied`.

The kernel classifies nothing. It owns no table of operations and no opinion about any of them,
because what an operation costs is policy and policy stays above the kernel. A grant to an agent
must state the cost of every classified right, and an unclassified one is refused when the grant
is made rather than defaulted at the check.

The one judgement the kernel does make is the one that is not about any particular operation: an
unattended actor may do what is visible and reversible and may not do what is neither. That is
deliberately not configurable, because a policy that can grant itself attendance is not a policy.

The link is asked **last**, after every structural and rights check. Not for tidiness: everything
before it says whether the call is well formed and whether the right was conferred, and this says
whether it should happen now. Asking it last also means a verdict reaching the ledger is always
about a call that was otherwise ready to proceed.

Existing host grants are attended by definition. The
[Ny vessel test](../../docs/adr/0183-qualify-ny-link-admission.md) also issues
three agent grants with identical initial rights and consequence classes. The supervisor
sets attendance before entry. The unattended send is refused before the
kernel copies the send body or enqueues a value.

### Withdrawal between calls

The [live withdrawal test](../../docs/adr/0186-withdraw-rights-between-rites.md)
keeps the third agent attended. After the port opens, the supervisor removes
the send bit on the idle channel. Only the exact running task generation and
circle can match. All requested bits must still be held. Keep the grant,
sequence, pending state and ledger unchanged on a failed withdrawal. A
successful withdrawal takes effect before the next assessment. It cannot
restore a right. Pending operations must settle before a retry.

The third send fails the rights check before any actor decision. The
channel still assigns it a sequence. The task retains its exit right.

### The ledger

`rite_status` is one fixed ABI value for every refusal, so a `denied` on its own gives a person
debugging a vessel a number and nothing else. The sentence lives in the ledger, beside the
decision it explains.

**Grants are recorded, not only refusals.** A record of refusals describes the things that did not
happen; after something goes wrong the useful question is what succeeded, and that has to have
been written down before anybody knew to look for it. This is the half of a permission system
that is easiest to omit and least replaceable afterwards.

A decision is recorded only when the fifth link was actually reached. A call refused by an earlier
check never got that far, and a ledger implying otherwise would be answering a question nobody
asked.

It is bounded, and it says so. The ring overwrites — a kernel cannot grow one — but it counts
every decision that fell off the end, so a reader is never shown a partial record that looks
complete. An audit record that quietly loses entries is worse than none, because it is believed.

It is **not** durable, not aggregated and not an audit log: one per channel, living in kernel
memory and dying with the incarnation. It answers "what happened to this vessel, recently" and
cannot answer "what happened to this machine". A durable, machine-wide record needs its own
decision and does not exist.

## What this is not

All five links hold, and each is enforced rather than advisory: a program offers only what it was
admitted to offer, a value is classified where it leaves rather than by whoever sends it, a flow
carries only what a person bonded it for, a value is used only for purposes a person named, and an
unattended actor may not do what noticing cannot undo.

### What is bounded rather than absent

**Admission is fixed in the Ny test image.** The supervisor binds one inspected
image to a fresh task, address space, circle and exposure. It provisions the
endpoint identities and the only destination sigil. General admission still
needs to tie a verified package edition and principal to an authorized exposure.
A recomputed `anomalous-program-manifest` describes the candidate edition.
It cannot authorize itself.

**Attendance is a supervisor input.** The guest cannot supply it in any
link request. The test chooses a boolean before launch. Determining attendance
from authenticated user interaction and responding to its loss remain open.

**The guest has only the bonded path.** Link sends use `send_authorized`
and receives use `receive_authorized_with`. Raw queue operations are private
to the IPC implementation. This proof covers the Ny test channel and does
not specify how a label is carried across other transports.

**Purposes are opaque numbers.** The kernel compares them; it does not know that 7 means training
and 5 means support. Naming them is a layer above, and a layer that gets the naming wrong produces
rules that read correctly and mean something else.

The kernel's `sigil` remains what it was: task-local authority bindings with
send/receive/delegate/revoke rights, a kernel-only record and lineage. It answers whether a holder
may reach an endpoint, which is a different question from any of the five, and link 3 is asked
beside it rather than through it.

It does not place policy in the kernel. The kernel enforces; what the policy *says* is decided
above it, as [ADR 0040](../../docs/adr/0040-separate-entity-identity-authentication-and-authority.md)
places identity policy outside the kernel. `anomalous-abi` stays data layout only.

It makes no claim about resisting a program that is already inside a privilege boundary it was
granted. The five links bound what a program can reach; they do not bound what it does with
what it was given, and no part of this should be read as saying otherwise.

## Open

- Which link a `tile`-style structural composition is checked at, when the composition itself
  is the thing being granted.
- Whether link 3 is re-asked per value or per bond, and what re-asking costs on a hot path.
- How a label survives a value crossing into a foreign ABI, where there is nowhere to put it.
- What a grant's lifetime is bound to: session, entity, or the bond's own existence.
- Whether attendance is observable truthfully, or only assertable — and what a lie costs.
