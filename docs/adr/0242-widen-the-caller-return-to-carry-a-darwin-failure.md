# ADR 0242 — Widen the caller return to carry a Darwin failure

- Status — Proposed; design only, no kernel change in this record
- Date — 2026-12-27
- Related decisions — [0053](0053-prove-a-supervised-userspace-syscall-veil.md), [0079](0079-reach-an-unchanged-linux-interpreter-service-boundary.md), [0240](0240-implement-restricted-foreign-abis-ourselves.md) and [0241](0241-admit-a-bounded-thin-mach-o-subset.md)

## Context

The veil completion returns one scalar. `returned_frame` in
`linux_loader_reply.rs` replaces the caller's accumulator and nothing else, the
kernel then reads the caller's frame back and compares all twenty-two
normalized registers against that expectation, and a mismatch fails hard with
`loader_reply_frame_effect`. That is a complete containment proof: the only
change a veil can make to its blocked caller is RAX, and the kernel proves it
rather than trusting it.

Linux needs nothing more. A Linux caller reads a negative return value as an
errno, so one register carries both the result and the failure.

Darwin does not work that way, and ADR 0241 recorded the consequence as a
tested predicate rather than a comment. A BSD call reports failure by setting
the **carry flag** and returning a *positive* errno; a caller executes `jc` or
`setc` in the instruction after `syscall`. Several BSD calls also return a
second value in RDX, which is how `fork` distinguishes parent from child and
how `pipe` returns both descriptors. Under the present completion, every BSD
failure and every two-value success is inexpressible. Delivering an errno
without the carry flag is not a partial answer but a wrong one: the caller reads
it as a success that happens to be a small number.

The limit is in the completion protocol, not in what a caller may hold. The
permitted user flags mask already admits the carry bit along with PF, AF, ZF,
SF, TF, IF, DF, OF, RF, AC and ID, so a Darwin caller may legitimately carry
it.

## Decision

Widen the return for the Darwin profile only, and keep the existing proof.

Add a Darwin-specific expected-frame function beside `returned_frame`, which
sets the accumulator, sets the second result register, and replaces **only bit
zero** of the caller's saved flags:

```
before.accumulator = result;
before.data = secondary;
before.flags = (before.flags & !carry_flag) | u64::from(carry);
```

Every other field, the other eleven permitted flag bits included, stays exactly
as the caller held it. The existing twenty-two-register comparison is then
unchanged and continues to prove that nothing else moved; widening the expected
frame widens the proof with it rather than weakening it. No new trust is placed
in the veil: it states a result, a second result and one bit, and the kernel
verifies the whole frame against precisely that.

Carry the widened reply on a separate native operation rather than by adding
fields to `complete_operation`. The Linux and Android proofs depend on the
existing operation's exact argument shape, and a profile that must not use the
wider form should be unable to name it. The carry argument admits zero and one
only; any other value is refused like any other malformed completion.

The kernel does not decide whether a Darwin call failed, or which errno is
true. It enforces that the reply names the request it closes, that the caller's
frame changes in exactly the three stated places, and that the flag written is
the carry bit and no other. Semantic truth stays in the veil, as under ADR
0053.

## Alternatives

- Letting the veil write the caller's flags word wholesale would let a
  compromised veil set TF, DF or AC on a caller that never had them, and would
  dissolve the containment property the frame comparison exists to prove. One
  bit is the whole of what Darwin needs.
- Encoding failure as a negative return, as Linux does, and letting the veil's
  own stub translate, cannot work: the stub is inside the foreign program,
  which is the thing being proven unchanged.
- Returning the carry bit through a side channel the caller polls would require
  modifying the foreign program, which is the one thing a binary ABI veil may
  not do.
- Widening `complete_operation` itself would require re-qualifying every Linux
  and Android completion against a changed argument shape for no benefit to
  either.

## Consequences

The Darwin profile gains the ability to answer a failing BSD call, which is
the precondition for running anything real: a program that cannot be told its
call failed does not get past its first probe. `dyld` in particular opens paths
that are expected to be absent.

Mach traps need none of this. They return `kern_return_t` in the accumulator
and leave flags alone, so the existing completion already serves them. The two
classes are deliberately modelled as different reply shapes rather than one
shape with an unused flag.

This record is the design and the authority for the change. It is not the
change: no kernel code is modified here, and the widening lands with the Darwin
profile that drives it, so that it arrives with a scenario proving it rather
than as unused scaffolding.

Nothing in the Linux or Android paths changes. `returned_frame` keeps its
present meaning and its present callers.
