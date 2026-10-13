# Native file replies — 2026-10-13

## Scope and starting point

Continue the unchanged Linux Antimatter direction by joining the bounded file
backend to real Linux loader requests. Start from clean, pushed main
`76a18ee9152e21e6c9d8be460aebc70acfb96d1d`. The previous guest proof supplied three
startup replies and read libc into the native veil, then retired at the fourth
request. It did not return a successful Linux file open or read.

[ADR 0087](../../docs/adr/0087-return-native-file-service-replies-to-the-linux-loader.md)
records the proposed integration and containment contract. This log is in
progress; implementation and qualification results are not yet accepted.

## Evidence and memory policy

Fresh evidence is retained outside the repository at
`/home/nathan/Documents/Codex/2026-10-03/let/work/linux-file-replies`.
Earlier completed evidence directories are unchanged. The initial host sample
reported zero OOM kills and zero memory PSI averages. The retained guard is
byte-identical to the previous checkpoint, SHA-256
`19e3b5388e9f14624a8faaf726a941f1f816b1fcab75f5a92531802afc0a0d0a`.

Builds and VM jobs run serially with one Cargo job and one test thread, under
MemoryHigh 4 GiB, MemoryMax 6 GiB and MemorySwapMax 512 MiB. The guard requires
30 quiet seconds, retains a 4 GiB host-available floor, observes host and all
cgroup ancestor pressure domains, and stops at the existing pressure thresholds.
Failed attempts remain separate evidence. Fresh emitted review must precede
the first guest boot of the changed kernel and native service.

## Implementation observations

The synchronous portable publication callback can remain suspended inside the
native reply operation until the unchanged caller issues its next syscall.
This preserves the existing service transaction model. The delayed exact
acknowledgement precedes local descriptor/offset commit and the next request's
dispatch. An uncertain local result fences the service and retires the dependent
caller without replaying the already accepted reply.

The expanded transcript and copyout witnesses belong in kernel BSS. Returning
them by value would consume the limited remaining bootstrap stack reserve.
Native userspace reuses its existing 4 KiB source buffer; physical erasure after
abort belongs to the manager because Rust destructors do not run on a native
fault. Normal native returns add explicit volatile erasure outside the borrowed
publication slice's lifetime.

## Qualification

The first frozen build passed focused component checks and fresh native/kernel
emitted reviews. Its first ordinary TCG boot failed qualification after five
actual syscalls, while the independent peer and complete owned cleanup passed.
No open/read success is inferred from that failure. The original failed scope
and a separate hardware-breakpoint diagnostic of the same retained image remain
in `physical-tcg-v1` and `held-debug-v1`.

The diagnostic showed that the fourth call opened an absent hwcaps candidate,
then the fifth call queried its directory with a trailing slash. Canonical
portable lookup rejected the slash form, and the Linux adapter retired it as
unsupported. This is Linux path translation work: the complete immutable
namespace can prove that missing directory absent without fabricating metadata
for present directories. Failure diagnostics now emit the actual trace after
cleanup, explicitly marked unqualified, so later gaps remain attributable.

The corrected `focused-v3` build passed 66 protocol, 369 host and 611 kernel
unit tests, lints and fresh emitted review. Its ordinary TCG96 run recorded the
first successful Linux open and read: fd 3, 832 bytes from libc offset zero,
with staged and actual caller bytes matching the pinned source prefix. The
normal scenario reached the next unsupported request, syscall 17,
`pread64(fd=3, count=840, offset=64)`, after eight calls and seven returns.

That complete three-lifetime run still failed: scenario 1 attempted to reuse
the boot-wide one-shot PIT rearm operation. `physical-tcg-v2-failure` retains the
actual partial transcript; it is not a qualified three-scenario pass. The
correction rearms only on the first lifetime and leaves the running PIT cadence
and monotonic boot timebase intact thereafter. Every new lifetime is fully
staged before user entry; this proof's timer authenticates and restores the
same task rather than rescheduling or charging a quantum. No shared interrupt
API or one-shot latch is weakened.

The final `focused-v4` build passed 611 kernel tests, strict kernel lint and
fresh exact-image review. Native ELF and deployment bytes remain identical to
v3; only the kernel runtime changed. The final 488-file source freeze is
`source-freeze-v4.json`. Static review closed 238 reachable kernel functions
with no unresolved transfer or cycle. Bootstrap use is 37,200/65,536 bytes,
leaving 28,336 bytes against the required 16 KiB reserve. Gate/syscall peak is
5,424 bytes, full recoverable fault 5,328 and timer 3,312, including entry
frames. Native stack remains 2,696/8,192 bytes.

`physical-tcg-v3` passed at 96/320 MiB with the exact reviewed image. Each
72-record transcript contains three fresh service incarnations and complete
ownership restoration between lifetimes:

| Scenario | Linux calls / returns | Native calls | Delivery | Portable state |
| --- | --- | --- | --- | --- |
| Normal | 8 / 7 | 772 | 832 bytes committed | fd 3, offset 832, unfenced |
| Fault after stage | 7 / 6 | 768 | 832 bytes staged, caller unchanged | offset 0, no read commit |
| Unknown local publication outcome | 8 / 7 | 769 | 832 bytes already committed | prior service watermark 6, handles cleared, fenced |

Each lifetime separately rechecks the full 2,190,608-byte source, then performs
one bounded 832-byte service read, eight inert rejected stage probes and four
inert rejected completion probes. Stage and actual caller bytes match the exact
libc prefix. Faults are at the two retained UD2 symbols, `0x400054` and
`0x400056`; they retire the dependent pair, erase private/staged state and let
the independent peer complete. The third scenario deliberately injects an
unknown *local* publication result after a valid physical acknowledgement; it
does not claim a malformed kernel acknowledgement was delivered.

`physical-kvm-v1` also passed at 96/320 MiB. All four boots used the identical
reviewed kernel/image and pinned native, plan and source bytes. The independent
host oracle accepted every complete transcript, including actual saved frames,
copyout bytes, descriptor state, fault addresses and restored ownership.

Final image SHA-256:
`e4d7b2992ee07851c24dd9e7f38528144e9c86bec44aaf7a79160495d17632e4`.
Kernel ELF SHA-256:
`401c70c7e711c1e1919e521fb5732d6cfc3d2f4b01c0e3cdfb1212e0c9549e02`.
Native ELF SHA-256:
`44190f390b08559293a36f56bd7be42e57538240f7bf15901c9f888562e70669`.

This tested implementation is being checkpointed before completing negative
provisioning, VirtualBox and the full required/affected regression matrix.
Acceptance and those remaining results are still pending.
