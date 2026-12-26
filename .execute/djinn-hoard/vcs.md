# Version control — Git now, Forge later, one frontend

**Forge is the official version control of Execute and Anomalous.** It does not
exist yet. Git is what we use today. Djinn is built so that this is a fact
about a backend and not a fact about the tool.

## The rule

> Every Djinn command that touches version control goes through the VCS
> abstraction. **No command shells out to `git` directly.** Not once, not as a
> shortcut, not in a script that "will be replaced later".

A single direct `git` call is how a tool acquires a permanent dependency on
Git. The migration we are explicitly planning for becomes impossible one
shortcut at a time.

## One frontend, two backends

```
            djinn vcs <verb>
                   │
         ┌─────────┴─────────┐
      git backend        forge backend
     (today, complete)   (planned, absent)
```

The frontend is the surface a user and a script see, and it does not change
when the backend does. `djinn vcs status` means the same thing whichever
backend answers it, or it fails saying the backend cannot answer it — it never
quietly answers a different question.

## The verb set

Deliberately small. A verb earns its place by being something Djinn's own
pipeline needs, not by existing in Git:

| Verb | Means |
| --- | --- |
| `identify` | which backend owns this tree, and at what revision |
| `status` | what has changed, as structured records |
| `stage` / `commit` | record a change |
| `publish` | push to the unit's home |
| `fetch` / `sync` | bring a unit up to date |
| `unit add` / `unit list` | the submodule-shaped operations the void needs |
| `review open` | open the pull request / review that the standing rule requires |
| `history` | the record of a path, as structured records |

Anything a backend cannot do is **refused by name**, with the backend named.
It is never emulated: a Forge operation faked on top of Git would produce a
tree that neither system can read.

## Structured results, not text

A backend returns records, not the backend's own console output. `status`
returns a list of `{path, state, staged}` — not porcelain text for the caller
to re-parse. Parsing another tool's human output is how a pipeline breaks on a
locale change.

This also means the two backends are **differentially testable**: the same
tree, the same verb, two backends, one expected set of records. That test is
the only thing that will make the eventual migration trustworthy, so the
harness is built before the second backend is.

## The migration, planned now

A Git→Forge migration is expected, so the design carries its requirements from
the start:

1. **Dual-backend period.** Both backends are live at once. A unit declares
   its backend in `canon/`, so the estate can migrate unit by unit rather than
   all at once.
2. **Identity must survive.** A commit's identity, authorship, time and
   parentage must map across. Where Forge cannot represent something Git
   recorded, the mapping is **recorded as a loss**, not silently dropped.
3. **The audit trail is the proof.** Every migration step writes to
   `.djinn/audits/`, so a migrated unit can be checked against its Git history
   after the fact.
4. **Reversible until qualified.** A migrated unit keeps its Git home until
   the Forge copy passes the differential test. Nothing is fully retired.

## Today's honest state

- The git backend is **the only one**, and it is what every command uses.
- The forge backend is **absent** — not stubbed, not partial. `djinn vcs`
  with a Forge tree reports that the backend does not exist.
- Forge itself: not on `PATH`, no checkout found on this machine. It was
  expected to be here. Until there is something to build against, the
  abstraction is a contract with one implementation, which is the correct
  state and should not be dressed up as two.
