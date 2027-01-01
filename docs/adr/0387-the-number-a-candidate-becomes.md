# ADR 0387 — The number a candidate becomes

- Status: Accepted
- Date: 2026-12-30
- Follows: [ADR 0386](0386-a-version-is-only-a-number.md)

## Context

[ADR 0386](0386-a-version-is-only-a-number.md) dropped the `vN-rc.M` candidate
form and deliberately left the 54 units still carrying one alone, because the
number each becomes is not derivable from dropping the form. `v1-rc.13` could
be read as thirteen states, or as one release and some changes, and 54
repositories is too many to relabel on a reading.

## Decision

**The first version, plus the revisions counted since it.**

```text
v1-rc.13   ->  v14      one version, and thirteen revisions
v1-rc.8    ->  v9
v1-rc.1    ->  v2
v4         ->  v4       already a whole number; rolls to itself
```

Each candidate was a state the unit actually reached, so each one counts. That
is what brings every unit back to a single synced baseline rather than to a
number that happens to be low.

A unit already on a whole number maps to itself. That is what makes the rule
safe to ask of every unit rather than a hand-picked subset, and it is what
stops a second pass from renumbering a unit that has already rolled.

## Tracked, not written down

Keeping this as a table in a document would make it a fact about one afternoon.
It is instead derived in [`tools/source_units.py`](../../tools/source_units.py):

- `rolls_to(name)` applies the rule to a unit's declared release.
- `RENUMBERING` is every mountable unit mapped to what it is tracked as
  becoming, for Djinn to report against.

Derived rather than listed on purpose. That file's own header records what
hand-maintained tables keyed on these names have already cost: a unit sat in
the pins and in `.gitmodules` while being absent from the releases, and the
documented way to mount it failed the source audit. A written-out mapping of 54
names is that same shape of table, and it would be wrong the first time a unit
rolled.

Djinn carries its own version under this same scheme, so the tooling that
reports on the units is itself one of the things being tracked.

## What this does not do

- **It does not relabel anything.** A unit declaring `v1-rc.N` stays correct
  while its own files agree, which they do. Rolling a unit means editing its
  own repository — version file and djinn manifest — in lockstep with this
  repository's inventory, because `audit.snapshot` compares them. Each unit
  rolls when it next has reason to.
- **It does not move a tag.** The starter kit's rule that a published tag is
  superseded rather than moved is untouched; this names the next number, not a
  rewrite of previous ones.
- **It does not change Anomalous's own `VERSION`.** That is composed of its
  unit pins, so it rolls when the pins it names do.

## Consequences

The highest number at integration is `v15` (`tools/windows-x64`, from
`v1-rc.14`), and 42 of the 54 are `v1-rc.1` becoming `v2`. So the baseline after a full roll
is close to flat, with the few units that have genuinely moved standing out —
which is the state worth being able to see at a glance.

Four tests pin the rule, including that rolling never lowers a unit and never
leaves it where it was: the two ways a mapping of this shape goes wrong are
counting the revisions instead of adding them, and forgetting the first
version. Both controls fail 55 of the inventory's entries when introduced.
