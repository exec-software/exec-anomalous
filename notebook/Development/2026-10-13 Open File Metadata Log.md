# Open-file metadata — 2026-10-13

Continue from `4caaf9a`: the unchanged Linux interpreter reads libc's program
headers, then requests `fstat(fd=3, statbuf=0x7fff0000ef80)`, syscall 5, at return
RIP `0x600294bb`. [ADR 0089](../../docs/adr/0089-publish-open-file-metadata-through-the-linux-veil.md)
records the bounded implementation and explicit virtual-file metadata policy.
Qualification is pending.

Evidence is retained at
`/home/nathan/Documents/Codex/2026-10-03/let/work/linux-fstat`.
The runner is byte-identical to the preceding guard, SHA-256
`19e3b5388e9f14624a8faaf726a941f1f816b1fcab75f5a92531802afc0a0d0a`.
This task serializes builds, tests, binary analyses and VMs with one Cargo job,
one test thread, 4 GiB soft/6 GiB hard scope limits, 512 MiB maximum scope swap,
the existing host/ancestor pressure thresholds and a 30-second quiet window.
HAG released its previous quiet window before this work began.

## Implementation

The portable metadata callback receives only retained object/version/length
information. It shares the existing publication guard: acknowledgement commits
the sequence without changing the descriptor; rejection preserves state; unknown
outcome or unwinding fences. Four new portable tests exercise retained snapshot
identity, interleaved reads, all handle/owner/sequence failures, publication
failure and an unsigned maximum length without provider I/O.

The Linux adapter explicitly writes 144 bytes in the existing 4 KiB scratch,
including zero padding. Its logical object identity is now separate from the
native source grant. Existing native operations stage those bytes and return
Linux result zero, with copied length 144 in the delayed acknowledgement.
Private scratch is wiped after the callback ends, or by owned fault cleanup.

The kernel proof now retains three independent journals and admits them by the
actual sealed sequence. A first before-witness is copied through scratch before
changing journal selection. Source reads remain optional for generic copyout.
Independent source review caught an already-staged duplicate admission that
would otherwise trigger a fatal diagnostic; the candidate helper now rejects it.
Previous committed journals, including rejection counters, remain immutable.

Seven lifetimes add metadata stage and unknown-local-result faults to the five
existing cases. Two pre-admission rejection probes exercise an invalid first
destination and premature completion before the metadata journal exists.
The host oracle independently decodes all fields/padding and checks every byte,
saved frame, source tuple and portable offset/watermark. It cannot accept fstat
as a normal terminal stop. Three new oracle tests mutate every metadata byte,
forge matching staged/readback bytes, and confuse result zero with length 144.

The host per-boot deadline is 180 seconds for seven complete source imports and
lifetimes, up from 120 seconds for five. Guest execution and memory budgets are
unchanged. No old emitted addresses or review decisions qualify the new image.

## Focused qualification

`focused-v1` passed all ten jobs: formatting, a 488-file source freeze, 76
protocol tests, 376 host tests, 611 kernel tests, three strict lint targets,
image build and artifact capture. Its final source freeze has SHA-256
`a71ce1a2e38d4df4fabeff865cb8e74a7175acfd644561f502e00ac37961ea6e`.

`analysis-v1` captured the fresh kernel inventory and passed the native
structural review. All 3,587 native instructions were checked against the ELF;
53 sized functions contain no indirect transfers, recursive cycles or dynamic
stack adjustment. Maximum native stack use is 3,200/8,192 bytes, leaving 4,992.
Fresh owner and independent native instruction reviews found no issue; their
current anchors bind the new source freeze and emitted bytes. The owner
finalizer and kernel closure/semantic checks remain pending guarded execution.
The independent receipt explicitly leaves kernel rejection inertness and actual
caller/resource observations to separate physical qualification.

The focused image is
`4fe56cbeb2669c996cc2f30ba9f20a6c826ae11c201b438f222eaccdbba80e59`;
kernel ELF is
`9c0089306120615f15f68431fdf6672d2ec4c2e7a14f9451362c0c8b60c07f0c`;
native ELF is
`eee3ce9df624b87a2d66d4be4bb39e7f8a5d7a94b2bb79a5517de002195547ec`.
QEMU logs copied into the build-only capture predate this increment and are not
physical qualification. No ordinary guest has run from the new image yet.

HAG requested a new quiet window after the inventory scope. Further heavy
execution is held while the agents perform read-only review.

## Open work

Fresh emitted review, TCG/KVM at 96/320 MiB, source
provisioning refusals, VirtualBox, all required/affected checks, exact development
baseline comparison and final memory audit must precede acceptance. The next
actual unsupported request has not yet been observed.
