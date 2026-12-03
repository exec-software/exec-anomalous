# ADR 0135: Qualify bounded disjoint class inheritance

- Status: Accepted for experimental host qualification
- Date: 2026-12-02
- Builds on: ADRs 0104, 0131, 0133 and 0134

## Context

The unchanged `class-dispatch.matrix` edition defines `TaggedReader`
with two direct bases. The reader branch supplies a virtual slot and its
inherited relay. The tagged branch supplies a text field and a nonvirtual
method. The same allocation must retain both layouts and reach the
declaring owner when dispatching through either branch.

## Decision

Use tag 19 through `disjoint_classes::encode` and
`disjoint_classes::admit`. The opt-in `conformance::validate_disjoint_classes`
supplies the raw host witness. A class may have up to two direct parents.
Each parent branch is a single-parent chain, with at most two edges from
the original class to a root. Keep the existing layout, method and frame
bounds.

Require disjoint ancestor identities and exact flattened inherited fields.
Refuse a repeated inherited field or visible method name across the
branches, including when the child declares that method. Base order may
affect traversal but cannot select a different field or method. Validate
an override against the unique inherited signature. Keep abstract slot
completeness and whole-edition authority checks.

Both static views refer to the same dynamic allocation. Field access
requires a field in the current view with the type declared by the
allocation. An upcast may follow either branch from a common descendant.
A method body receives a copied view for its declaring owner. The existing
executor uses the same method, field and frame contracts for both branches.

## Acceptance

Compare the untouched Matrix edition against the pinned VM. Independently
mutate through both base views and check the shared state, virtual override,
nonvirtual owner and inaccessible fields. Refuse overlapping ancestry,
nested joins and ambiguous members during validation. Replay the earlier
profile and full corpus, then run the repository regressions.

The interpreter remains in host qualification under
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
