# The workflow — from clone to managed project

One sequence, start to finish. This is the thing that stops being explained.

## Inspired by microservices

The whole layout follows one idea: **a large project is built out of
individually managed units that together make the whole.** We exploit Git to do
it. A unit is a repository. `source/` is where units are cloned on demand.
The managed pipeline is what lets a tree of independently versioned units build
as one thing.

This is the microservice insight pointed at *source layout* rather than at
running services — inspired by it, not a copy of it. The consequence that
matters: **a unit must be buildable alone.** If it only builds inside the
parent tree, it is not a unit.

## The sequence

### 1. Clone `execute`

```sh
git clone https://github.com/exec-software/execute exec-<project>-<area>
cd exec-<project>-<area>
```

The clone **becomes** the project. It already carries the license, the
notices, the corp documentation, the prompts and the baseline ignore rules, so
it is a conforming Execute repository before a line is written.

### 2. Run the one script

```sh
./setup.sh
```

`setup.sh` is the only thing a fresh clone runs, and it does this in order:

1. **Creates `.execute/`** and its areas. Directories are made in shell,
   because a natively built NIL tool cannot create one.
2. **Clones `exec-djinn` into `.execute/source/`**, along with any other source
   the project needs. Source only — never a binary.
3. **Builds into `.execute/void/`.** All build output, per build type.
4. **Installs the final build of each tool into `.execute/runtime/`.** A build
   that passed its gates. This is what actually runs.
5. **Hands off.** When the tool is built, setup stops and tells you to continue
   in **Djinn, at the root of `.execute/`**.

Setup's job ends there on purpose. It is shell, it is the bootstrap, and the
moment a real tool exists the real tool takes over. Shell that keeps going
after its replacement is ready is shell that acquires a second implementation
of everything.

**If a step cannot be completed, setup reports a partial bootstrap, names the
missing step, and exits non-zero.** It never prints "ready" and then points at
a tool that does not exist — that specific failure happened in the prior
template and cost a session.

### 3. Continue in Djinn

```sh
.execute/djinn
```

From here Djinn owns the project.

## The new managed project wizard

The first thing Djinn does on a fresh project. It:

1. **Collects what it needs** — product, area, subsystem, licensing, public or
   private, which languages, which areas the project actually wants. Not every
   project needs every area; every project gets the corp standard.
2. **Validates the name** against `exec-<project>-<area>-<subsystem>` before
   anything is created, because a repository is renamed at a cost and a
   directory is not.
3. **Installs the hoard** — standards, templates, canon schemas, baseline
   ignores — from `djinn/hoard/` into the project.
4. **Runs the graphs.** Builds the project graph, and generates the code graphs
   with **SpannerCG**.
5. **Writes `canon/project.nildata`** — the declared form, which every later
   check reads.
6. **Creates the repository.** **Private by default.** Public is a choice made
   explicitly, never a default and never a fallback.

The default matters: a repository that is public by accident cannot be made
private again in any meaningful sense. Private-by-default costs one flag;
the other way costs a disclosure.

## SpannerCG — the code graph

The graph is not ours to invent. Antimatter's code graph already writes
`enigma.records.v1` under scope `antimatter.codegraph.v1`, and SpannerCG writes
**that** format or it becomes a second source of truth.

What that buys, and why it is worth the constraint: the store is **shared**.
Antimatter's own scanner writes TypeScript records into the same store. So a
walk that never visits a `.ts` file must not treat those records as orphans —
deleting on absence alone would wipe another writer's records on the first sync
of a shared store. A record is removed only when it says it came from this
extractor. **Absence is not evidence; a language we extract is.**

Because anything that walks a tree needs `dir.*`, and `dir.*` has no native
lowering, **SpannerCG ships as a VM bundle.** A natively built graph tool could
not census anything. That is measured, not preferred.

## Then: the CI dashboard

Djinn is the workhorse from that point on — the one place a project is built,
checked, scanned, documented and released, across every managed project in the
estate.

**Two surfaces over one core:**

| Who | Surface | Why |
| --- | --- | --- |
| **Agents** | the CLI | CI has no other option, and a surface that cannot be scripted cannot be audited |
| **The owner** | the GUI | a dashboard across the whole estate, built on NIL's native UI kits |

They are faces of the same core. A capability that exists in only one of them
is a defect, not a roadmap item — the GUI must never become the only way to do
something, or CI cannot do it, and the CLI must never be the only way, or the
estate cannot be seen at a glance.
