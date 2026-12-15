# Bounded abstract class dispatch checkpoint

[ADR 0134](../../docs/adr/0134-qualify-bounded-abstract-class-dispatch.md)
records host profile 18 for abstract slots, inherited nonvirtual method
lookup and single-parent ancestry up to two edges.

Both unchanged class twins return zero and match all 34 console bytes
from the pinned VM at `4dad0512dfd3fa4e351f2816196cb48956f5442e`. Each
dispatches 167 instructions and commits ten console writes.

| Edition | Bytes | SHA-256 |
| --- | ---: | --- |
| `classes-twin.ny` | 8,038 | `49c1ddc628d6eb5b70449cb4823bc4dcf2c01e42987c5805f8b23d8d83aa9b33` |
| `classes.matrix` | 8,051 | `66c904ea80766d334558e7c0dd8bc00cf2c14635b6758d147b7985bd524857ad` |

An independent fixture observes the same allocation through a leaf and its
abstract root. It calls an inherited nonvirtual relay and then the leaf's
virtual override. A write through the abstract view is visible through
the original handle. The fixture returns 42 with exact output
`11\n44\n43\n3\n`. Three frames carry the complete call. A two-frame
budget refuses at the nested call before console publication.

Separate intent-bearing Matrix and Ny sources compiled through the pinned
SDK with `--no-context-registration`. Both complete editions passed
production admission with console authority and matched the pinned
interpreter's ten output lines. A zero ceiling refused each edition
before execution.

The complete replay matches 25 of 45 invocations and 19 of 38 roots.
Both lanes reproduce all 90 earlier profile 17 receipts. All 45 unmodified
corpus editions still refuse production admission. The new class twins
reach the authored main-intent requirement. The independent oracle
reproduces 125 earlier checks and passes 12 new probes. See
`work/program-class-twins-2026-12-02` for retained editions and receipts.

All 18 repository checks passed on 855 frozen non-Markdown files. The
native manifest and mixed Matrix/Ny QEMU images match their previously
qualified copies byte for byte.

The next complete target is `class-dispatch.matrix`. Its `TaggedReader`
joins two disjoint bases within the same depth bound. One supplies the
reader override and inherited relay. The other supplies a text field
and an inherited nonvirtual method. The pinned VM returned zero and
reproduced the captured `42\n99\n42\n7\nsensor\n`.

The interpreter remains in host qualification under
[ADR 0104](../../docs/adr/0104-develop-a-bounded-host-executor-behind-the-corpus-gate.md).
