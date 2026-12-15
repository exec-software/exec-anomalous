# ADR 0127: Plan a disjoint anonymous mapping

- Status: Accepted for the host ownership model
- Date: 2026-12-02
- Builds on: ADRs 0097, 0124 and 0126

## Context

The pinned Linux interpreter's pending request 17 asks for two anonymous
writable pages at an address chosen by the system. The previous anonymous
request filled pages inside a retained libc reservation. Request 17 needs
an independent allocation while that reservation, including the mapped
libc segments, remains live.

## Decision

Recognize the exact pending request in a pure Linux policy matcher after the
acknowledged `close(3)`. The request yields an 8 KiB user RW/NX intent. The
caller address, Linux flags and descriptor sentinel stay in the veil policy.

Select the lowest page-aligned hole in an explicit user address window. Search
the complete initial mapping plan and each retained runtime extent, including
guards and currently unbacked reservation tails. Move past colliding intervals
and check the existing data and table budgets for the selected extent. The
result describes detached geometry. Publication requires a fresh check of
the actual owners, current root and target edge.

Model the new owner as an independent zero-initialized data lease and private
table arena. A distinct empty directory-pointer slot attaches the new subtree
alongside the retained source subtree. Derive permitted edges from the retained
owners and verify the complete caller tree, each candidate tree and their
disjoint physical storage. Resolve checked copies against those same owners.
During retirement, remove the anonymous edge and invalidate its translations
before reclaiming its tables and data. Preserve an uncertain owner until
withdrawal is verified.

## Consequences

Host tests exercise placement and two-owner composition. The existing guest
loader still records request 17 as pending. Guest integration requires a
sealed reply, circle child accounting, invalidation and observed ring-3 access
under the actual two-owner root. It can then capture the interpreter's next
invocation.
