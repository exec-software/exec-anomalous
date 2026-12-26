# ADR 0182: Unpin the vendored NIL toolchain before running the lattice natively

- Status: Proposed
- Date: 2026-12-24
- Deciders: Anomalous kernel work

## Context

The windowing layer is written in Matrix and proven under the interpreter:
fourteen `oculus` proofs, the newest of which, `oculus-pane-smoke`, resolves a
two-pane arrangement and answers the rectangle a vessel would paint. The display
rite works and a Ny vessel can issue it, proven end to end by the drawing run in
`ny-vessel-smoke`.

Those two halves do not yet meet. The vessel paints a rectangle written down in
`vessel.ny`, not one the lattice resolved, and the reason turned out not to be
the design.

A vessel is one compilation unit holding both languages: `nilcompiler` takes
`vessel.ny` and `reply.matrix` together and `nilassembler --freestanding
--unmanaged` lowers the pair to a native object. So Matrix already compiles to
freestanding native code on this kernel, and the lattice should be able to ride
in beside the Ny half. It compiles: `oculus.lattice.{fraction,cell,arrange,
resolve}` and `oculus.compositor.clipping` all lower with `--no-stdlib`.

They do not assemble:

```
[NativeCodegen] native struct schema 'oculus::lattice::cell::lattice'
  field 'cells' of type 'array<oculus::lattice::cell::cell>'
  has an unsupported native handle layout
```

That is the lattice's central table -- a bounded array of records, which ADR
0178 chose deliberately over a recursive type. Reduced to the smallest case, a
record holding `array of <record>` and nothing else, it fails the same way, so
it is general and not a property of the lattice.

It is also **not a language gap**. The toolchain's own source already handles
it: `is_array_object_type` in `llvm_backend.cpp` classifies a record element as
a tuple array, and its comment says so in as many words -- "elements which an
array holds as references to whole objects: tuples and records". Building
`nilassembler` from `exec-nil-framework` at HEAD and running it over the same
`.nil` **assembles the case cleanly**.

The vendored toolchain is simply old:

| | version | revision |
| --- | --- | --- |
| `runtime/` in this repository | 1.0.0-rc.1 | `241eb76`, recorded `worktree_dirty: true` |
| `exec-nil-framework` HEAD | 1.0.0 | `2c0057c`, **166 commits later** |

## Decision

1. **The pin is the bug, and it is not worked around.** The obvious
   alternative -- flattening `lattice` into parallel arrays of scalars -- would
   trade a data structure chosen for a reason against a toolchain defect that
   is already fixed upstream, and it would be permanent while the defect is
   not. Nothing in `oculus` is reshaped for this.

2. **`oculus.lattice.pane` stays, proven, and unwired.** It is the seam: it
   answers the rectangle in scalars, which is what crosses a language boundary
   here (see ADR 0179 on why not a record or an array). `oculus-pane-smoke`
   proves the arithmetic, and the vessel does not call it yet. Said in the
   vessel's own comment so the stated rectangle reads as a pin rather than a
   choice.

3. **The toolchain is republished from a clean tree, not this one.**
   `exec-nil-framework` currently carries another session's uncommitted stdlib
   work -- `nilstd/src/net/package.ny`, `nilstd/src/security/package.ny`, and
   untracked files including a `goblin/` directory. `scripts/build-sdk.sh`
   refuses a dirty source by default, and overriding that would bake
   somebody's work in progress into the toolchain every target here is built
   with. The existing pin was taken from a dirty tree once already, which is
   how a 166-commit drift goes unnoticed: nothing about the artifact says what
   it was built from.

4. **The republish is qualified by the proofs that exist.** A toolchain bump
   under a kernel is not a routine upgrade. `make oculus-all-smoke`,
   `ny-vessel-smoke`, and `cargo test -p kernel --lib` are the floor, and the
   vessel image is the sensitive one: it is lowered by this toolchain and
   linked into a user window by hand-written assembly.

5. **Then the vessel paints what the lattice resolved**, and the stated
   rectangle in `vessel.ny` goes away. That is the test of whether this
   decision was carried out, and it belongs in `ny-vessel-smoke` rather than in
   a note here.

## Consequences

Until (3) happens the kernel can draw and the windowing layer can decide, and
the two are joined by a constant. That is a worse state than it sounds, because
it looks finished from either side: the lattice proofs pass, the drawing run
passes, and nothing fails to report that the rectangle came from the wrong
place.

The wider lesson is about the pin itself. A vendored binary toolchain with no
recorded provenance beyond a revision and a dirty flag will drift, and the drift
surfaces as what looks like a language limitation -- which is a much more
expensive thing to believe than "the pin is old". The reduction that settled it
took one small book and one build; the belief it replaced would have cost a
redesign of the lattice.
