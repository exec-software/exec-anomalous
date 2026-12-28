# ADR 0238 — Map the Android linker's random state

- Status — Accepted for the pinned Android 16 x86-64 test
- Date — 2026-12-27
- Related — [ADR 0233](0233-map-the-android-linker-thread-storage.md) and [ADR 0237](0237-supply-the-android-linker-entropy-request.md)

## Context

After receiving 40 bytes, Bionic asks for a separate 1,104-byte private
anonymous mapping. Its initial 12 KiB thread allocation and the registered
thread ID word are still live. A replacement would invalidate two pointers.
Accepting a request for a full page would also lose the distinction between
the byte count Bionic requested and the backing the kernel must supply.

## Decision

Preserve the first eight launches. In the ninth, the observer requires
acknowledgement 8 and the pinned sequence 9 request, including the
zero-extended file descriptor word. Use the existing anonymous placement
operation 35 and completion operation 20. Require 1,104 bytes in the
proposal and 4,096 in the placement receipt. Reject a page-sized proposal,
a duplicate proposal and a completion naming the thread allocation.

Select the existing eleven-mapping circle capacity only for this additional
Android launch. The caller owns nine original regions and two independently
tracked allocations. Its peers retain their original bindings. Replan under
the prepared scheduler reply with the thread allocation included in the
occupied regions. Use a separate directory-pointer slot at 5 GiB. Verify
all 4,096 bytes are zero before publishing the writable, non-executable
page. Keep both allocations in the same execution group.

For selection and both current and suspended caller copies, verify the
composition with every live owner. Recheck the registration under the
publication ticket and again at the held successor. Check the two thread
pointers, page permissions and guard crossings. After retirement, remove
the new directory first, invalidate translations and restore the earlier
lease counts before withdrawing the thread allocation. Verify the original
page tree and final allocator counts. Ambiguous publication or withdrawal
stops the test with the affected owners retained.

## Consequences

A separate directory consumes four table frames for one data page and
two leases. The fixed placement makes ownership and teardown independently
observable. It is specific to this profile. General anonymous allocation,
unmapping, address selection and naming policy remain open.

The same Rust observer, protocol and verification code already implement
operation 35. Extending them keeps both launches on the same wire contract
and checks the same freestanding image. This creates no separate service,
developer API or Dimension requirement. The verifier raises its per-boot
limit to 128 KiB to accommodate nine launches and keeps the 4 KiB record
limit. The final `prctl` remains unanswered.

## Verification

Run the [Android linker checks](https://github.com/exec-software/exec-anomalous-tools-android-ndk/blob/main/README.md) and
`cargo test --locked -p kernel --lib --features android_linker_test`.
The host model must exercise both owners together, refuse guard crossings,
preserve the primary during withdrawal and recover the starting accounting.
The [guest observations](../../notebook/Development/2026-12-27%20Android%20Linker%20Second%20Mapping.md)
record the new page contents at return and the exact next request.
