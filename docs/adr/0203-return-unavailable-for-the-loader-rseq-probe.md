# ADR 0203 — Return an unavailable result for the loader's rseq probe

- Status — Accepted for the opt-in single-task loader proof
- Date — 2026-12-21
- Extends — [ADR 0202](0202-register-the-pinned-linux-loader-robust-list.md)

## Context

The interpreter next requests a per-thread restartable sequences area.
A successful registration would require ongoing kernel support for that
area. The Linux veil currently has no such service.
[Linux restartable sequences documentation](https://docs.kernel.org/userspace-api/rseq.html)

A supervised stop and a returned error can both have the same recorded
result bits. Only one of them allows the interpreter to run its fallback.

## Decision

Keep scenario 16 as the stop at request 21. In scenario 17, the userspace
veil answers the pinned `rseq(0x140001aa0, 32, 0, 0x53053053)` probe with
`-ENOSYS` after the acknowledged robust-list registration. Check the
number, sequence, full pointer and exact size. Interpret the flags and
signature as 32-bit values. The remaining registers have no policy role.
There is no new native operation or general rule for unknown syscalls.

Use the existing scalar reply. Require the suspended caller, the
registration's successor authorization, the closed descriptor report
and empty copy state. Refuse staged data and a nonzero token. Commit
under the scheduler's prepared reply with the full error value in RAX.
This creates no registration and writes no user memory.

Require a new held invocation with the same FS base and a fresh
correlation before retiring the TID word and robust-list head. Retain
the previous checks on both objects and their private page.

## Evidence and limits

Verify a real return to the caller, a committed reply with no copied
bytes, and an unchanged saved frame except for RAX. The interpreter
then issues `mprotect(0x100200000, 16384, PROT_READ)` at sequence 22.
That invocation remains pending. The guest has yet to change those
permissions, reach the executable's entry point or perform Linux exit.
