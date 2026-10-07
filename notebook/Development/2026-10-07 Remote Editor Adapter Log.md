# Remote Editor Adapter Log — 2026-10-07

## Scope

Continues from pushed `d54bd74d7bd36244e020f3eacb8ab0cce3af8d9b`.
The three-task admission proof is complete; this slice replaces direct editor
borrows with an opt-in copied protocol and checked workspace receipt seam.
It does not select new guest payloads. See
[ADR 0071](../../docs/adr/0071-compose-a-copied-remote-editor-adapter.md).

The source audit found that the old interactive service assumes pair route zero
contains editor ANUI, whereas the mixed runtime's route zero carries workspace
actions. Its proof delay/termination behavior must change before real payload
selection. Workspace physical focus routing and editor input/display ownership
also need explicit adaptation. These are concrete next integration changes,
not reasons to grant the service unrelated action authority.

## Evidence and memory policy

Evidence directory:
`/home/nathan/Documents/Codex/2026-10-03/let/work/remote-editor-adapter`.
`turn-start.json` records the starting commit and unchanged guard SHA-256;
`baseline-images.json` records the four starting boot images. The guard's pure
self-check passed before any build.

Only the primary agent runs builds and VMs. Jobs are serialized with
`CARGO_BUILD_JOBS=1` and `RUST_TEST_THREADS=1`, cgroup MemoryHigh 4 GiB,
MemoryMax 6 GiB and MemorySwapMax 512 MiB. One-second samples cover host memory
and PSI plus the scope and every cgroup ancestor. Each job requires 30 seconds
of continuously quiet admission. The guard stops only its own process group
for low available memory, observed OOM, sustained pressure or stale monitoring.
It does not change host OOM policy or touch unrelated VMs/processes.

## Focused checkpoint

`focused-v1` passed formatting, tests and warnings-denied host/freestanding
Clippy for all three opt-in crates: editor contract `remote_editor`, workspace
and compositor `native_editor_remote`. The codec adds nine focused test groups,
the workspace adds seven and the compositor adds three multi-stage integration
tests. Existing tests also passed: totals were 52 editor unit tests, 103 workspace
unit tests plus 15 documentation tests, and 62 compositor unit tests plus 13
integration tests across the three bridge/coordinator/remote suites.

The first guarded scope finished successfully with a 575,881,216-byte sampled
scope peak, 22,010,609,664-byte minimum available host memory, no scope high/max
or OOM events and no kernel OOM counter increase. Full matrix and journal/image
qualification follow this tested implementation checkpoint.
