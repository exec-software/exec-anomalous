# ADR 0204 — Protect the relocated libc pages

- Status — Accepted for the opt-in single-task loader proof
- Date — 2026-12-21
- Extends — [ADR 0203](0203-return-unavailable-for-the-loader-rseq-probe.md)

## Context

The interpreter requests read-only access to the first four pages of its
six-page private libc mapping after relocation. The original file no
longer describes the live bytes. Replacing those pages with a fresh copy
would discard the interpreter's changes. Protecting the whole allocation
would also prevent later writes to the two pages outside the requested
range. See the [GNU linker description of RELRO](https://sourceware.org/binutils/docs/ld/Options.html)
and the [Linux mprotect contract](https://man7.org/linux/man-pages/man2/mprotect.2.html).

## Decision

Keep scenario 17 at its unanswered call. In scenario 18 the Linux veil
accepts syscall 10 at sequence 22 after acknowledgement of sequence 21.
Require the exact arguments `0x100200000`, `16384` and `PROT_READ`.
The other three registers have no policy role.

Native operation 38 takes a held sequence, an aligned address and four
zero words. Its only effect at staging is to retain evidence for the
proposed four-page reduction. Require the same suspended frame, scheduler
authorization, closed service report, original private mapping and live
anonymous mapping at completion. Reject an early completion, a displaced
base, a duplicate stage and a completion without the stage token.

With the caller blocked and the independent veil root active, check both
mapping owners, their leases, all six translation paths and all 24,576
bytes. Clear only the writable bit on the first four leaf entries. Read
back each store and recheck the composition. Reload CR3 before admitting
the caller, under the existing single-processor exclusion with PCID and
global translations disabled. Verify the paths and bytes again, commit
the prepared scheduler reply and return zero in RAX. Preserve all other
saved registers.

Retain any Dirty bit acquired while the page was writable. Only Accessed
may grow on a protected page. If a store or verification is uncertain,
keep the caller blocked. For withdrawal, account for the verified prefix,
either outcome of the one uncertain store, and the untouched suffix.
An incomplete transition cannot qualify for execution.

## Evidence and limits

At the next held invocation, recheck the six paths and compare every
byte against the captured image before clearing the snapshot. Bind the
endpoints to the earlier mapping evidence. Verify both thread
registrations and release the owners under supervision.

This admits a single reduction on the retained private libc mapping.
Sequence 23 targets the executable's original mapping and remains
unanswered. Other ranges, permission increases, shared mappings and
cross-processor invalidation remain outside this decision.
