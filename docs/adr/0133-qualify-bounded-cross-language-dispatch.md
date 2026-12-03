# ADR 0133: Qualify bounded cross-language dispatch

- Status: Accepted for experimental host qualification
- Date: 2026-12-02
- Builds on: ADRs 0104, 0116, 0131 and 0132

## Context

The pinned `cross-language.matrix` edition links Matrix and Ny in one NIL
program. Matrix defines `Sampler`. Ny defines `OffsetSampler` and overrides
its virtual method. The compiler flattens inherited fields and emits an
explicit upcast before the call through the base view.

## Decision

Use tag 17 through `cross_language::encode` and `cross_language::admit`.
The host-only `conformance::validate_cross_language` returns the separate
raw witness. Admit concrete classes with at most one direct base and one
ancestry edge in a chain. Reuse the existing bounds of 64 record layouts,
64 functions and eight arguments including the receiver. The method table
admits at most 64 declarations.

Bind each class to its exact record layout. A derived layout must include
the inherited fields with their declared names and exact types. Inherited
field order may differ. Each declared virtual method binds a unique function
named by its declaring class and method. The function signature must match
the metadata exactly, and overrides preserve the parameter and return types
apart from the declaring receiver. The method implementation is reached
through the checked dispatch operation. Abstract classes, nonvirtual methods
and wider ancestry remain outside this profile.

`CLASS_UPCAST` narrows the static view of a copied handle. Both aliases share
the allocation and its dynamic class. Field access checks the declared view
and finds the matching field in the allocation. `CALL_METHOD` binds the slot
through the static view and selects the implementation from the dynamic
class. The callee receives a copy of the handle viewed as the implementation
owner. It enters through the existing checked call frames and resource caps.

Whole-edition intent, identity and authority checks include every parsed
method. The new operations grant no services. Profiles 1–16 retain their
formats and semantics.

## Acceptance

Compare the exact retained edition against the pinned VM. Independently
check a base-view field mutation shared by its derived alias and an override
whose result differs from a direct base-object call. Verify refusal for
invalid metadata, field access, casts and receiver shapes. Replay the
unchanged corpus and the previous profile, and run repository regressions.

Native interpreter integration remains gated on the unchanged corpus in
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
