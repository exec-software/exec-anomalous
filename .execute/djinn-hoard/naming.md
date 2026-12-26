# The naming scheme

**One scheme, enforced.** `djinn inspect` fails a project whose repository
name does not conform, and the dashboard reports every non-conforming
repository in the estate.

```
exec-<project>[-<area>[-<subsystem>]]
```

- **`exec`** — the fixed prefix. Every Execute repository carries it.
- **`<project>`** — the product. `anomalous`, `nil`, `antimatter`, `liz`,
  `djinn`.
- **`<area>`** — the division within the product. Cascades.
- **`<subsystem>`** — the unit within the area. Cascades further.

Each segment is lowercase, ASCII, and uses `-` as the only separator. A
segment is one word; a multi-word segment is a sign the cascade is missing a
level.

## It cascades

That is the whole point. Depth is meaningful, not decorative:

```
exec-nil-framework-web-runtime
│    │   │         │   └── subsystem:  the runtime
│    │   │         └────── area:       web
│    │   └──────────────── project:    framework  (of NIL)
│    └──────────────────── product:    nil
└───────────────────────── prefix
```

A name tells you where a thing sits without opening it, and a sorted list of
repositories *is* the tree.

## Well formed

```
exec-djinn                        the tool
exec-djinn-map                    the root repo a project is cloned from
exec-nil-framework-web-runtime
exec-anomalous-vessel-testbed
exec-antimatter-staging
```

## Not well formed

| Name | Why |
| --- | --- |
| `exec-webthing` | no project segment; `webthing` is an area pretending to be a product |
| `exec-nil-framework-webruntime` | compound segment — should cascade to `-web-runtime` |
| `exec-NIL-framework` | not lowercase |
| `exec_nil_framework` | wrong separator |
| `nil-framework` | missing prefix |
| `exec-liz-untracked-backup` | `untracked-backup` is a state, not a subsystem — this is a working copy, not a repository |

## The open tension with Anomalous

`exec-anomalous` fixed its own scheme in its ADR 0172:

```
exec-anomalous-<category>-<name>
```

where *category* is a **closed set** — `vessels` (OS services), `applications`
(support apps), `grimoire` (libraries), `canon` (authoritative declared forms).

The cascading scheme generalises this: *area* occupies the same slot as
*category*, and *subsystem* is *name*. So Anomalous repositories are already
conforming. What is **not** settled is whether the area vocabulary is closed
across the whole estate the way Anomalous's categories are closed within
Anomalous.

Both readings have a real cost. A closed vocabulary makes the estate
navigable and makes the check meaningful; an open one lets a new product name
its own divisions without an ADR per division. **This is ADR 0003 and it is
open.** Until it closes, the check validates *shape* — prefix, segment count,
character set, cascade depth — and warns rather than fails on an unregistered
area.

## Working copies are not repositories

Fifteen `exec-nil-framework-*` directories sit on the Desktop unversioned.
They are working copies. A working copy does not get to claim a name: it
becomes a submodule under its parent, or it is in the void. Djinn's census
reports a directory that looks like a repository and is not.

## Registered products

`standards/profiles/naming.nildata` holds the registry — products, their
areas, and the subsystems seen so far. It is data, not prose, because the
check reads it. Adding a product is a pull request against that file.
