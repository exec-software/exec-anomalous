# ADR 0251 — Scope guest command search

Accepted 2026-12-27 for the Uniscreen guest.

## Context

Searching a growing desktop by a contiguous part of a title requires
knowing the label in advance. The twelve-letter guest buffer could not
even hold “Keyboard shortcuts”. A person looking for a key assignment
also needs to find commands such as Undo while the desk has no history.
Selecting a binding must never run the command it names.

## Decision

Use the [desktop search contract](../../specs/system/lambda-desktop.md#settings-commands-and-shortcuts)
for one palette with three scopes. **All** lists available commands.
**Settings** projects preference actions and shows their current values
where useful. **Keys** enumerates stable binding slots, including commands
with temporarily unmet preconditions. A binding result opens the existing
shortcut capture for that slot. Search and capture have separate focus.

Keep the query when changing scope. Remember the Settings page and row
on entry. Cancel back to that pair, discarding the query. Recheck a result
against its current scope, query and availability on both pointer and
keyboard dispatch. Pointer capture still requires the same command and
painted origin on release.

Use two 60-bit words for up to 24 Latin letters and spaces in the
[freestanding model](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/src/oculus/guest/model.ny). Normalize
case and spaces. Rank exact titles first, then title prefixes, then
results containing every word across title, category and keywords.
Reserve `key d` and its other single-letter forms for the live binding
map. Compute each score once per paint. Three positive 64-bit masks
record command or binding IDs and replay each rank in catalogue order.
Use explicit 64-bit shift operands for both query banks and result masks.

## Consequences

The guest needs no heap, additional vessel imports or public SDK changes.
Search follows the current US set-1 input profile. The query has a hard
limit. The masks cover IDs through 62, including the last binding slot.
Before adding further slots, extend the representation or assign compact
indices independently of command identity. Control IDs from 64 upward
belong to the palette itself. The current catalogue includes Atoma's
connection status in All. Search confers no authority to start an agent.

## Verification

Run `./djinn run -- uniscreen-palette-smoke` in the host SDK. Its bounded ASCII
reader uses the VM text intrinsic in place of the guest-only literal
reader. Check full-length edits across both words, ranked matches,
settings membership, changing motion titles and modified key collisions.
Run `./djinn run -- uniscreen-smoke` with KVM and TCG. The QEMU tests exercise the
real reader, pointer paging, scope changes, return focus, a live drawer
remap and the distinction between finding Undo and executing it.
