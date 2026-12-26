# ADR 0219 — Qualify durable native Antimatter setup

- Status — Accepted for a default-off guest proof
- Date — 2026-12-15
- Builds on — ADRs 0060, 0063, 0131, 0217 and 0218

## Context

Profile 56 qualifies the shared Matrix `setup:complete` application code
with a scoped host provider. The native guest needs a durable provider
before it can make the same success acknowledgement. The existing native
disk proof qualifies a five-sector device extent and complete sector copies.
Its document format has a smaller payload and advances a mount epoch on
open. The setup object needs byte-preserving recovery without a mount write.

## Decision

Run the same admitted profile-56 edition in the opt-in
`native_setup_completion_test` vessel. Its provider binds one setup object
and obtains the snapshot from the existing secondary IDE proof transport.
The measured interpreter handles storage policy in userspace. Interpreted
NIL receives the snapshot, a signed time sample when provisioned, and a
full-object commit interface.

ANPG version 3 retains the 256-byte launch width and associates the handle
at offset 56 with independently granted reads, writes and a wall-clock
sample in service bits 3, 4 and 5. Versions 1 and 2 retain their decoders
and services. The completion proof shares the 128-byte execution report
with a distinct decoder for profile 56's grant ceiling and uncertain outcome.

The kernel retains exclusive ownership of the dedicated disposable device.
The five sectors start at LBA 8. A sector request uses the exact grant,
task incarnation, scratch span, sector index and byte length. The gate
preflights destinations before reading and copies complete writes into
kernel scratch before issuing them. It refuses writes to the header sector.
The setup clock reads one supplied Unix-millisecond sample independently of
the monotonic clock. The gate requires that sample to be consumed before it
permits writes or flushes. The cold boot retains the static grants needed
to admit the same edition and supplies no sample.

The setup format uses the same paired body and commit convention and sector
checksum primitive as the document proof. It uses separate
`ANSTPHDR`, `ANSTPBOD` and `ANSTPCMT` magic. Sector zero stores the fixed
identity and extent size. Relative sectors 1/2 and 3/4 are alternating pairs.
The body binds slot and generation, a presence byte, a little-endian
16-bit length, and up to 444 opaque bytes at offset 64. The commit binds the
body's CRC32C. Formatting is an explicit host provisioning step on a blank
extent. The guest never formats. Recovery starts with the latest valid
pair and rejects inconsistent complete generations. Presence distinguishes
an empty object from absence. These limits belong to the disposable proof.

Commit writes the inactive body, flushes, writes its commit and flushes
again. The provider acknowledges only after both flushes complete.
Uncertain publication quarantines the store and stops the interpreter's
completion. A fresh provider recovers the object by reading the header and
both pairs. Opening the object does not write a mount record.

## Acceptance

Use separate disposable images for absent and saved-pending setup. For each,
run the pinned NIL edition with the observed Linux clock sample and require
an exact response and exact stored bytes. Verify body, flush, commit and
flush ordering before the console reply. Then stop QEMU and start a fresh
guest against the same data image with neither a supplied snapshot nor a
clock sample. Require the same response, zero clock and commit operations
and an identical data image after reopening. Verify that a withheld
write grant stops admission before any setup I/O. Repeat at both memory
sizes under TCG and KVM.

The boot image and media outside the five granted sectors must retain their
bytes. Verify normal-image exclusion and earlier native profiles.
Filesystem naming and renderer hosting remain independent integration
work. Power-loss modeling and successful cold boot are recorded separately
from physical device guarantees.
