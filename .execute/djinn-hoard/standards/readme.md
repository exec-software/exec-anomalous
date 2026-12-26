# Standards

The coding standard for every language Execute uses, in one folder, travelling
inside every managed project. This exists so that going to any project and
keeping the general rules current is one place, not a conversation.

## The rule

> **If a language is in use and has no document in `standards/languages/`,
> write one.**

Not "consider writing one". `djinn inspect` fails a project that uses a
language with no profile. A stub that records the three decisions you actually
made beats no document, and a stub is honest about being a stub.

## What a language document contains

Each is a prose standard with a machine profile beside it:

- `standards/languages/<lang>.md` — the standard, for a human or an agent to
  read. Says what the rules are **and why**, because a rule without a reason
  gets argued with on every project.
- `standards/profiles/<lang>.nildata` — the same rules as data, for
  `djinn format` and `djinn inspect` to apply.

The prose is the authority. The profile is a mechanisation of it, and where
they disagree the prose is right and the profile is a bug.

## The NIL official profiles

The three NIL languages are the ones we own, so their standards are **ours to
set rather than to adopt**:

| Language | Document | Profile |
| --- | --- | --- |
| **Ny** | `languages/ny.md` | `profiles/ny.nildata` |
| **Matrix** | `languages/matrix.md` | `profiles/matrix.nildata` |
| **Goblin** | `languages/goblin.md` | `profiles/goblin.nildata` |

These three are derived from the annotated exhaustive source files in
`analysis/`. That is the deliberate method: write every feature and every abuse
of the language into one file, have the owner mark it up by hand, and read the
standard out of what the markup says. A standard invented in the abstract
describes code nobody writes.

**Until `analysis/` is annotated, the three NIL profiles are drafts.** They say
so at the top of each file.

## Everything else

For languages we did not design, the standard is a **named base plus our
deltas**, never a from-scratch invention. We use a modified K&R for C, and the
same shape of document covers the rest:

| Language | Base | Document | Profile |
| --- | --- | --- | --- |
| C | K&R, modified | `languages/c.md` | `profiles/c.nildata` |
| C++ | K&R, modified | `languages/cpp.md` | `profiles/cpp.nildata` |
| Rust | `rustfmt` default, modified | `languages/rust.md` | `profiles/rust.nildata` |
| C# | Microsoft, modified | `languages/csharp.md` | `profiles/csharp.nildata` |
| Python | PEP 8, modified | `languages/python.md` | `profiles/python.nildata` |
| TypeScript / JavaScript | TypeScript style guide, modified | `languages/typescript.md` | `profiles/typescript.nildata` |
| PHP | PSR-12, modified | `languages/php.md` | `profiles/php.nildata` |
| HTML | HTML5 / W3C, modified | `languages/html.md` | `profiles/html.nildata` |
| NILHTML | estate templating (NIL-0037) | `languages/nyhtml.md` | `profiles/nyhtml.nildata` |
| Shell | POSIX + ShellCheck | `languages/shell.md` | `profiles/shell.nildata` |
| nildata | NIL-0017 | `languages/nildata.md` | `profiles/nildata.nildata` |
| nilmarkup | NIL-0037 | `languages/nilmarkup.md` | `profiles/nilmarkup.nildata` |

Stating the base matters: it means a reader already knows 95% of the standard,
and our document is only the part that is ours.

## Global profiles

Rules that are not about one language:

| Profile | Enforces |
| --- | --- |
| `profiles/copyright.nildata` | the Execute copyright, in every source file |
| `profiles/naming.nildata` | `exec-<project>-<area>-<subsystem>` |

## Inherited, not invented

A project does not start a competing convention. If the standard is wrong,
**change the standard here and let it propagate** — the alternative is a per
project dialect, which is the thing this folder exists to end.

`djinn inspect` verifies that a project's `standards/` matches upstream and
reports drift. A project may not silently carry a modified copy.
