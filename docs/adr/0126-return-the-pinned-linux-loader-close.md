# ADR 0126: Return the pinned Linux loader descriptor close

- Status: Accepted for the bounded loader proof
- Date: 2026-11-27
- Builds on: ADRs 0079 and 0125
- Scope: Default-off Linux loader entry proof

## Context

After the [anonymous mapping reply](0125-return-the-pinned-linux-anonymous-mapping.md),
the pinned glibc interpreter requests `close(3)` at sequence 16. The
userspace descriptor still names the sealed libc source at sequential
offset 832. The kernel independently owns the published mapping and
its retained backing through caller retirement.

## Decision

Use the existing file service in the Linux veil to resolve descriptor 3
against the authorized caller, the retained generation and the pinned
file snapshot. Require the acknowledged sequence-15 mapping before
admitting the new close. Publish the success result through the existing
scalar completion operation with value zero and an empty copy payload.

Exercise a rejected publication through the same descriptor transaction.
Verify that the report and file snapshot still describe the live
descriptor before retrying. The accepted completion consumes the actual
prepared scheduler reply and changes only RAX. When the veil resumes on
the next request, the success receipt lets the file service remove the
descriptor and advance its watermark before handling that request.
The caller's mapped pages remain under the existing mapping owner.

Keep the twelve earlier loader lifetimes and add a thirteenth. Record
the next invocation under the same caller identity and leave it pending
until inspected retirement. Verify the descriptor is closed, the
retained source and mapping are intact, and resources are recovered.

## Consequences

The loader can close the descriptor used to build its libc mapping.
The extension uses the existing descriptor and native reply
formats. General Linux descriptor handling and later startup remain
separate work.

## Evidence

All four loader boots return zero for `close(3)` and capture the same
pending request 17, `mmap(0, 8192, 3, 0x22, 0xffffffff, 0)`. The descriptor
and mapping observations agree across TCG and KVM at 96 and 320 MiB.
The [Pinned Loader Close Log](../../notebook/Development/2026-11-26%20Pinned%20Loader%20Close%20Log.md)
records the ownership proof, qualifier retries, and remaining startup boundary.
