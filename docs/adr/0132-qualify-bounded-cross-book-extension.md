# ADR 0132: Qualify bounded cross-book extension

- Status: Accepted for experimental host qualification
- Date: 2026-12-02
- Builds on: ADRs 0104, 0116, 0119 and 0131

## Context

The pinned compiler emits a nominal record layout and an empty concrete class
marker for the Matrix `surface` in `cross-book-extension.matrix`. Its
extensions compile to static calls scoped to that nominal identity. The
complete edition stores and reads a `String` field and prints two boolean
results through the existing builtin console call.

## Decision

Use tag 16 with `cross_book::encode` and `cross_book::admit`. The opt-in
`conformance::validate_cross_book` provides the separate raw host witness.
Production admission still requires authored main intent, exact edition
identity and an explicit service ceiling.

Accept the compiler's exact field spelling `String` as a typed text field.
Records store an immutable edition borrow or a handle into the existing
computed-text arena. Copied record handles share updates and a previously
fetched text value stays valid after a field replacement. Reading an unset
text field returns `record_uninitialized`. For a plain record the pinned VM
produces integer zero in this case, so the host profile records an explicit
policy contrast and preserves the declared field type.

Require each `class <name> 0` marker to name an existing, unique nominal
record layout and end with an empty class body. The class marker adds no
operation or runtime allocation. Abstract classes, inheritance, method
tables and dynamic dispatch remain outside this profile.

Print a typed boolean as `0` or `1` through the builtin console call.
Keep the same acknowledged request, authority and output accounting. Raw
console opcodes and intrinsic interop retain their existing type checks.
Profiles 1–15 retain their encoding and semantics.

## Acceptance

Compare the unchanged cross-book edition and every matched retained corpus
entry against the actual pinned VM. Match the complete signed return value,
console bytes and metadata. Verify production intent and ceiling separately,
including positive authored editions and a typed unset-field refusal.
Run the existing repository regressions.

This profile advances the host corpus gate in
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
Native interpreter integration follows the full corpus qualification.
