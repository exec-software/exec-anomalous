# ADR 0124: Publish and withdraw a zero-backed graft

- Status: Accepted for the controlled proof
- Date: 2026-11-26
- Builds on: ADRs 0097, 0120, 0122 and 0123
- Scope: Opt-in controlled ring-3 proof

## Context

[ADR 0123](0123-prepare-pinned-linux-zero-backing.md) qualifies the detached
allocation and exact snapshot of the earlier writable destination. Using that
allocation requires replacing page-table entries, including entries with no
prior backing. A failure can leave both old and fresh frames reachable until
the caller is fenced and the actual table contents are verified.

## Decision

Transfer the fresh DATA lease and snapshot into the retained execution owner
before any possible page-table store. The owner holds the actual prepared
scheduler reply throughout. It authenticates the old source and writable
history, compares the original destination, and verifies every fresh byte
as zero and every prior writable byte against the snapshot.

Extend the retained replacement transaction with a zero-backed kind. Detach
the caller edge and invalidate translations before updating the leaves.
Record each attempted store and its exact old and new words. Validate the
entire composition, republish the edge, and invalidate again. Use the same
composition for return admission and checked copies. Resolve copies through
owner-derived physical ranges and verify the full interval before access.
Allow Dirty only on historically admitted writable leaves.

Repeat the byte and owner checks before finishing the held reply. Return the
base with only RAX changed. The caller can then read and write the fresh
pages. They remain non-executable, and the original data and source owners
remain retained. Any ambiguous effect bars caller use. Terminal cleanup first
withdraws the external edge and invalidates translations, then scrubs the
private candidate tables before reclaiming the fresh and snapshot leases.

## Proof and limits

Use a separate ring-3 fixture with a retained executable page, a prior
two-page writable interval, and a thirteen-page zero interval. Two entries
replace file-backed pages and eleven fill absent slots. Verify a complete
zero scan, writes to the first and last bytes, checked copies across the
old and new backing, atomic copy refusals, and an NX instruction-fetch
fault. Verify older RX and writable contents, the RAX-only reply, peer
continuation, and complete resource restoration.

The live mechanism is experimental and compiled into the controlled profile.
The Linux loader still stops at its pending anonymous mapping request.
Connecting that request to the sealed completion is a separate integration.

## Evidence

The controlled zero, controlled writable, and pinned Linux profiles
passed TCG and KVM at 96 and 320 MiB. The zero probe verified all
53,248 fresh bytes under the sealed reply and exercised the old-to-new
copy seam and terminal NX fault. The source and previous writable
bytes survived the transaction. The twelve captures passed the
strict and independent checks. The
[Zero-backed Graft Log](../../notebook/Development/2026-11-26%20Zero-backed%20Graft%20Log.md)
records the resource checks, exact observed loader boundary, and
qualification retries.
