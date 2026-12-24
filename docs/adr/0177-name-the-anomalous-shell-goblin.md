# ADR 0177: Name the Anomalous shell Goblin

- Status: Proposed
- Date: 2026-12-23

## Context

Anomalous needs a shell: the interactive command language a person types at,
the slot PowerShell fills on Windows and `bash` fills on Linux. The project
standard already leans on one — every Execute repository is assembled by a
command-line script at its root — and that script has been described as "a
Matrix CLI script" since the standard was first written.

"Matrix CLI" was never a name. It said *the command-line thing, made of
Matrix*, which forced "Matrix proper" into the next paragraph whenever the
language itself had to be named. The canon template's seed does exactly that.
Worse, it described the shell as though it were a use of Matrix rather than
its own thing, which understates what the slot actually needs: a shell is
entered interactively, is read a line at a time, and answers to a person
rather than to a compiler.

A term introduced for a platform-level abstraction requires an ADR
([nomenclature](../nomenclature.md)).

## Decision

### Goblin

**Goblin** is the Anomalous shell (command language): the Matrix-inspired
language for interactive and scripted command execution, filling the slot
PowerShell fills elsewhere.

Goblin is **Matrix-inspired, not Matrix**. It takes Matrix's prose surface --
the reason a command typed in it should read as a sentence -- and is its own
language with its own frontend, because a shell's needs diverge from a
compiled language's at the first line: it is read incrementally, it is entered
by a person who will not declare a book first, and its unit of work is a
command rather than a program.

The NIL language family, with Goblin in it:

| Name | What it is |
| --- | --- |
| **Ny** | the core language (`.ny`), C-like surface |
| **Matrix** | the prose language (`.matrix`), book and paragraph metaphor |
| **Goblin** | the Anomalous shell, Matrix-inspired, the PowerShell slot |

The term is added to the [nomenclature](../nomenclature.md) table.

### What this does not rename

A Matrix book compiled and invoked as a command is **still a Matrix book**.
`execute`, `nilspanner` and `execute-pages` in the canon template are Matrix
programs, not Goblin, and this record does not reclassify them. What the
standard calls for is that a repository's *root assembly script* eventually be
Goblin; today it is a shell script and a Matrix program, because Goblin does
not exist yet.

## Two collisions this record does not settle

Both are real, both are someone else's call, and neither is guessed at here.

### 1. Canticle

The table already carries **Canticle** *(proposed)*, from
[ADR 0010](0010-canticle-secure-semantic-command-language.md): "typed,
capability-explicit Anomalous command language and its machine-equivalent
AST". That is **the same slot** Goblin is being named for, and this is a
direct overlap rather than an adjacent one.

Three readings are open:

- Goblin and Canticle are one thing under two names, and one name wins.
- Canticle is the typed, capability-explicit *target*, and Goblin is the
  surface a person types that lowers to it -- in which case Goblin is
  Canticle's syntax and Canticle is its AST, which is close to what ADR 0010
  already describes when it says "and its machine-equivalent AST".
- They are genuinely two shells, which would need a reason neither record
  currently gives.

The second reading is the most plausible and is **not** adopted here, because
ADR 0010 is the record that owns the question and amending it from this one
would be reinterpreting an existing record rather than adding to it.

### 2. The existing `exec-goblin` repository

A repository named `exec-goblin` already exists and is **not a shell**: it is
an agentic IDE and framework in Rust, last synced 2026-09-09, with its own
`VERSION` and roadmap. Naming the shell Goblin puts two unrelated projects
under one word.

That is a decision for whoever owns both, and the options are the ordinary
ones -- rename the IDE, rename the shell, or let the word cover a product
family with the shell inside it. It is recorded here only so that the
collision is noticed before either name spreads further.

## Consequences

- The shell has a name, and "Matrix" goes back to meaning the language.
- The project standard can state what it actually wants: a root assembly
  script written in the shell, rather than "a Matrix CLI script".
- Nothing in any repository is renamed by this record. Goblin has no
  implementation, no suffix and no frontend; naming a slot is not filling it.
- Two name collisions are explicit rather than latent.

## Alternatives

- **Keep "Matrix CLI".** Rejected: not a name, and it describes the shell as a
  use of Matrix, which is the mis-scoping this record exists to correct.
- **Call it Morpheus.** Considered and dropped in favour of Goblin.
- **Define Goblin as a Matrix command-line *surface*** -- a Matrix book whose
  entry paragraph is invoked as a command, with no language of its own.
  Rejected, and recorded because it was this record's first draft: it names
  something that already has a name (a Matrix program), and it leaves the
  shell slot empty while appearing to fill it.
