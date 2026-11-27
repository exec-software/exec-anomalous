# ADR 0122: Return the pinned Linux writable mapping

- Status: Accepted for the bounded loader and controlled proofs
- Date: 2026-11-21
- Builds on: ADRs 0073, 0097, 0120 and 0121
- Scope: Default-off loader and controlled source-mapping proofs

## Context

After the read-only reply in [ADR 0121](0121-return-the-pinned-linux-read-only-mapping.md),
the unchanged glibc interpreter asks for
`mmap(0x100200000, 0x6000, 3, 0x812, 3, 0x1ff000)`. Within the retained
libc mapping, the six destination pages begin at offset `0x200000`. The
corresponding sealed file bytes begin one page earlier, at `0x1ff000`.
The two intervals differ in 10,267 bytes. A permission-only change
would expose the wrong bytes to the caller.

## Decision

Bring forward the retained writable adapter and its controlled proof.
The Linux veil recognizes the exact request against the existing
descriptor, immutable file binding, acknowledged read-only request and
retained executable predecessor. Native operation 32 stages the
experimental 96-byte request in private scratch and clears the scratch
before returning. Staging leaves the pending caller and mapping unchanged.

Native request decoding treats the sealed source offset and the private
destination offset independently. Each interval must contain complete
initialized pages. The destination must lie outside the executable
interval. The activation owner authenticates the complete caller frame,
the earlier mapping and source, and the fresh prepared scheduler reply
before fencing use. It detaches and invalidates the caller's retained
mapping, copies the shifted bytes from the independent sealed source
into the existing private destination, and reads them back. The
transaction can change the writable leaves only after this verification.
Matching offsets retain the permission-only path.

Verify the complete page-table composition, pristine file source,
initialized destination and zero slack before the sealed reply. Publish
and invalidate the mapping, return its base in RAX and verify the
other saved frame words. Read, execute and dirty permissions follow
the retained mapping history. After admission, only the destination
interval can diverge from its initial contents. A failed physical effect
fences use and retains the storage and table owners for terminal cleanup.

Keep the ten earlier loader lifetimes and add an eleventh. Capture the
next actual interpreter invocation and leave it pending until retirement.
Qualify the Linux, controlled executable and controlled writable proofs
at 96 and 320 MiB across TCG and KVM. Bind the initialized byte evidence
to the pinned source and verify full ownership restoration.

## Consequences

The native mechanism can populate one fully initialized private interval
and admit it as writable and non-executable. Linux recognition remains
in the userspace veil. The controlled writable fixture exercises reads
and writes, permission faults, and timer and native gate returns. The
Linux proof covers one additional libc mapping reply. Dynamic startup,
main `true` entry and Antimatter application execution remain open.

## Evidence

All three proof profiles passed TCG and KVM at 96 and 320 MiB with
identical images per profile. All four loader boots returned the
same writable base and observed the unanswered sequence-15 request
`mmap(0x100206000, 0xcd90, 3, 0x32, 0xffffffff, 0)`. The native
owner verified the complete initialized contents and preserved the
sealed file source across the reply and retirement. The
[Pinned Writable Mapping Log](../../notebook/Development/2026-11-21%20Pinned%20Writable%20Mapping%20Log.md)
records the observed bytes, hardware checks, and qualification.
