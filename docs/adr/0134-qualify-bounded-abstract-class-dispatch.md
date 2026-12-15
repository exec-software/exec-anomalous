# ADR 0134: Qualify bounded abstract class dispatch

- Status: Accepted for experimental host qualification
- Date: 2026-12-02
- Builds on: ADRs 0104, 0131, 0132 and 0133

## Context

The unchanged Matrix and Ny class twins both call the inherited nonvirtual
`Reader::relay` method. Its body makes a virtual call through the abstract
`Reader` slot. The two sources compile the same class contract, including an
override two inheritance edges below its declaration.

## Decision

Use tag 18 through `class_twins::encode` and `class_twins::admit`.
The opt-in `conformance::validate_class_twins` supplies the raw host
witness. This profile admits one parent per class, with at most two
edges in any chain. Reuse the existing limits for layouts, methods,
functions, arguments and frames.

Keep the static method signature even when an abstract slot has no body.
An abstract slot is virtual and names no implementation. A concrete
class requires a body for every visible slot. Abstract classes may
declare concrete methods and supply static views. Construction requires
a concrete layout. All edges preserve exact inherited fields and each
override preserves the parameter and return types of its slot.

Bind a nonvirtual call through the receiver's exact static view.
Bind a virtual call through the same static signature and choose the
implementation from the dynamic class. Give the callee a copied handle
viewed as the implementation owner. This preserves the shared allocation,
so a virtual call inside an inherited method still reaches the most
derived override admitted by the plan.

Keep whole-edition identity, authored intent, service attribution and
resource limits. Multiple inheritance remains outside this profile.
Profiles 1–17 retain their encodings and behavior.

## Acceptance

Compare the complete untouched Matrix and Ny editions against the pinned
VM, including signed results and exact console bytes. Independently
exercise an abstract-view call, transitive ancestry, a shared field update,
and nested calls subject to the existing frame budget. Verify refusal of
invalid slots and abstract construction. Replay the previous profile and
full corpus and run the repository regressions.

Native interpreter integration remains gated on the unchanged corpus in
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
