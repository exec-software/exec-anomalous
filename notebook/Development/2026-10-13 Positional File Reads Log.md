# Positional file reads — 2026-10-13

Continue from `2929b37`: the existing Linux interpreter opens libc and reads
832 bytes, then requests `pread64(fd=3, count=840, offset=64)`. The next slice
implements this request through the existing native source/stage/reply path.
[ADR 0088](../../docs/adr/0088-read-linux-files-without-advancing-descriptor-offsets.md)
records the bounded scope. Qualification is pending.

Evidence is retained at
`/home/nathan/Documents/Codex/2026-10-03/let/work/linux-pread`.
The runner is byte-identical to the preceding guard: SHA-256
`19e3b5388e9f14624a8faaf726a941f1f816b1fcab75f5a92531802afc0a0d0a`.
Builds, tests, binary analysis and VMs run serially with one Cargo job and one
test thread, 4 GiB soft/6 GiB hard scope limits, 512 MiB maximum scope swap,
the existing host/ancestor PSI thresholds and a 30-second quiet window.

## Implementation

The portable service now exposes positional reads through both byte-slice and
bounded-source APIs. Explicit source offset and committed descriptor offset are
separate values in one shared read plan. Success advances only the request
watermark; known rejection leaves state intact, and uncertain publication fences
the service. Host tests exercise interleaved sequential/positional reads, wide
offsets, EOF/zero requests, source errors, identity/sequence/handle rejection,
publication failure and unwinding.

The native adapter admits nonnegative signed Linux offsets and uses the existing
authenticated source and staged publication gates. The kernel retains two
independent BSS delivery journals; each source extent is admitted before I/O and
each caller baseline is captured before its rejection probes. Earlier journals
remain immutable after the next one is selected.

Five fresh lifetimes preserve the existing read fault cases and add faults after
positional staging and after accepted positional delivery with an injected unknown
local outcome. The independent host oracle checks both actual byte ranges and
descriptor state, and cannot qualify a supported read as the terminal operation.

## Retained attempts

`focused-v1` stopped at a new test callback's lifetime inference error. An
explicit `publication<'_>` callback parameter fixed the shared slice/scratch
test and native callback. `focused-v2` then passed all ten jobs: 72 protocol
tests, 373 host tests, 611 kernel tests, strict lint and the image build.

`analysis-v1` generated the kernel inventory but rejected the native artifact:
the compiler lowered the four fault-mode match arms into an indirect jump
table. The native proof previously required direct control flow. An explicit
validated parity branch preserves that constraint without relaxing the checker.
No guest ran from either rejected attempt. The rebuild and fresh review remain
separate retained evidence.

`focused-v3` passed formatting, a fresh 488-file source freeze, native/kernel
lint, image build and capture. Only the native fault selector changed since the
complete focused tests. `analysis-v2`, `native-review-v1`, `analysis-v3` and
`kernel-review-v1` passed fresh structural, instruction, control and stack
reviews. A separate native cross-review found no issue. Native stack use is
3,192/8,192 bytes; kernel bootstrap use is 37,200/65,536 bytes with 28,336 bytes
remaining, and the largest privileged path is 5,424/16,384 bytes including entry
allowance. Full recoverable fault and teardown paths are included.

`physical-tcg-v1` passed at 96/320 MiB with identical reviewed image/source
bytes. Both ordinary boots emit 123 records over five fresh lifetimes. The normal
run opens fd 3, reads 832 bytes, receives 840 bytes from source offset 64 through
`pread64`, and reaches the actual next syscall 5, `fstat(fd=3)`. There are nine
calls and eight Linux returns; sequential offset stays 832 and the service
watermark advances to 8. The final unsupported request is retired without a
Linux return or exit.

| Scenario | Calls / returns | Native calls | Context queries | Final local state |
| --- | --- | --- | --- | --- |
| Normal read and pread | 9 / 8 | 790 | 8 | offset 832, watermark 8, unfenced |
| Read fault after stage | 7 / 6 | 768 | 5 | offset 0, watermark 6, caller unchanged |
| Read unknown local result | 8 / 7 | 769 | 5 | watermark 6, handles revoked, fenced |
| Pread fault after stage | 8 / 7 | 786 | 7 | offset 832, watermark 7, pread caller bytes unchanged |
| Pread unknown local result | 9 / 8 | 787 | 7 | watermark 7, handles revoked, fenced |

The unknown-result cases inject uncertainty locally after an exact valid
physical acknowledgement. They do not claim a malformed kernel reply. Each
nonempty delivery has eight rejected stage probes and four rejected completion
probes; source offsets and actual caller bytes are checked independently against
the retained libc. The independent peer completes and resources are restored in
all five lifetimes.

`physical-kvm-v1` reached four completed lifetimes (98 retained records), then
hit the old 60-second per-boot harness deadline during the fifth lifetime. The
partial output remains a failed attempt, not a five-lifetime qualification.
The test previously ran three lifetimes; its host deadline is now 120 seconds
for five complete source imports and service runs. The memory guard and guest
execution budgets are unchanged.

`focused-v4` rechecked all 373 host tests, formatting, host lint and the image
build. The 488-file final source freeze differs only in the host deadline and
its comment. `deadline-review-v1.receipt.json` binds that exact source change
and all 14 unchanged guest artifacts to the existing emitted reviews.

`physical-tcg-v2` and `physical-kvm-v2` then passed at both 96/320 MiB under the
final harness, with all five lifetimes and 123 records per boot. Their captured
guest artifacts match the reviewed bytes exactly. The independent physical
crosscheck passed all four transcripts, including exact source ranges, caller
bytes and full saved frames. A separate KVM review found no issue: scenario
records match TCG apart from the reported CPU vendor. The libc program-header
range `[64, 904)` has SHA-256
`74edaf260a7f17bbc93c8afe7f840fda2aff75c9807a65ef22c570f8766a7c58`.
The actual next request is `fstat(fd=3, statbuf=0x7fff0000ef80)`, syscall 5,
at return RIP `0x600294bb`. It remains suspended without a Linux return.

## Open work

Source provisioning refusals, VirtualBox capability result, all required/affected
checks, baseline image comparison and a final memory audit must precede
acceptance. The tested implementation is ready for a checkpoint commit while
those broader qualifications run.
Neither libc mapping/startup, completion of `true` nor Antimatter launch is claimed.
