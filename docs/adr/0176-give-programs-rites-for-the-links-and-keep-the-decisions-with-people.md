# 0176: Give programs rites for the links, and keep the decisions with people

- Status: Proposed
- Date: 2026-12-23
- Supersedes: none
- Superseded by: none
- Related: ADR 0175 (the five links), ADR 0040 (who is asking), ADR 0131 (Milestone 1)

## Context

ADR 0175's five links are implemented in the kernel and qualified: `exposure_table`,
`port_table`, `bond_table`, `purpose_table` and `act_authority`, with 723 kernel lib tests and
fifteen smoke targets covering them.

**No program can reach four of them.**

Links 1 to 4 are enforced on the endpoint IPC path — `ipc::send_authorized` and
`ipc::receive_authorized_with`. Outside the kernel's own tests, the only caller of either is
`arch/x86_64/control_test.rs`, the feature-gated control-path qualification fixture. The rite
surface a vessel actually uses has eight operations (`console_write`, `input_read`, `task_exit`,
`task_yield`, `display_update`, `session_input_read`, `semantic_surface_submit`,
`semantic_surface_read`) and **none of them touches an endpoint**. A Ny vessel cannot declare a
port, cannot send through a bond, and cannot receive with a stated purpose.

Link 5 is the exception: `act` is asked inside `rite::validate_call`, so every rite a vessel
issues goes through it, and the ledger records what it decided.

This is the repository's recurring failure, found for the third time in this line of work: a
mechanism that exists, is enforced, is tested, and has nowhere to be called from. It was found by
grepping for callers rather than by reading the tests, which all pass.

It also blocks the layer above. The kernel compares purposes as opaque `u32`s; naming them —
so that two services cannot mean different things by the same number — belongs above the kernel
and therefore in Ny. A naming layer has nothing to call until these rites exist.

## Decision

Add rite operations for the links, and **do not** add rites for the decisions.

### What a program gets

- `port_declare` — declare an export port and what everything leaving through it carries. Refused
  unless the program's exposure permits it, which the program did not write.
- `endpoint_send` — send through a bond the program holds a reference to, carrying a label its
  own port produced.
- `endpoint_receive` — receive, stating what the value is wanted for.

These let a program *participate* in the chain.

### What a program does not get

No rite admits a program to an exposure, binds two endpoints, or rules what a purpose may use.
There is deliberately no `expose_admit`, no `bond_bind`, no `purpose_rule`.

**A program may ask "may I", and may not answer it.** Every one of those three is a decision about
somebody's data, every one requires an attended actor in the kernel already, and a rite is
precisely a thing an unattended program can issue at three in the morning. Exposing them as rites
would make the attendance check a formality — the program would assert attendance, and link 5
cannot presently tell the difference, which ADR 0175 records as open.

Those decisions are reached through the shell and the supervisor, which are privileged and
attended by construction, and that asymmetry is the design rather than a staging order: the
authority surface for programs and the authority surface for people are not the same surface, and
the links hold because they are not.

### Consequences for the ABI

Three operations, three rights, and their payload kinds are added to `anomalous-abi`. The crate is
data layout only, so it gains the shapes and none of the policy — transport, authorization and
policy stay above it, per its own statement of scope.

## Consequences

The endpoint IPC path becomes reachable from a vessel, so links 1 to 4 start being enforced
against programs rather than only against fixtures. The qualification for that is a Ny vessel that
declares a port, sends, and is refused a purpose nobody granted — a smoke target, not a unit test,
because the defect this ADR records is one no unit test could have caught.

The decisions stay unreachable from programs, which means a running system cannot yet grant any of
them: a person's surface for admitting, bonding and ruling does not exist. Until it does, the
tables can only be populated by the host at bring-up, so the first vessels exercise rules the
system gave itself. That is a real limit and is stated rather than implied.

Attendance remains assertable. This ADR narrows the blast radius of that — the three operations
where attendance decides the answer are not reachable from a program at all — but it does not fix
it, and a person's surface cannot be built on an assertable attendance without inheriting the
problem.

## Alternatives considered

**Expose all five links as rites and rely on the attendance check.** Rejected. Attendance is
asserted, so an unattended program could grant itself every classification for every purpose. The
check would read as enforcement and function as documentation.

**Route endpoint IPC through the existing `console_write` shape.** Rejected. It would make the
label and the purpose into payload fields of an unrelated operation, which is how a classification
becomes something a sender writes — the exact defect link 2 exists to prevent.

**Leave links 1 to 4 for the desktop layer to enforce in Lambda.** Rejected. A check in the
desktop layer is a check a program can go around by not being the desktop layer, and ADR 0175's
whole argument is that a workspace composing programs needs authorization below the program.
