# 0178: Make the lattice the windowing model, and keep the compositor

- Status: Proposed
- Date: 2026-12-23
- Supersedes: none
- Superseded by: none
- Related: ADR 0177 (the development kit), ADR 0176 (rites for the links)

## Current scope

[ADR 0185](0185-compose-the-uniscreen-from-desks.md) selects one Uniscreen
and tabbed desks. The gap described below records the starting point.
Oculus now exercises lattice resolution, pointing and presentation on the
[host](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md). This proposal's remaining migration details
are separate from the desktop decision.

## Context

Lambda is the production desktop layer for Anomalous. Its model is recorded in
`exec-antimatter/lambda/docs/` and is design gospel for the front end being
built in `exec-lambda`.

Oculus — the windowing layer in this repository, about 1,300 lines of Matrix
across six books — **cannot express it.** This is not a gap in polish. The two
describe different things.

Oculus's window record is a stacking window manager, and a conventional one:

```text
window = identity, state, rectangle(x, y, width, height),
         workspace, z-index, focused, label
operations = create, focus, raise, minimize, close
```

Lambda's arrangement is a **lattice**: a tree of cells, each of a kind, holding
molecules that are made of atoms, placed as fractions of their region rather
than at pixel coordinates.

```text
split  a region divided along an axis, with children at fractions
field  a free region holding placements at fractional x/y/width/height and a z
tile   a region arranging its contents by an arrangement rule
mount  a region holding exactly one molecule, or nothing
stage  a view of the page: what currently fills the surface
```

The mismatch is total where it matters:

- **There is no region concept in oculus.** A split is not expressible, so the
  arrangement Lambda ships as its default — loose atoms on a free desktop,
  groupable into molecules, with developer-shipped layouts — has nowhere to
  live.
- **Geometry is integer pixels.** Lambda places things as fractions precisely
  so an arrangement survives being reopened on a different output; pixels are
  what the compositor needs and what the model must not be written in.
- **`z-index` and `minimize` assume the stacking metaphor.** Lambda has a stage
  (full screen is a *view* of the page, not a change to it) and cards marked
  `above`, which is a narrower and different idea than a global z order.
- **An atom is not a window.** A program exposes pieces that compose; a window
  is one presentation of a molecule, and making it the primitive forces every
  program back into owning one.

What oculus has that is right is the **compositor's vocabulary**: surfaces with
dimensions and a pixel format, damage regions, frames, outputs and clipping.
None of that cares where geometry came from, and the records are shaped
correctly.

**Corrected after first writing this.** An earlier draft of this decision said
the compositor was "most of oculus's substance". That was wrong, and wrong in
the direction that flatters the codebase. Counted by hand:

| books | types | operations |
| --- | --- | --- |
| compositor | 6 | 0 |
| input | 6 | 0 |
| appearance | 7 | 0 |
| session | 3 | 0 |
| window | 8 | 8 |

The compositor does not composite. It declares what a surface, a frame, a
damage region, an output and a clip are, and contains no paragraph that does
anything with them. The same is true of input, appearance and session: their
only paragraph is their smoke test's `main`.

And those smokes assert tautologies. The compositor's proof builds a
`display-output` with `enabled being true` and then checks that
`display.enabled is at least 1`. It proves the record constructor works. Every
one of the four is this shape -- build a record, read back the field just
written -- which is why all seven passed for five weeks while the toolchain
underneath them had been renamed out from under them and they could not even be
invoked.

This is worth stating plainly because it changes what "finish the windowing
layer" means. The layer below the lattice is a data model, not an
implementation, and nothing in it has been exercised.

## Decision

**The lattice is the windowing model. The compositor stays. The window record
is superseded as the arrangement primitive.**

Concretely:

1. **Keep `oculus.compositor.*` as it is, and treat it as a declaration rather
   than an implementation.** Surface, damage, frame, output and clipping are
   arrangement-agnostic and correctly shaped, so the vocabulary is kept. What
   is absent is every operation over it. A lattice resolves *to* these types;
   nothing yet draws from them.
2. **Keep `oculus.window.geometry`** — `point` and `rectangle` — as the output
   vocabulary. Pixel rectangles are what a compositor is handed. They are the
   result of resolving a lattice, never the way an arrangement is written down.
3. **Add `oculus.lattice.*`**, mirroring Lambda's model faithfully: cells of
   the four kinds, molecules of atom instances, fractional placements, and the
   stage. Written in Matrix, per the standing rule that above the kernel new
   code starts in Ny and Matrix.
4. **Resolution is the seam.** One pure function takes a lattice and an output
   rectangle and produces the rectangles to composite. That function is where
   fractions become pixels and nowhere else, which is what keeps the model
   output-independent and the compositor arrangement-independent.
5. **`oculus.window.record` and `oculus.window.operations` are retained but
   frozen**, and marked as superseded for arrangement. They still describe a
   stacking presentation, which Anomalous will need for foreign windows under a
   veil — a Linux application does not know what a lattice is. What they stop
   being is the model the desktop is built on.

## Consequences

The arrangement model becomes shared vocabulary between Antimatter, Lambda and
Oculus rather than three descriptions that have to be reconciled by hand. That
matters more than it sounds: the desktop layer is being built in a different
repository by a different session, and a model named the same way in both is
the only thing making that tractable.

Resolution being a single pure function is testable without a framebuffer,
which is the property that lets the windowing layer have proofs at all — the
existing oculus proofs run under the Ny interpreter with no display.

What this costs is that `oculus.window.*` now has two readings — frozen
arrangement primitive, live foreign-window presentation — and a reader has to
know which. The books say so at the top rather than leaving it to be inferred.

The lattice model in Matrix is *ahead* of what the compositor can draw, and by
further than first written: the compositor cannot draw anything, because it has
no operations. There is no path from an atom to a surface with content in it
and no code that would consume one. That is stated as reach in the development
kit rather than implied to work.

The honest reading of the windowing layer after this decision is that it has
one implemented model -- the lattice, with nine proofs that fail when broken --
sitting on a vocabulary that has none. The next work is operations over that
vocabulary, and proofs that are not tautologies.
