# Native editor replacement — 2026-10-04

## Scope and checkpoint

Continue from the qualified native/ELF document comparison at `997dfbc`.
Proposed [ADR 0058](../../docs/adr/0058-prove-native-editor-replacement-with-a-retained-document-service.md)
adds a native editor replacement proof while the same userspace RAM document
service stays alive. Implementation and qualification are in progress. This
log records focused native execution; the final regression matrix remains pending.

The new `native_relaunch_test` profile and separate
`anomalous-native-relaunch-client` fixture retain the native `int 0xf4`
personality, existing `ANDS` startup and document wire records, and the current
four-region mapping bounds. The previous native and ELF proof clients retain
their separate acceptance gates. This slice adds neither a filesystem nor
survival of service destruction or machine restart. Full Antimatter/Electron
and a corresponding ELF editor-replacement comparison remain separate work.

## Userspace policy foundation

Checkpoint `9e00128` adds a checked userspace editor-authority change and the
proposed lifecycle decision. The service accepts a successor only from its
trusted lifecycle path, checks the exact expected previous authority and a
strictly newer generation in the same task slot, then closes the old handle
without resetting the committed bytes, document version or handle-generation
namespace. Incoming document records cannot select a replacement authority.
Generation gaps are permitted because cancelled admissions can consume task
generations. Every failed policy preflight leaves the store unchanged.

All eighteen protocol/store/startup tests passed, including seven replacement
cases covering retained bytes, old authority/handles, lost save replies,
reassignment replay, exhausted counters and validated successor descriptors.
The monitored foundation scope peaked at 97,509,376 bytes, with no soft-limit,
hard-limit or OOM events. The host retained at least 22,839,169,024 bytes
available. These are focused host results, not the final native qualification.

## Native contract under construction

Every initial editor opens A (`const before = 1;`), saves and acknowledges B
(`const after = 1;`) at version two, then edits C (`const later = 1;`).
The three scenarios replace that editor after an orderly exit with C unsaved,
a fault while C's save remains queued before service delivery, or a fault after
the service commits C at version three but before the editor consumes its reply.
The first two replacements must open B/version two; the third must open
C/version three. A fresh open reconciles the surviving service's current state.
It does not acknowledge a lost request to the destroyed editor.

The replacement must reject an old handle, save D (`const newer = 1;`) using
its own fresh handle and request sequence, read it, close/reopen under another
handle generation and verify the exact bytes again. Separate copied routes
carry surfaces, input, document requests and replies. Expected wire bytes and
editor checkpoints are constructed independently in the host oracle.

The kernel maintenance interval runs on the original bootstrap stack, with
interrupts excluded and the runtime unpublished. The service remains the exact
logical current task within its lifecycle gate. Its private mappings, saved
frame and CPU image remain owned; only the editor is retired and rebuilt.
The controller checks service continuity before copying new lifecycle metadata
into its userspace arena. Userspace then changes the document-store authority.
A generation-specific acknowledgement gates execution of the replacement.

The planned native evidence includes retained cleanup after an injected stack
clear failure, cancellation/retry after failed preparation, and cancellation of
a committed but unadmitted replacement after an injected publication preflight
failure. This is not rollback after scheduler admission. The successful path
must restore the live pair's 66 frames/twelve leases after observing the
survivor's 33 frames/six leases, then reclaim every resource at final teardown.

## Validation and evidence

The first separate native client passed artifact inspection with 23,142 initialized
RX bytes, 4,224 initialized RW bytes and the unchanged 128-byte startup
descriptor at `0x801000`. Its full ELF SHA-256 is
`00d9fd0bdef3918de46f255d392f076743059cfc9d3ebade022c8577ea836a95`.
Checkpoint `a1247c3` retained that client. The first inspection correctly rejected a missing linker build script; adding
the vessel-specific script resolved that failure. Both attempt receipts are
retained. Six artifact mutation tests, the profile-selection test, all five
strict relaunch transcript tests and client clippy passed. The transcript
oracle independently enumerates 24 surfaces and 69 document packets across
122 ordered records; it does not derive expected bytes from a guest run.

The first TCG boot then exposed a client choreography error: the second edit
exhausted the bounded editor's single undo slot. A hardware breakpoint in the
unchanged image localized the panic to the service's second insertion. The
corrected stream explicitly undoes A-to-B after B is saved, selects A's old
word and inserts C. C therefore has buffer revision four while the service
remains at version two until a save commits. An added host regression checks
the next save's request, handle, base version and revision. All eighteen editor
contract tests pass.

Independent boundary review also found that service exit could dispatch the
replacement before route acknowledgement. Exit now rejects before any route,
task or scheduler mutation during that interval. Live service probes check
both yield and exit rejection before copying the descriptor. These repairs
preserve the three recovery outcomes and the independent packet oracle.

The corrected client has 23,334 initialized RX bytes and full ELF SHA-256
`6e550599d6d722aca9dc024cf1e49bfea682393f2a02b5ba1c3555a86a6a2546`.
The candidate kernel SHA-256 is
`6903139bc55ba9ab43b0e09910d4693f80eb751aa86e85cdaffa96ee472a7e27`.
All three scenarios pass TCG at 96 MiB and 320 MiB, plus a separate capture.
The exact counters are 292/293/303 calls, 47/47/49 cooperative switches and
99/100/104 arena copies. Each case observes eight unchanged service snapshots
and reclaims all resources. KVM and the complete regression matrix are pending.

Compiler and QEMU work is serialized by the parent with two compiler jobs and
one test thread. The existing limits remain `MemoryHigh=4G`, `MemoryMax=6G`
and `MemorySwapMax=512M`; two-second monitoring stops the active job for a new
OOM event or host available memory below 4 GiB.

Working receipts are under
`/home/nathan/Documents/Codex/2026-10-03/let/work/native-relaunch/`, including the
source baseline, `protocol-foundation-results.json` and its memory summary.
The final matrix is planned as the preceding 48 checks plus the new native
relaunch TCG and KVM runs, followed by both development-image restorations.
Artifact identities, emitted-code bounds, strict transcript counts, final
captures and complete memory results will be recorded after qualification.

Commands are `make native-relaunch-inspect`, `make native-relaunch-image`
and `make native-relaunch-smoke`.
