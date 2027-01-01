# ADR 0401 — Browse applications on Uniscreen

Accepted 2027-01-01 for the x86-64 development desktop.

## Context

The guest Reactor showed a flat list of instruments. It offered no way
to see their application, place a complete shipped view or keep a
preferred composition while trying another. The [desktop design](../../specs/system/lambda-desktop.md#from-a-package-to-a-workbench)
separates package identity, the selected desk and the active layout.

## Decision

Use one toolbox at the right of the existing Uniscreen. A package
header chooses the default view, its disclosure control reveals shipped
layouts, a personal section and tools. Search all sections together.
Treat placement and navigation as separate operations. A Workspace
layout can land on Input while the Input tab remains active.

In this guest the applications are the two built-in instrument groups.
Each has a free default and one split. A whole layout replaces the
active pair and counts as one undoable change. A tool targets one card
and swaps an existing duplicate. A free drag previews its exact release
geometry. Cancelled gestures and searches leave both desks untouched.

Keep one session slot per group in Oculus. The [two-desk profile](0400-restore-two-uniscreen-desks.md)
continues to store only the committed arrangements. Use the existing
Ny display list, input and presentation acknowledgement for both CPU
and Radeon queue paths.

## Consequences

The freestanding presenter needs no new imports or private record
fields. Saving a personal slot is independent of editing a desk.
Returning to the shell clears both slots. Using Recall before exiting
keeps that composition as the active desk arrangement. A persistent
library of named workbenches, third-party package discovery and
authorization remain separate work. The hosted Dimension catalogue
can expose a package without any shipped view. Such a package offers
tools without a default placement.

## Verification

- Run `./djinn run -- uniscreen-card-smoke` and
  `./djinn run -- uniscreen-palette-smoke` for footprint limits,
  multiword filtering and literal tool names.
- Run `./djinn run -- uniscreen-smoke` to boot the guest. Check the
  application fold, empty query results, placement, cancellation,
  resize, save, reset, recall, split and undo against guest pixels.
- Run `./djinn run -- uniscreen-queue-reference` to compare CPU and
  queued scanouts including search, placement and undo.
