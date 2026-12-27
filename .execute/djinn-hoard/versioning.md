# The versioning scheme

Written down once, so it stops being explained. Inherited from the canon
template, where it was settled as the Execute rolling scheme.

## One whole number per unit

```
v1          a qualified release
v1-rc.1     a release candidate
v2          the next qualified release
```

**Not semver.** There is no minor and no patch. A unit is at `v1`, then at
`v2`. The number advances **per qualified release** — per release that met its
gates — and for no other reason.

## Why not semver

Semver encodes a compatibility promise in the number. Across a rolling
release where every unit is built together and tested against every other, that
promise is made by the build, not by a human choosing between `1.4.2` and
`1.5.0`. The minor and patch fields were, in practice, noise: they recorded how
a change *felt* to whoever bumped them.

One number also makes the estate legible. "Antimatter is at v66" is a fact.
"Antimatter is at 12.4.1-rc.3+build.77" is an archaeology project.

## `-rc.N` is a claim about gates

`v1` is a claim that an artifact is **qualified**. If the gates are not met,
the unit is at `v1-rc.N` and the open gates are listed in its roadmap, by name,
with what closes each one.

A release candidate that has been a candidate for a long time is not a
problem — it is an honest report. A `v1` whose gates were never met is a lie
the next agent will believe.

## Every unit carries one

A unit without a version does not build. `VERSION` at the unit root, one line,
no leading `v` omitted, no trailing newline games:

```
v1-rc.1
```

`djinn inspect` fails on a missing, malformed or duplicated `VERSION`. A
project that contains units — a toolchain, a set of grimoires — carries one per
unit, because each is versioned on its own. That is what makes a unit a unit.

## What Djinn does with it

- stamps it into every artifact it builds;
- records it in the audit log beside every gate result, so a result can be
  attributed to an exact version;
- refuses to publish an artifact whose source version did not advance;
- reports, across the estate, which units moved and which did not.

## Relationship to Git

The tag is `v1`. The tag is cut when the gates close, not when the work feels
done. A candidate is tagged `v1-rc.1` and superseded; candidates are not
deleted, because nothing is fully retired.
