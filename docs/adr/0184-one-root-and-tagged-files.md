# ADR 0184 — One root and tagged files

- Status: Accepted
- Date: 2026-12-25
- Scope: Native storage and presentation direction. No disk encoding or ABI is frozen.
- Supersedes [ADR 0061](0061-select-re-extension-and-path-policy.md) and the directory and suffix assumptions of [ADR 0062](0062-design-native-object-filesystem.md).
- Retains [canon](0173-adopt-the-canon-category-and-term.md), stable object identity and the existing durability and authority requirements.

## Context

The directory model required every file to have a location. A render can
belong to a project, a client review and an export queue at the same time.
A person and Agnes must be able to find the same render through different
views and agree on the exact version before acting.

## Decision

All native files live at one logical root. No file has a parent directory
or a native path. A file has an opaque identity, a display name, versioned
metadata and a declared form. Native names have no extension. Punctuation
in a name carries no type, visibility or execution semantics. This also
applies to Reliquaries. Consumers validate the object's canon and check
authority for the requested operation.

Tags organize files. The file manager may save, nest and sort virtual
folders. Each is a projection of the objects the caller may discover.
Hiding a file changes its default visibility. Showing hidden items still
requires the same authority. Changing a view, removing a tag and deleting
a file are three different operations.

The single root defines the namespace. It confers no global enumeration
right and imposes no particular physical storage layout. A branch or
snapshot selects versions in that namespace. Transaction roots remain
internal publication records. The store part of an identity distinguishes
independent stores and clones without exposing a directory hierarchy.

## Consequences

The [filesystem specification](../../specs/system/filesystem.md) defines
query, conflict, backup and recovery obligations. The old requirements
for streamed names, bounded work, cancellation and explicit exhaustion
remain. There is no native directory depth to constrain.

Source checkouts, compiler inputs, historical proof artifacts and foreign
filesystems may use paths and conventional suffixes. Adapters own these
representations and report ambiguity or loss on conversion. Their naming
rules never determine native identity, canon or permission.

## Alternatives

A single mandatory directory would still make location part of every
lookup. Encoding tags in a filename would couple renaming to membership.
Saving queries as views lets the same object appear in many places while
keeping each edit accountable to its identity and version.
