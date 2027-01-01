# ADR 0174: Adopt the rolling version scheme

- Status: Accepted; the candidate form superseded by [ADR 0386](0386-a-version-is-only-a-number.md)
- Date: 2026-12-23
- Supersedes: the versioning clause of
  [ADR 0172](0172-adopt-the-gigarepo-layout-and-the-grimoire-term.md)

## Context

[ADR 0172](0172-adopt-the-gigarepo-layout-and-the-grimoire-term.md) recorded
the extracted repositories as "versioned with the organization's semver tag
scheme (`vX.Y.Z`, release candidates as `vX.Y.Z-rc.N`), initial tag `v0.1.0`".

The organization's repositories do not actually agree with that, and did not
at the time:

| Repository | Tags |
| --- | --- |
| `exec-nil-framework` | `v1.0.0`, `v1.0.0-rc.1` |
| `exec-beholdd` | `v5` |
| Antimatter | `v66` |
| the `execute` runtime CLI | `v1` (a `VERSION` file) |
| `exec-anomalous-grimoire-effigy` | `v0.1.0` |
| `exec-anomalous-grimoire-matrix` | `v0.1.0` |
| `exec-anomalous-linux-a2eruntime` | `v0.1.0` |

So two schemes were in use: semantic versions on the newer repositories, and a
single rolling number on the long-lived products. ADR 0172 recorded one of
them as "the organization's scheme" without reconciling the other.

The gigarepo makes this blocking rather than cosmetic. Every unit is versioned
on its own, a parent must express which version of a unit it has adopted, and
tooling has to read those versions. Two schemes means every consumer handles
both forever.

## Decision

A unit's version is **one rolling whole number**:

```text
vN              a qualified release           v1, v5, v66
vN-rc.M         a candidate for that release  v67-rc.1
```

> **The candidate form is superseded by
> [ADR 0386](0386-a-version-is-only-a-number.md).** There is no `vN-rc.M`: a
> unit is at a number or it has rolled to the next one. Everything else in this
> decision stands.

`N` only ever increases, and it advances **per qualified release** — not per
commit and not per merge. There is no major, minor or patch component.
Semantic versions are not used. A unit either rolls forward to a new qualified
state or it does not, which is what the rolling and dynamic nature of the
system actually describes.

This is the scheme Antimatter, Beholdd and the `execute` CLI already follow;
this record adopts it for everything rather than leaving the newer
repositories on a second scheme.

### What a parent pins

A parent pins an **exact** `vN` for each unit, never a range. Rolling means a
unit is free to move on its own; it does not mean a parent silently inherits
that movement. Adopting a unit's new version is a deliberate commit in the
parent that moves the gitlink, and it is reviewable because it is exact.

### Migration

Published tags are not moved or deleted, and nothing here is retroactive. The
record describes what the *next* tag is:

| Repository | Carries | Next tag |
| --- | --- | --- |
| `exec-nil-framework` | `v1.0.0` | `v2`, or `v2-rc.1` |
| `exec-anomalous-grimoire-effigy` | `v0.1.0` | `v1` at its first qualified release |
| `exec-anomalous-grimoire-matrix` | `v0.1.0` | `v1` at its first qualified release |
| `exec-anomalous-linux-a2eruntime` | `v0.1.0` | `v1` at its first qualified release |

A repository tagged `v0.1.0` has not had a qualified release, so its first
number is `v1`; the old tag stays as history.

## Alternatives

- **Semantic versions everywhere, retiring the short tags.** One form, easiest
  to automate, and the form ADR 0172 assumed. Rejected because it discards the
  numbering of the two longest-lived products and because the compatibility
  promise semver encodes is not one these units make: a unit rolls, and a
  parent pins exactly rather than resolving a range.
- **Short `vN` as an alias for a semver tag.** Keeps both, with the short form
  as a moving pointer. Rejected as the worst of both: a moving pointer is a tag
  that gets moved, and every consumer still handles two forms.
- **Per-unit choice.** Honest about the status quo, and rejected for the same
  reason the status quo was blocking.

## Consequences

- Tooling reads one form. A version is `v` followed by digits, optionally
  `-rc.` and digits.
- The compatibility information semver carried in a version string now has to
  be stated where it belongs: in the unit's own release notes and records. A
  number no longer implies a compatibility promise, which was a promise the
  numbers were not actually keeping.
- A `VERSION` file that disagrees with the unit's tag is a defect.
- ADR 0172's layout, categories and extraction decisions are unaffected; only
  its versioning clause is superseded.
