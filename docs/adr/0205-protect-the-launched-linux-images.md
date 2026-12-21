# ADR 0205 — Protect the launched Linux images

- Status — Accepted for the opt-in single-task loader proof
- Date — 2026-12-21
- Extends — [ADR 0204](0204-protect-the-relocated-libc-pages.md)

## Context

After relocating libc, the interpreter asks to remove write access from
parts of the executable and its own image. The original launch owns these
pages directly. Its page-table walks, copy checks and final fingerprint
must agree about each permission change while both later mappings are live.

## Decision

Keep each earlier stopping point as a separate scenario. The Linux veil
admits only syscall 10 with the preceding reply acknowledged, the exact
range below and `PROT_READ`. The native operations take the held sequence,
the aligned base and four zero words. Length and ownership come from the
selected operation and the retained launch plan.

| Scenario | Sequence | Native operation | Original RW/NX region | Pages losing write access |
| --- | --- | --- | --- | --- |
| 19 | 23 | 39 | Two pages at `0x40005000` | First page |
| 20 | 24 | 40 | Four pages at `0x60036000` | First two pages |

Require the libc reduction for both operations and the executable
reduction for the second. Check the exact suspended caller, its prepared
reply, the independent veil root, both live mapping owners and the
complete translation paths. Compare every byte of the affected launch
region before and immediately after the change. Clear only the writable
bit in each selected leaf. Read back the stores, reload CR3 under the
exclusion rules of ADR 0204 and verify the composed mapping again before
returning zero. Preserve the remaining saved registers.

Retain the original leaf words, the length of the verified prefix and
the position of any store with an uncertain outcome. Block execution
and copying while a change is incomplete. Accept only the original or
reduced value at that one position during recovery. Preserve Dirty
history and allow only Accessed to grow on a protected leaf.

## Retirement and evidence

At the next held request check every path again. Compare the entire
six-page libc and two-page executable snapshots in these scenarios.
The interpreter can update its two writable pages after it resumes.
Compare its first two pages byte for byte at retirement. All three
interpreter digests cover this same 8 KiB prefix. Its event reports
16 KiB checked across commit and 8 KiB checked at retirement. Clear the
snapshots and scratch space before releasing any owner.

After all three tasks are terminal on the bootstrap root, detach the
anonymous mapping and revoke resumption. Restore the interpreter first,
then the executable, retaining hardware history and rechecking the libc
mapping. Invalidate translations and verify the original launch tree
before releasing the backing frames. No returning caller receives a
permission increase.

The verifier binds each event to its preceding and following requests,
the original regions and the exact reply frames. Scenario 20 stops at
the first observed libc stack-limit query. This decision grants no
general permission service, limit update or Linux exit behavior.
