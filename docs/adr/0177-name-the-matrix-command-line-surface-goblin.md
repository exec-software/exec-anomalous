# ADR 0177: Name the Matrix command-line surface Goblin

- Status: Proposed
- Date: 2026-12-23

## Context

Execute's project standard puts a command-line script at the root of every
repository: the thing a clone runs to assemble itself, fetch its toolchain and
install into `.execute/`. That script is written in Matrix, and so are the
tools under `.execute/toolchain/` — `execute`, `nilspanner`, `execute-pages` —
each of which is a Matrix book whose entry paragraph is a command.

Those are not the same thing as Matrix. Matrix is a language: a syntax, a type
system, a compiler, native and VM routes. What the project standard describes
is a *use* of Matrix — a script invoked as a command, with argv, an exit code,
stdout and stderr — and that use has needs the language as a whole does not
have, starting with the Linux interpreter route that made testing it possible
at all.

Calling it "the Matrix CLI" made every sentence about it ambiguous. "The Matrix
CLI script" and "Matrix proper" appear in the same paragraph of the canon
template's seed, which is the symptom. A use of a language that has its own
toolchain, its own artifact route and its own tests deserves its own name.

A term introduced for a platform-level abstraction requires an ADR
([nomenclature](../nomenclature.md)).

## Decision

### Goblin

**Goblin** is the Anomalous term for the Matrix command-line surface (CLI
scripting): a Matrix book whose entry paragraph is invoked as a command,
receiving arguments and answering an exit code.

A Goblin script *is* Matrix — it is the same language, compiled by the same
compiler, and nothing about the syntax changes. Goblin names the surface, not
a dialect:

- a Matrix book with a `main` paragraph, run as a command, is a Goblin script;
- a Matrix book compiled into a library or a vessel is not;
- `.matrix` remains the suffix, because a suffix is a convention and not proof
  of what a thing is ([ADR 0061](0061-select-re-extension-and-path-policy.md),
  [ADR 0173](0173-adopt-the-canon-category-and-term.md)). What makes something
  a Goblin script is how it is entered, not what it is called.

The term is added to the [nomenclature](../nomenclature.md) table.

## The overlap this record does not settle

The table already carries **Canticle** *(proposed)*, recorded in
[ADR 0010](0010-canticle-secure-semantic-command-language.md): "Typed,
capability-explicit Anomalous command language and its machine-equivalent
AST". That is adjacent to Goblin and is not the same thing, but the boundary
between them is not obvious and this record does not draw it:

- **Canticle** is a command *language* — its own syntax and AST, native to
  Anomalous, with capabilities explicit in the language.
- **Goblin** is Matrix *used as* a command — an existing language, an existing
  compiler, invoked at a command line.

Two readings are possible and they lead to different places. Either they are
genuinely distinct, in which case Anomalous ends up with two command surfaces
and a reason has to exist for each; or Canticle is what Goblin should grow
into, in which case Goblin is the Matrix-shaped step toward it and Canticle
should say so. **This is the open question**, and it belongs to ADR 0010. Nothing in the project standard depends on the answer: a root script
is a Goblin script either way.

## Consequences

- Prose about project assembly has one word for the thing it is describing,
  and "Matrix" goes back to meaning the language.
- A Goblin script's requirements become stateable as that thing's
  requirements. The first of them is already known and already measured: a
  Goblin script that walks a project tree **cannot be built natively**,
  because the native backend does not lower the `dir.*` intrinsic family at
  all, so it ships as a VM artifact. That was discovered while building
  `nilspanner` and had no name to be a property of.
- Nothing is renamed on disk. The suffix, the books, the paragraph syntax and
  the compiler are untouched; this names a surface that already existed.
- The Canticle boundary is now an explicit open question rather than an
  unnoticed collision.

## Alternatives

- **Keep calling it "the Matrix CLI".** Rejected: it is the ambiguity this
  record exists to remove, and it reads as a product rather than a surface.
- **Fold it into Canticle now.** Rejected as premature. Canticle is itself
  proposed, has no implementation, and describes a different language; naming
  a Matrix surface after it would commit to an equivalence nobody has argued
  for.
- **Make Goblin a dialect of Matrix**, with its own suffix and its own
  compiler mode. Rejected: there is no syntactic difference to carry, and a
  second suffix would be exactly the "suffix as proof of content" that
  ADR 0061 refuses.
