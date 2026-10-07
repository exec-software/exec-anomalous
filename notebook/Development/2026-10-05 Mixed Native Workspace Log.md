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

## Final native candidate

Qualification resumed on 2026-10-07 after the final four-cell matrix had
completed on 2026-10-05 (local time). The intervening `90ecc2d` Sync commit
contains documentation only; all 431 frozen non-Markdown source hashes still
match `a425ebd`. No completed native matrix was rerun merely because the chat
resumed.

The corrected image passed all four TCG/Nehalem and KVM/host boots at 96/320 MiB.
Each transcript has exactly 22 structured records and ends with all 144 frames
and 18 leases restored, task authority revoked and the original CPU restored.
Both full arena readbacks passed, checking 73,728 bytes total without a second
fill. TCG observed user timers 3/2/2 and CPU captures/clean checks 64; KVM observed
65/3/2 and 127. Stable checks were 2/2/2 and 2/3/2 respectively; transient
pre-seal timers are counted separately, never confused with canary checks.

The final artifacts are retained under `artifacts-v2`, separately from the
superseded first candidate:

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| Kernel ELF | 2,753,288 | `c9213109e46334e10be34c95e8b28fbf6e829dfcef1619f5a5feb63c5e7da032` |
| Flat kernel | 245,760 | `8effdcfeb70ec618ac72041856f78d7deb4b6f69b2163d6eb8a880d615b06863` |
| Boot image | 16,777,216 | `2012c174cc6c03a01e3b642f99e13cc1c8a008d3c4f24c09c07c8f40087f0ef4` |

The focused final kernel/tool lint, seven tooling tests and artifact inspection
passed. The four-cell matrix scope peaked at 1,180,598,272 bytes, with no guard
abort or recorded OOM event. Exact artifact hashes were checked against the
matrix outputs before starting final regressions. The final `make check` also passed on 2026-10-07. It peaked at 2,159,415,296
bytes with minimum host available memory 17,688,039,424 bytes and no scope limit,
OOM or guard-abort event. Remaining boot regressions, the VirtualBox capability
attempt and the memory/journal audit are recorded below.

## Emitted control and stack review

The independent `kernel-review-v2/critical-entry-review.json` receipt binds the
exact final ELF, all 431 frozen source hashes and the consumed analysis scripts
and intermediate records. Its SHA-256 is
`daea4640a6e88d42cb79a9daa23290fbf5184716ff11821b0f840afd19632bbe`.

The closed graph has 181 admitted functions, thirty resolved register-call
sites and eight bounded local tables with 41 entries. All admitted local stack
joins and returns balance; no unresolved call or dynamic stack writer remains.
The eight admitted FP instructions access retained, aligned supervisor images.
Frame ownership precedes capture and dereference; root, TSS, CPU and continuation
restoration precede unpublication and resource release.

| Path | Conservative bytes | Capacity |
| --- | ---: | ---: |
| Native gate | 5,927 | 16,384 |
| Expected exception | 1,655 | 16,384 |
| Timer IRQ | 1,207 | 16,384 |
| Bootstrap plus one conservative IRQ | 31,759 | 65,536 |

The dormant continuation is bounded at 9,968 bytes. The flat kernel leaves
147,456 bytes below Threshold's existing staging limit; resident end `0x194000`
is below the existing 2 MiB bound. No stack, staging window or mapping capacity
was widened for this proof. Runtime supervisor storage is 29,408 bytes, separate
from the 144 owned frames; no presentation stage is included.

All three fixtures are stackless leaf instruction streams with complete byte and
local-branch coverage. The 1,605-byte workspace has one initial fill and no path
back to it after its first readback. Editor (1,734 bytes) and service (671 bytes)
are byte-identical to their V1 ELF slices. The emitted retention loop covers all
4,608 words on each pass, with only the two exact global-offset exceptions on
pass two and no skipped bytes.

These numeric bounds cover admitted initialization, gates, timer handling,
expected quiescent service fault and cleanup. Arbitrary nested exceptions/NMI
and fatal panic/string-slice diagnostics are outside those bounds. Actual
workspace/editor/service payloads will require a new emitted review.

## Remaining product work

Attach the real workspace and sole editor session using authenticated copied
observations/results and a local publication fence. Then add durable-service
grants, physical input, composed editor pixels, late-save/service-loss behavior,
cold recovery and complete cleanup to this single runtime. The actual combined
payload and kernel need their own fresh stack and control review. No launcher
entry or full Antimatter/Electron frontend is enabled by the admission probes.
