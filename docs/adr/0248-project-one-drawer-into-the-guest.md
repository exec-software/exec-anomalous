# ADR 0248 — Project one drawer into the guest

Accepted 2026-12-27 for the Uniscreen guest.

## Context

The hosted desktop and Dimension describe a drawer that folds into the
UNIBAR. The freestanding desktop lacked the placement control and had
room for twelve remapped letters in its signed shortcut word. The
drawer needs a thirteenth binding. Adding another five bits to that
word would lose part of a letter.

## Decision

Keep the [placement rules](../../specs/system/lambda-desktop.md#drawer-placement-and-system-inlays)
in a small [Ny module](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/src/oculus/guest/drawer.ny) for the
scalar guest. The existing Rust image builder lists that source alongside
the other Ny inputs. The device transport, rights and public Dimension
contract stay unchanged.

Store the requested edge and anchor separately from the resulting trigger.
Use the same calculation for the preview, painting and hit testing. The
top and side anchors below 500 use the UNIBAR tray. Exactly 500 stays on
the side. The bottom stays on its edge. Reject invalid values together.
The preview projects a pointer onto the nearest edge. The slider and
arrow keys change only the anchor.

Present one inlay with the same ordered tools in every position. Keep
the UNIBAR reachable and mask the underlying cards. A click must match
both the command and its painted origin. This prevents a release on a
second copy of a command from invoking it. Loose cards follow the pointer
and retain their drag behavior. A desk change or dismissal cancels the
capture. Slide an edge drawer into view in five
quadratic steps using the [idle path](0247-advance-the-canvas-on-idle-wakes.md).
Stop once open. A folded drawer or a disabled slide opens immediately.
Keep animation steps out of the input count and cancel any unfinished
transition before painting the placement preview.

Split shortcut overrides into two banks of twelve five-bit letters.
The thirteenth command uses the first slot of the second bank. Both
banks share collision checks, resolution, keycaps and reset. Palette
results consult the same map for their keycaps and `key d` searches. Their
layout is session state and has no on-disk representation.

## Consequences

Both desks use the same drawer. Placement, animation and overrides
reset on a fresh session. The freestanding host can expose its real
Desks action while workbench renaming remains hosted. The animation
has a bounded frame count and no guaranteed duration. The placement
rule is mirrored because the full hosted record API is outside the
guest profile. Any change to the rule must keep both profiles aligned.

## Verification

Run `./djinn run -- uniscreen-drawer-smoke` with the host NIL SDK. The strict VM
checks all 4,004 edge and anchor combinations, invalid preferences,
preview coordinates, independent motion and bindings across both banks.
Run `./djinn run -- uniscreen-smoke` on KVM and TCG. Inspect the guest at 49.9%
and 50%, move the drawer through the preview and verify that the previous
trigger disappears. Exercise both the pointer and keyboard paths, a
shortcut conflict, command search and return to the shell.
