# ADR 0137: Qualify bounded binary NIL v5

- Status: Accepted for experimental host qualification
- Date: 2026-12-03
- Builds on: ADRs 0102, 0104, 0114, 0116, 0131 and 0136

## Context

The pinned Matrix corpus runs the same source-debug program from a textual
edition and from a binary NIL v5 edition. The retained Antimatter Next desktop
and server use binary v3. The versions share a header, section table and core
record encodings. Version 5 adds class and source-debug sections.

## Decision

Use host derivation tag 21 through `binary_v5::encode` and `binary_v5::admit`.
The opt-in `conformance::validate_binary_v5` produces a separate raw witness.
Use a shared v3/v5 reader for version, flags, and the exact set of section
identifiers. Require nonempty, disjoint spans that cover every payload byte.
Use a bounded cursor for each section.

The v5 decoder accepts closed functions, string constants, nominal records,
source locations and lexical binding snapshots, and the admitted subset of
scalar, record, call, branch and console instructions. Authored main intent
can appear in the serialized function annotation. Refuse type annotations,
nonempty enum, class, symbol or test tables, and generic, inline or test
functions. Check opcode and argument boundaries before decoding into the
existing validating grammar. A fixed caller-owned buffer holds the decoded
representation. Source paths and bindings are descriptive. Instruction
diagnostics use the original wire source lines.

Apply the existing effect ceiling and whole-edition checks to the validated
plan. A production envelope carries the original binary bytes and SHA-256.
Admission decodes those bytes again and matches the derived intent and effect
union to the envelope. The binary and decoded buffer each have a 64 KiB
limit. The existing execution limits apply.

The larger Antimatter Next editions exercise v3 framing under a separate
inspection limit. Executable v3, application-scale verification, and native
interpreter deployment remain future qualification work.

## Acceptance

Replay all 45 immutable corpus editions with both admission paths. Compare
the retained binary against its text sibling and the pinned VM, including
return, console bytes, source locations and lexical bindings. Exercise fresh
Matrix and Ny binaries with authored intent, a console ceiling, and decoded
string literals. Verify refusal for malformed framing, insufficient scratch,
and envelope disagreement. Run the prior-profile replay and repository
regressions. [ADR 0104](0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md)
continues to gate native execution.
