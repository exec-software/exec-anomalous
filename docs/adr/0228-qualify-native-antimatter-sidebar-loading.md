# ADR 0228 — Qualify native Antimatter sidebar loading

- Status — Accepted for a default-off guest proof
- Date — 2026-12-16
- Builds on — ADRs 0131, 0221, 0222, 0225, 0226 and 0227

## Context

The Antimatter Next renderer calls `sidebar:load` with no arguments.
Profile 59 already runs the release-derived query on the host and in
a freestanding process. The guest needs to bind a sidebar document to
one task without giving it the desktop, appearance or setup grants.

The existing version-2 protocol can carry the bounded replies. Some
valid project trees serialize to more than 512 bytes. The sidebar can
also reject a document after a successful read.

## Decision

Enable method 4 only in a version-2 session opened by the
`native_renderer_sidebar_test` image. Keep the earlier images and
version-1 sessions on their existing method sets. Retain 24-byte
requests, 536-byte replies, increasing request IDs and at most eight
frames after opening. A stale ID starts no task. An absent sidebar
edition returns unsupported. Count recognized queries independently
of actual launches.

Select the profile-59 package from `opt/anomalous-renderer-sidebar`.
The request cannot select a package, a snapshot or any grants. Admit
the 112 KiB edition under the exact NIL service mask of console output
and sidebar read. Keep the 65,536-instruction and 512-byte output
budgets. Exercise admission under the narrower output-only ceiling
before each permitted run. Require refusal before any application read
or write. Give both launches fresh edition and scope handles.

## Sidebar scope

ANPG v7 keeps the 256-byte startup descriptor. The base launch permits
the edition read. At offset 48, the extension carries renderer reply
bit 6 and sidebar read bit 9. The scope handle at offset 56 must be
nonzero and distinct from the edition handle. The kernel binds the
scope to the task identity, generation and route.

Operation 19 permits one sidebar read at sequence 1. Check the grant,
owner, handle, route and designated transfer page before copying.
Only `opt/anomalous-sidebar-state` can supply the document. Preserve
absence separately from a present empty document. Permit at most
4,096 bytes and clear the temporary kernel storage after transfer.
The disposable proof image checks each permitted length and digest,
including different documents of the same size. These checks identify
test fixtures. A production storage provider still needs its own
authorization and integrity policy.

Keep setup as the sole owner of the setup disk. A sidebar task has
no native console, disk, clock, write or other preference grant. Its
NIL output operation stages one complete body through renderer reply
operation 16. Check the terminal report, revoke authority and reclaim
the mappings before making any reply visible.

## Failure and resource limits

A successful return requires exactly one observed read and one staged
body. Preserve application results 42, 43 and 44 in the execution
report. They distinguish malformed input, unsupported documents and
invalid project trees. Return an empty correlated service failure on
these results or a verified output or instruction limit with no staged
write. Reject inconsistent reports and unrecognized fixture contents
before publication. The guest does not synthesize Linux HTTP error
envelopes or truncate oversized bodies.

Reserve 45 executable pages for the four-method vessel and two writable
pages for its data. Keep the 320-page arena and 256-page guarded stack.
The desktop package still determines the largest shared reservation.
Earlier image budgets are unchanged.

## Qualification

Run `make native-renderer-sidebar-smoke` with the private setup,
setup-state, setup-completion and appearance inputs from ADR 0225.
Set `ANOMALOUS_NATIVE_RENDERER_SIDEBAR_FIXTURES` to an absolute directory
containing the desktop edition and saved-state pair at its root and
ADR 0227's private fixtures under `sidebar/`.

Check mixed and isolated sessions, repeat reads, stale requests, missing
editions, older protocols, altered inputs, both sides of the reply
limit and recovery on the next method. Keep reference replies outside
the guest. Compare the native frames with the captured Linux responses
and verify that the setup medium remains unchanged. Linux continues to
host the WebView, compositor, relay and other application routes.
