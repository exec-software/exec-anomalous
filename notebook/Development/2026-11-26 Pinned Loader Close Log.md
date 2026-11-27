# Pinned Linux loader close — 2026-11-26 to 2026-11-27

## Observed loader boundary

The isolated checkout started at `056d863daa3d3df126ffd7e345e6ec789b410ad8`.
The pinned `true`, interpreter and libc inputs match the preceding
anonymous mapping proof. The thirteen-lifetime profile preserves the twelve
earlier lifetimes and then answers sequence 16. The unchanged interpreter
issues `close(3)` at `0x60025a29` and receives zero in RAX with the other
saved words preserved. [ADR 0126](../../docs/adr/0126-return-the-pinned-linux-loader-close.md)
records the scope.

The next invocation comes from the unchanged interpreter at `0x60025d2a`.
Sequence 17 is `mmap(0, 8192, 3, 0x22, 0xffffffff, 0)`. It asks for
8 KiB of private anonymous read/write memory and leaves the address to
the OS. The proof captures the whole invocation while it is pending.
Main `true` entry and Linux exit remain open.

## Descriptor and mapping evidence

The live descriptor report has descriptor 3, generation 1, offset 832,
and file-service watermark 10 after the anonymous mapping was acknowledged.
A deliberately incorrect scalar publication is refused. The veil checks
that the service still reports the same file snapshot, descriptor and offset.
The successful reply uses the existing scheduler handoff and changes only
RAX. On the next entry, the file service has watermark 16, no open descriptor
and no fencing. A raw lookup fails with `bad_descriptor` and the retained
generation-bound handle fails with `stale_handle`.

The kernel verifies the same caller and retained mapping roots, immutable
source hash and complete tree before the close and through terminal
inspection. It withdraws and reclaims the mapping during retirement.
The final Linux lifetime records 17 invocations, 16 replies, 900 native
calls and 23 caller context queries.

## Build and boot observations

Sharing repeated report and context checks reduces the release veil to
32,697 bytes in its eight-page executable interval. The initial link
measured 33,289 bytes against a 32,768-byte cap. The exact emitted native
stack depth is 5,160 of 8,192 bytes. The resolved kernel paths include
the new close inspection and use their assigned stack budgets.

The first integrated boot reached request 17 and stopped when the test
expected a numeric descriptor error for a retained handle. The corrected
veil checks the existing stale-handle result and the next boot runs
through terminal retirement. A concurrent verifier held the shared xtask
artifact lock during the first final build. The standalone rebuild
matches the successful integration image and input bytes exactly.

The controlled zero and writable boot images and loadable kernel bytes
match the preceding checkpoint byte for byte. The final saved control
ELFs include a small change in nonloaded bytes.

The first full matrix passed both TCG sizes and the 96 MiB KVM loader
boot. The 320 MiB KVM loader boot hit the combined 10,000-entry
watchdog in scenario 8. That watchdog counted timer delivery and
synchronous loader entries together. The revised proof keeps the
10,000-entry cumulative synchronous bound and a separate 10,000-interrupt
bound on consecutive timer entries without synchronous progress.
Total entries still reconcile with returns. The regression tests cover
synchronous exhaustion despite interleaved timers and progress across
more than 10,000 total entries.

The first rebuilt KVM attempt cleared scenario 8 and reached scenario 10
before the 660-second host timeout. The harness retained that log and
retried the two RAM sizes in parallel with a 960-second host cap. The
two loader boots completed in 621.35 and 627.07 seconds.

Evidence is retained in
`/home/nathan/Documents/Codex/2026-09-26/l/work/linux-close-reply-2026-11-26`.
It includes the rejected first boot, pinned fixtures, the packaged images
and Linux, zero-backed and writable guest transcripts.

## Guest qualification

The final Linux loader, controlled zero-backed and controlled writable
profiles complete twelve boots across TCG and KVM at 96 and 320 MiB.
All captures pass the strict and independent transcript checks. The
independent audit covers 52 loader lifetimes and 20 controlled lifetimes.
It also rejects twelve deliberate changes to each new loader capture.
All 479 xtask tests and both entry-budget regression tests pass.

The VirtualBox device refused access for the current account. The guest
matrix uses QEMU with TCG and KVM.

## Checkpoint

All 22 repository targets pass, including the required smoke tests, the
normal exclusion check and the direct `make linux-loader-entry-smoke`
test at both RAM sizes. The final audit checks the 819-file source
freeze, the exact packaged images and inputs, the strict and independent
transcripts, and preservation of the original checkout.
`qualification/committed-local-checkpoint.json` in the run directory
records the local result.
