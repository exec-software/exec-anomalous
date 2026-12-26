# ADR 0190 — Qualify native Antimatter conversation persistence

- Status — Accepted for a default-off guest proof
- Date — 2026-12-20
- Builds on — ADRs 0060, 0131, 0229 and 0189

## Context

A second chat grew a valid 2,048-byte conversation reply to 2,287 bytes.
The version-3 guest could no longer open it. A native save must establish
that the reader can return the proposed state and that the next boot can
recover the committed bytes. A read grant alone must never authorize a save.

## Decision

Add the opt-in `native_renderer_persistence_test` image. Keep the normal
image and earlier protocols separate. Only a version-4 session in this
image can use the new disk object. Its first four methods retain their
existing limits. Method 5 loads a conversation and method 6 handles
`conversations:save`. Both use the same release-derived profile-60 reader.

### Framing

Keep the 24-byte header, nonzero increasing request IDs and eight frames
after open. Version 4 stores the little-endian total byte length at offset
10. Only method 6 takes a body, the single UTF-8 JSON update object from
the renderer argument list. Require 1 to 3,072 bytes. Receive a bounded
frame in full before rejecting a stale ID or invalid method and body
combination. An untrustworthy header or incomplete transport stops the
proof. Never interpret a proposal suffix as another request.

Use exact-length replies. The 1,024-byte scratch offset leaves 3,072
bytes on the reply page. Reserve 21 bytes for the success envelope,
leaving at most 3,051 bytes of canonical state. Methods 1 through 4
remain capped at 256, 512, 2,048 and 2,048 bytes respectively. Earlier
versions keep their existing framing and read sources.

### Authority and execution

Loads retain ANPG version 8. Saves require ANPG version 9, the same
256-byte layout and a separate typed scope. Keep edition access distinct
from the extension at offset 48. The save task needs renderer reply bit
6, current-state read bit 10 and proposal bit 11. The narrow launch has
only bit 6 in the extension and must fail admission without reading
either object. Bind the nonzero handle at offset 56 to a fresh task
generation, separate from its edition handle.

Operation 20 reads current state once. Only after that read may operation
21 transfer the proposal once. Both require sequence 1 and the designated
4,096-byte page. Check the owner, scope, reserved field, size and entire
destination before transfer. Scrub temporary storage. Neither operation
accepts a disk address. The task receives no raw device, general file
write, clock, workspace or native console authority.

The trusted native vessel reconciles revisions, threads, pins, drafts
and host-owned workspace bindings in bounded Rust. A stale editor cannot
remove unseen threads or replace a newer thread revision. A future
revision fails. The task cannot introduce a workspace binding. The NIL
edition retains its read and staged output authority. Its provider
supplies the proposed state to the real reader before any disk write.
Use `fuel=4096\0reply=3072` with one NUL byte. Reserve 50 executable
pages, a 320-page arena and a 256-page stack for this image.

Require a successful report and one complete staged response. Verify
both task reports, revoke their grants and restore resources before
publishing. A verified reconciliation refusal, application error or
reader budget exhaustion with no staged bytes returns a header-only
service failure. Preserve the old state and allow the next request.
Contradictory evidence stops the proof.

### Media and recovery

Use one private 1 MiB secondary-master image with 512-byte sectors.
Keep the existing setup extent at LBAs 8–12 separate. Require a
host-provisioned `ANMCVOL1` marker followed by zeros at LBA 32. Only
a blank marked extent may fall back to an admitted firmware snapshot
or absence. Never format an unknown disk in the guest.

Alternate two slots at LBAs 33–39 and 40–46. Write the six zero-padded
payload sectors of the inactive slot, flush, write its publication
record, then flush again. Record `ANMCSLT1`, the little-endian 64-bit
generation, 32-bit length and 32-bit CRC32C of the payload at offsets
0, 8, 16 and 20. Zero bytes 24–507. The final four bytes hold CRC32C
of the preceding 508 bytes. Generation 1 belongs to the first slot.
Require consecutive generations when both records are structurally valid.

Recover the newest complete generation and compare its bytes to the
proposal before acknowledging a changed save. A byte-identical durable
save and an unchanged absent state issue no writes. The first successful
save of a firmware seed can materialize it on disk. A damaged sibling
can be replaced after recovery. With no valid generation, nonblank
media fails closed, including an interrupted first publication. On
uncertain I/O stop without acknowledging or retrying. Reopen to learn
which state survived. Checksums detect accidental damage. The proof
assumes an exclusive writer and an honest flush implementation. It
provides neither encryption nor rollback protection.

### Reproduction and scope

Set `ANOMALOUS_NATIVE_RENDERER_PERSISTENCE_FIXTURES` to an absolute
directory containing the pinned `conversations.re` package from
[ADR 0187](0187-qualify-host-antimatter-conversation-loading.md).
Run `make native-renderer-persistence-smoke`. The verifier constructs
synthetic updates and an independent expected disk image. It checks
ordered task evidence, exact replies, cold reopen, rejected proposals,
unchanged sectors and version-3 isolation.

This accepts one bounded native update service. The complete Matrix
save handler, Linux window host, workspace services, inference and
general user storage remain outside the proof.
