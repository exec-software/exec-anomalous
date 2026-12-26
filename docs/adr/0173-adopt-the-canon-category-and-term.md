# ADR 0173: Adopt the canon category and the canon term

- Status: Accepted
- Date: 2026-12-23

[ADR 0184](0184-one-root-and-tagged-files.md) governs native naming.
The earlier suffix convention in the context below is historical. Canon remains the declared form.

## Context

Anomalous addresses a stored thing by what it is, not by its suffix.
[ADR 0061](0061-select-re-extension-and-path-policy.md) already states the
negative half of this: `.re` is "a naming convention, never proof of content,
validity, trust, or executable authority", and admission must validate the
actual format and the requested execution personality. The
[filesystem direction](../../specs/system/filesystem.md) says the same of
identity — a guessed identifier or a known content hash grants nothing.

What was missing is the positive half: a noun for *the validated nature
itself*. **rite** was not available for it, because a rite is a discoverable,
versioned operation schema — the schema of an *operation*, not of a stored
thing. So operation-schemas had a term and data-schemas did not, and anything
describing a declared form had to borrow the word "schema" from outside the
vocabulary.

The need became blocking while standardising how Execute projects are laid
out. That work produces repositories whose content *is* a declared form —
standards, templates, the rules a project conforms to — and the naming scheme
in [ADR 0172](0172-adopt-the-gigarepo-layout-and-the-grimoire-term.md) has a
slot for a category that nothing named.

A term introduced for a platform-level abstraction requires an ADR
([nomenclature](../nomenclature.md)).

## Decision

### Canon

**Canon** is the Anomalous term for a thing's authoritative declared form: what
a thing *is*, which admission validates, as opposed to the suffix or the name
it happens to carry. A suffix is a convention; a hash identifies bytes; a canon
is the declared form those bytes are checked against.

The term is recorded in [nomenclature](../nomenclature.md).

It does not replace **rite**. A rite is the versioned schema of an operation; a
canon is the declared form of a stored thing. A vessel performs rites; an
object has a canon.

### The canon category

`canon` joins the categories in ADR 0172:

| Category | Meaning | Submodule path |
| --- | --- | --- |
| `canon` | Authoritative declared forms: standards, templates, the rules projects conform to | `canon/<name>` |

### First repository

**`exec-anomalous-canon-template`** — the template every Execute project is
created from or converted to. Private until audited and a release candidate,
MIT-licensed, and versioned under
[ADR 0174](0174-adopt-the-rolling-version-scheme.md).

It carries the company standard inside the repository rather than in a central
place a clone leaves behind: identity, roster, licensing, decision records, how
experiments are built, versioning, and the repository scheme, all under
`.execute/pages/`. It also carries the runtime that builds a project —
`.execute/` with the `execute` CLI — and `code/` for the project's own source.

## Alternatives

- **aspect** — the declared nature of a stored object. The stronger word for a
  per-object kind tag, and weaker as the name of a category of repositories.
  Not retired: if a per-object tag later needs its own term distinct from the
  form it is checked against, `aspect` is the candidate and needs its own
  record.
- **rubric** — liturgically the rule governing how a rite is performed, which
  reads precisely for a standards document and oddly for an arbitrary file's
  kind.
- **arcanum** — a defined, numbered archetype. Evocative and on-theme, but
  obscure, and awkward in plural and possessive forms in code.
- **Reusing "schema"** — it is the familiar computing term, and nomenclature
  requires the familiar term in parentheses on first external use anyway. It
  was rejected because `rite` already absorbs "schema" for operations, leaving
  the bare word ambiguous about which kind is meant.

## Consequences

- Repositories holding standards and templates have a category, so they stop
  being filed under a category that does not describe them.
- "Schema" in external-facing prose should be read as the familiar term for a
  canon, and documentation introducing `canon` gives that gloss on first use.
- The term covers a declared form, not a validator. Nothing here implements
  admission, and naming a canon still proves nothing about the bytes — that
  remains ADR 0061's point.
- Whether a per-object kind tag wants its own term is left open, deliberately.
