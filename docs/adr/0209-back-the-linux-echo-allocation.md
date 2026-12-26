# ADR 0209 — Back the Linux echo allocation

- Status — Accepted for the opt-in, pinned echo launch
- Date — 2026-12-21
- Extends — [ADR 0128](0128-return-the-pinned-linux-loader-unplaced-mapping.md) and [ADR 0208](0208-preserve-the-linux-echo-break-on-refused-growth.md)

## Context

After the refused break extension, libc asks for a private 1 MiB
anonymous mapping. The interpreter's two anonymous pages still contain
the thread pointer and live thread data. Reusing their owner or simply
returning an address would leave the caller without valid storage.

## Decision

Keep the six existing echo lifetimes. In scenario 27 the userspace
Linux veil may propose `0x180000000` only for call 31 after acknowledgement
of call 30. Match the complete invocation
`mmap(0, 1048576, 3, 0x22, 0xffffffff, 0)`, including the zero-extended
descriptor word. Keep the break at its original value.

Bind the proposed result to the suspended caller, the committed growth
refusal, the closed file service and the current scheduler reply. Require
clear copy state and the earlier anonymous owner. Publish the address
only after checking the following conditions.

- A separate owner holds four table frames and 256 data frames. The
  allocator and the caller's retained mappings agree on ownership.
  Verify every byte of the new data is zero.
- The new user mapping permits reads and writes and forbids execution.
  It uses directory-pointer slot 6 beside the thread pages in slot 5
  and the library in slot 4. Verify the entire caller tree with both
  anonymous owners present.
- Only RAX changes in the resumed frame. Preserve the existing FS base,
  protections, previous mappings and their lifetime bindings.

On the next invocation, verify a checked copy across the first page
boundary and refuse a copy that would cross the end of the extent.
Require hardware access and dirty evidence on the first page and record
the terminal byte count and digest. Hold call 32 through retirement.
Detach the newest mapping first, invalidate translations, recheck the
surviving tree and scrub and release the detached storage. Then retire
the thread pages and older mappings in order.

## Consequences

This extends the existing completion path without changing the native
ABI or the stable request format. It admits one more bounded allocation.
Other sizes, placements, protection combinations and a general Linux
allocator remain outside the profile. The next observed request asks for
the status of descriptor 1. The previous library descriptor was closed,
so its file metadata cannot answer that request.
