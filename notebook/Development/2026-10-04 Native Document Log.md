# Native document open/save proof — 2026-10-04

## Scope and checkpoint

Continue the native Antimatter application contract after the qualified startup
and private-arena checkpoint `529d6b1`. Proposed
[ADR 0056](../../docs/adr/0056-prove-task-bound-native-document-open-and-save.md)
records the experimental boundary. The host prerequisite checkpoint `e3cebf1`
introduces document records, RAM store policy, an opened-editor model and the
production Antimatter save-store reference. The subsequent integration includes
an additional unknown-outcome dirty-state correction and the native client.

Two independently owned ring-3 tasks run a bounded Rust editor and a combined
RAM document/render service. Four copied routes carry surfaces, input, document
requests and replies. The editor's startup has no seed text: content arrives
through open. Only the service receives initial bytes. It owns open/read/save/
close policy, document versions and handle generations; kernel code retains
identity, memory, route, copy and fault mechanisms.

This proof has one document of at most 31 printable ASCII bytes and one live
handle. Close/reopen preserves committed bytes only while the same RAM service
survives. It does not prove saved data across editor/service destruction or a
fresh pair launch, disk durability, a general filesystem, or full
Antimatter/Electron. Ny remains the official language direction; this bounded
implementation continues in verified Rust.

## Save semantics and native trace

The client keeps current content, a saved-byte baseline and one immutable
pending snapshot separately. A semantic success must match the pending
document, handle generation, request, expected version, editor revision and
exact bytes. It updates the saved baseline, not the current buffer. Transport
acknowledgement only releases copied packet storage and proves no save effect.

The normal trace opens A, selects and replaces `before` with `after` to make B,
submits B, then undoes and inserts `later` to make C before receiving B's reply.
That late reply leaves C dirty. A second save acknowledges C, and close/reopen
returns C under a new handle with a clean new editor state. Eight semantic
surfaces cover these transitions. Reads verify the intermediate and final
committed bytes. Malformed records, retired route/document identities,
stale/closed handles and version conflicts must leave valid progress available.

Service faults before commit and after commit but before reply both leave the
editor uncertain. Its exact pending snapshot stays retained. Unknown outcomes
force unsynchronized/dirty presentation, even if undo restored the last
acknowledged bytes: the service may already hold the pending snapshot instead.
A negative retry response cannot prove the original save did not commit. The
bounded client does not retry an uncertain save. A matching late success can
resolve uncertainty; reopen/reconciliation is a separate explicit action.
Before/after fault probes observe actual RAM store bytes and version before
the distinct nonreturning instruction markers.

A final fresh pair starts a new document identity, new RAM store and zeroed
private arenas. This is ownership cleanup/reuse evidence, not recovery of
saved content from a destroyed service.

## Focused evidence

The parent serialized builds and tests under the existing memory/OOM controls.
The focused editor suite passed 17 tests, including late acknowledgements,
rejection atomicity, edit-away-and-back, and undo-before-unknown. The protocol/
store/startup suite passed 11 tests, and the focused document tooling suite
passed 11 tests. The first focused image build also completed. These receipts
are focused checks, not the final native qualification result.

The host reference invokes the actual Antimatter environment store with a
controlled backend and delayed write completion. It verifies exact saved
snapshots, newer edits, rejected writes and reopened content:

```sh
node scripts/native-document-reference.cjs /path/to/exec-antimatter
```

The reference passed using the existing Linux checkout and dependencies, with
no sibling source edits. Its script and source hashes are retained by the
parent's receipt; this log does not infer a full Electron/native equivalence.

Working receipts are under
`/home/nathan/Documents/Codex/2026-10-03/let/work/native-document/`, including
`focused-results.json`, the focused model/protocol/tooling logs and
`host-reference-final.log`. Estimated choreography counts are explicitly
analysis aids; only native transcripts can establish actual gate behavior.

## Qualification receipt — pending

Full frozen-source qualification, native TCG/Intel and KVM/AMD boots at both
guest sizes, captures, emitted stack/entry review, regression matrix, memory/OOM
summary and development image restoration remain pending here. Record final
counts, artifact hashes and any failed attempts after the parent completes the
qualification run. ADR 0056 remains Proposed; no stable ABI is claimed.

Commands are `make native-document-inspect`, `make native-document-image` and
`make native-document-smoke`. The next comparison exercises this same contract
through the qualified ELF/native personality. A document service surviving
editor owner replacement, followed by scoped filesystem persistence with
explicit durability semantics, remains the later open/edit/save/relaunch gate.
