# ADR 0136: Qualify bounded choice record fields

- Status: Accepted for experimental host qualification
- Date: 2026-12-02
- Builds on: ADRs 0104, 0113, 0131 and 0132

## Context

The pinned compiler stores `Result<Item,text>` and `Option<i64>` values in
records in `stdlib-choice-in-record.matrix`. The unchanged edition builds,
matches and extracts typed payloads. It uses exact text equality to select
the lookup result. Antimatter Next also stores an optional command record
and a text result in its application state.

## Decision

Use tag 20 through `choice_records::encode` and `choice_records::admit`.
The opt-in `conformance::validate_choice_records` provides the separate
raw host witness. Admit the standard-library `Option` and `Result`
schemas over the closed payload set of `i64`, text and an exact nominal
record. Match the compiler's schema, declaration, operand and field
spellings to the same canonical identity. Keep the standard variant names
and arities. Nested choice payloads remain outside this profile.

A choice stored in a record retains its variant and exact payload. Record
payloads share the existing record allocation. Text payloads retain an
edition borrow or a handle into the computed-text arena. Replacing a field
preserves any previously fetched choice. A typed extraction requires the
resident payload to match its admitted type and layout. Reading an unset
choice field returns `record_uninitialized`. An explicitly stored
`Option.None` remains a valid unit variant.

Use decoded byte equality for two text operands of `CMP_EQ`. Literal text
uses the existing escape rules and computed text compares its stored bytes.
The result is integer zero or one, as in the pinned VM. Keep the existing
edition, validation, execution, storage and effect bounds.

## Acceptance

Compare the full retained Matrix edition against the pinned VM and replay
the complete unchanged corpus. Verify aliases, field replacement, copied
absence, typed extraction and equality using an independent edition.
Exercise actual compiler output with authored intent and a console ceiling.
Run the prior-profile replay and repository regressions.

The interpreter remains in host qualification under
[ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
