# ADR 0386 — A version is only a number

- Status: Accepted; supersedes the candidate clause of [ADR 0174](0174-adopt-the-rolling-version-scheme.md)
- Date: 2026-12-30
- Supersedes: the `vN-rc.M` form of [ADR 0174](0174-adopt-the-rolling-version-scheme.md)

## Context

[ADR 0174](0174-adopt-the-rolling-version-scheme.md) replaced semantic versions
with one rolling whole number, which was right, and kept a candidate form
alongside it:

```text
vN              a qualified release           v1, v5, v66
vN-rc.M         a candidate for that release  v67-rc.1
```

That second line has cost more than it bought. Acting on it, I told two pull
requests that advancing a submodule pin required cutting a new release
candidate in the unit's own repository — advice that was wrong twice over, and
is recorded here because the clause invited exactly that reading.

## What the scheme is actually for

A unit's version is one rolling whole number. **Anomalous carries its own
rolling number, and that number is made of its unit pins** — Anomalous v100 is
beholdd v6, and hag v4, and the rest. So the version answers the questions that
matter during development and after release with no arithmetic:

- what does v6 of beholdd contain?
- which Anomalous versions carried it?
- roll that unit back, and roll the number.

Updating a unit is: **increment the unit, increment Anomalous.** That is the
whole operation, and it is why Djinn exists rather than something off the shelf.
A candidate form adds a second kind of state to a scheme whose entire value is
having only one.

## Decision

```text
vN              the version        v1, v2, v5, v66, v100, v10000
```

- **There is no `vN-rc.M`.** A unit is at a number, or it has rolled to the
  next one. There is no state between.
- **A pin move is a change like any other addition.** It is not a special
  release event: it increments the unit it moves, and Anomalous with it.
- **Always the latest pins.** The system is rolling and under active
  development everywhere, so a pin that is not current is a pin that is behind,
  not a pin that is stable.
- `N` only ever increases. No major, minor or patch; no semantic versions.
  [ADR 0174](0174-adopt-the-rolling-version-scheme.md)'s decision stands in
  every respect but the candidate line.

### A version label is not a git tag

Worth stating because getting it wrong is what produced the bad advice. The
release string in `tools/source_units.py` is checked against **the unit's own
declaration** — its version file and its `djinn.<name>.nildata` `version is`
field — by `audit.snapshot`, which raises "unexpected package identity or
version" when they disagree. **That check never consults a tag**, so a pin
check cannot be satisfied or broken by one.

Tags are not thereby irrelevant, and an earlier draft of this record overstated
that. The starter kit holds the separate discipline that a `VERSION` file
disagreeing with its tag is a defect, and that a published tag is superseded
rather than moved. Both hold at once, and they answer different questions:

| question | answered by |
| --- | --- |
| does the parent pin what the unit declares? | `audit.snapshot`, against the unit's files |
| is the declared number a qualified release? | the unit's own tag, under the starter kit |

What was wrong was reading the second as the first — concluding from a tag
pointing at an older commit than the pin that the pin record was incomplete.
Under a rolling scheme with always-latest pins, a parent pinning ahead of a
unit's last qualified tag is the normal state, not a defect.

## The state this leaves, measured

| | file | scheme | units |
|---|---|---|---|
| Anomalous root | `VERSION` | `v1` | 1 |
| starter-kit units | `VERSION` | `v4`, `v6` | 2 — `grimoire/hag`, `vessels/beholdd` |
| everything else | `version` | `v1-rc.N` | 54 |

So the starter kit already carries this decision, and the units that predate it
do not. Two differences, not one: the scheme **and** the filename.

**The migration is deliberately not part of this record.** Relabelling 54 units
means editing each unit's own repository — its version file and its djinn
manifest — in lockstep with `tools/source_units.py`, because
`audit.snapshot` compares them. Doing that needs a decision about what each
existing label becomes, which is not derivable from this one: `v1-rc.13` could
reasonably roll to v13, having been thirteen states, or to v2, having been one
release and a change. That choice belongs in its own record with its own
migration, so that this one can be true immediately and nothing is relabelled
on a guess.

Until then, a unit still declaring `v1-rc.N` is **consistent and correct** so
long as its own files say the same thing. Nothing is broken by the old labels;
they are simply the old labels.

## Consequences

- No new unit and no new release ever carries `-rc`.
- Anyone reading [ADR 0174](0174-adopt-the-rolling-version-scheme.md) alone
  will find the candidate form, so its decision block now points here.
- A validator that accepts `-rc.` and digits, as 0174's consequences mention,
  may keep accepting them while the 54 remain, and should stop once they are
  migrated.
