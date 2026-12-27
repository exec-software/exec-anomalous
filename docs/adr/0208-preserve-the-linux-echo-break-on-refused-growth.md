# ADR 0208 — Preserve the Linux echo break on refused growth

- Status — Accepted for the opt-in, pinned echo launch
- Date — 2026-12-21
- Extends — [ADR 0080](0080-resume-an-unchanged-linux-interpreter-after-a-userspace-reply.md) and [ADR 0207](0207-sample-monotonic-time-for-linux-echo.md)

## Context

The interpreter receives echo's initial break at call 1. After two clock
reads, libc asks for the break again. The launch has no service that can
extend that mapping. Returning a larger address would let libc use pages
the caller does not own. The [Linux system call](https://man7.org/linux/man-pages/man2/brk.2.html)
returns the current break when growth fails. Libc compares the result
with the requested end and chooses how to continue.

## Decision

Keep scenarios 21 through 24. Start two more clean lifetimes with the
same image, launch policy, arguments and stack. Each one must commit both
clock writes before it can answer the second break query.

- In scenario 25 the userspace Linux veil accepts call 29, `brk(0)`,
  after acknowledgement of 28. Return the original `0x4000a000` and
  suspend the next request.
- In scenario 26 also accept call 30, `brk(0x4002b000)`, after
  acknowledgement of 29. Refuse this specific 33-page extension by
  returning `0x4000a000` again. Leave call 31 suspended.

The veil checks the full sequence number, syscall number, address and
predecessor against the pinned policy. The remaining five argument
registers have no meaning for this syscall. The transcript still records
and checks their observed values.

Use the existing scalar completion path. The supervisor binds each reply
to the first result actually returned in that lifetime and to the current
invocation. Require the committed predecessor, the last clock delivery,
a closed file service and clear copy state. Save both frames and check
that only RAX changes. Neither reply copies bytes, creates a mapping
or changes the process break. No new native operation, authority or
stable format is introduced.

## Consequences

The last launch reaches libc's fallback request for a private, writable
1 MiB anonymous mapping. Record its full arguments and terminal frame,
verify peer progress and retire all three tasks. The caller receives no
result for that request. Preserve the separate `true` exit path.

Any future successful allocation needs owned, zero-filled backing,
a checked address range and teardown. The launch break can serve as the
current break only while it remains unchanged. General heap management,
standard output and a successful echo exit remain open.
