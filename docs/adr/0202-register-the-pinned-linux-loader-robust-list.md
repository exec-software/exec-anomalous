# ADR 0202 — Register the pinned Linux loader's robust list

- Status — Accepted for the opt-in single-task loader proof
- Date — 2026-12-21
- Extends — [ADR 0130](0130-return-the-pinned-linux-loader-tid.md)

## Context

After the interpreter receives its task ID, it calls
`set_robust_list(0x140001460, 24)`. The head and the registered TID word
are distinct objects on the same private page. Linux records the location
per thread. Userspace maintains the list, and the kernel can use it when
a thread dies while holding locks.
[Linux system call manual](https://man7.org/linux/man-pages/man2/get_robust_list.2.html) ·
[Linux robust futex ABI](https://docs.kernel.org/locking/robust-futex-ABI.html)

## Decision

The Linux veil accepts syscall 273 at sequence 20 only after the
acknowledged TID reply. It checks the full pointer and length and
proposes a zero result. The four unused syscall registers are opaque.

In the loader proof, native operation 37 takes the held sequence, the
head address and four zero words. Require an eight-byte-aligned 24-byte
span wholly in one writable, non-executable caller page. Bind the span to
the first argument of the held invocation. Require the same live mapping
and page as the TID word, with no overlap. The kernel observes only the
fixed span and never follows pointers in it.

Use the same staged registration and sealed reply path for both objects.
An early completion, an out-of-range proposal, a duplicate proposal and
a completion without the matching stage token must preserve the request
and suspended frame. Recheck the owner, bytes and scheduler authorization
before committing. Only RAX changes in the caller frame. While the next
invocation is held, recheck both registrations, record their final values
and retire them before reclaiming the private pages.

## Evidence and limits

Scenario 15 still stops at the unanswered registration. Scenario 16
returns zero and records the next real invocation. The transcript verifier
expects an empty self-linked head, a signed futex offset of −32 and a
null pending operation at staging, commit and retirement. These values
describe the pinned interpreter. They impose no general rule on list
contents.

Sequence 21 is `rseq(0x140001aa0, 32, 0, 0x53053053)`. It remains
suspended through supervised retirement. Walking a list, handling owner
death, waking waiters, supporting more threads and entering the executable
all remain separate work.
