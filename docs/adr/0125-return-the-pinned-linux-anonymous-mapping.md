# ADR 0125: Return the pinned Linux anonymous mapping

- Status: Accepted for the bounded loader proof
- Date: 2026-11-26
- Builds on: ADRs 0122, 0123 and 0124
- Scope: Default-off Linux loader entry proof

## Context

The pinned glibc interpreter requests
`mmap(0x100206000, 0xcd90, 3, 0x32, 0xffffffff, 0)` at sequence 15
after the [private writable mapping reply](0122-return-the-pinned-linux-writable-mapping.md).
The reservation covers all thirteen rounded pages. The first two still
have read-only file-backed leaves and the other eleven are absent.
The preceding six writable pages can already contain loader changes.
The [controlled graft proof](0124-publish-and-withdraw-a-zero-backed-graft.md)
qualifies publication and withdrawal using this layout.

## Decision

Keep Linux request recognition in the userspace veil. Require the exact
invocation, the live descriptor and immutable source binding, and the
acknowledged executable, read-only and writable mapping history.
Native operation 34 stages a private copy of the experimental 96-byte
request. Copy refusal, malformed metadata and replay leave the pending
caller in place. The veil clears its scratch after each attempt.

Complete the mapping through the existing native reply operation.
The owned mapping transaction authenticates the retained source,
prior writable reply, and full saved caller frame under the actual
prepared scheduler reply. Acquire fresh data for all thirteen pages
and snapshot the six earlier writable pages before changing leaves.
Verify the rounded allocation is zero, the earlier bytes match the
snapshot, and the sealed file source and other destination bytes
retain their contents. Publish the new writable, non-executable leaves
under the existing owner and verify the effective paths before letting
the caller resume. Change only RAX to return the base. Withdraw and
invalidate the installed mapping before scrubbing and reclaiming the
private table, fresh data and snapshot storage.

Keep the eleven earlier loader lifetimes and add a twelfth. In the new
lifetime record the interpreter's actual next invocation and leave
it pending until inspected retirement. Keep the controlled writable
and zero-backed proofs as separate regressions.

## Consequences

The bounded loader path gains anonymous backing for the remainder of
the pinned libc writable segment. Future Linux invocation handling,
general anonymous allocation, dynamic startup and main application
execution remain separate work.

## Evidence

The unchanged interpreter resumes and reaches `close(3)` at sequence 16.
The invocation is recorded and the descriptor remains open through the
pending observation. The Linux, controlled zero and controlled writable
profiles pass TCG and KVM at 96 and 320 MiB. The
[Pinned Anonymous Mapping Log](../../notebook/Development/2026-11-26%20Pinned%20Anonymous%20Mapping%20Log.md)
records the exact mapping, stack measurements, and cleanup evidence.
