# Mixed native workspace admission

## Scope

[ADR 0070](../../docs/adr/0070-qualify-mixed-native-workspace-admission.md)
continues the native Antimatter path after the portable coordinator in ADR 0069.
The implementation checkpoint uses three small CPL3 probes under the actual
mixed workspace/editor/service mapping profiles. It does not yet run the real
workspace, editor session or durable service together.

The important mechanism is one retained owner for the mixed layouts, one eager
CPU session and scheduler, four exact task-bound routes, and continued
workspace/editor progress after service retirement. The workspace frame region
is nine guarded pages at `0x810000`, sufficient for the two 18,432-byte borrowed
frame slots without adding pixel arrays to its stack.

Baseline source: `b6bfbde`. Design checkpoint: `8e51e5f`.
Mixed mapping checkpoint: `adbcc2a`. Initial native coordinator: `579958a`.
Final retention correction: `a425ebd`; all 431 tracked non-Markdown source files
are frozen for final qualification. These checkpoints are pushed to `origin/main`.
Evidence directory:
`/home/nathan/Documents/Codex/2026-10-03/let/work/mixed-workspace`.

## Memory discipline

Builds and VMs are serialized in task-specific transient units. Each permits
one Cargo build job and one Rust test thread, with 4 GiB MemoryHigh, 6 GiB
MemoryMax and 512 MiB MemorySwapMax. The existing fail-closed guard observes
system, scope and every ancestor's memory pressure once per second, requires
30 continuous quiet seconds before each job, and terminates only its own job
group if pressure, kernel OOM counters, memory availability or monitoring fail.

This turn copies the prior guard into its own evidence directory. The only
instrumentation changes add whether a job was active at each sample and UTC
start/end times in each result. The pure guard self-check passed. No host OOM
policy, unrelated service or user VM is changed. Final scope and journal results
will be recorded after qualification; kernel OOM counters alone cannot exclude
systemd-oomd intervention.

## Qualification

The first guarded host run passed all 549 kernel tests, including five new
mixed-profile/copy test groups. They reject incompatible geometry, permissions,
missing guards and legacy selection; inject each construction/cleanup clear
failure and partial population failure; and require exact restored accounting.
Six new tooling tests check transcript mutations, CPU/accounting relationships,
feature precedence, complete instruction coverage and read-only placement.

Initial freestanding validation found a shared completion method omitted by its
feature gate and nested unsafe blocks. Later attempts found two lint diagnostics
in the artifact overlap checker and an objdump operand-spacing mismatch. These
were corrected without widening allowed instruction encodings. All attempted
scopes and their failing diagnostics are retained; none is hidden as a pass.

The first linked coordinator passed TCG/Nehalem and KVM/host at both 96 MiB and
320 MiB. Every boot observed three actual CPL3 tasks, 56 gate calls, ten task
selections, six copied/acknowledged packets, six wrong-role denials, five bad-copy
rejections and two closed-route responses. The service faults at its exact UD2
after its queues drain; workspace/editor exchange two further packets, then
both exit. This qualifies quiescent service retirement, not a pending-save or
pending-packet fault scenario.

The initial proof rewrote the workspace arena before its second readback. Review
identified that this could mask corruption caused by a peer at overlapping
virtual addresses. The final source revision removes that refill and
requires every original byte to survive except the exact sent/received words
at offsets 64 and 256. The first matrix therefore establishes admission,
transport, CPU ownership and cleanup, but is not the final arena-retention gate.
The artifact checker also requires exactly one initial REP STOSQ per role; a
seventh tooling test rejects missing/repeated fills with otherwise consistent
bytes, addresses and fault markers. The first V2 lint caught a `usize`/`u64`
loop-offset mismatch; the bounded word index is now explicitly converted before
forming its arena offset. Its failed attempt is retained separately. Final
revision results, artifact hashes and regression outcomes follow below.

The full first-revision `make check` passed. Its scope peaked at 4,296,974,336
bytes and recorded 5,587 MemoryHigh events while staying below MemoryMax. The
minimum observed host available memory was 22,422,441,984 bytes. No kernel/scope
OOM event or pressure-guard abort occurred. The final source receives a separate
complete check; this earlier run is retained as predecessor evidence.

## Remaining product work

Attach the real workspace and sole editor session using authenticated copied
observations/results and a local publication fence. Then add durable-service
grants, physical input, composed editor pixels, late-save/service-loss behavior,
cold recovery and complete cleanup to this single runtime. The actual combined
payload and kernel need their own fresh stack and control review. No launcher
entry or full Antimatter/Electron frontend is enabled by the admission probes.
