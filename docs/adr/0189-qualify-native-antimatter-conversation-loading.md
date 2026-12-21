# ADR 0189 — Qualify native Antimatter conversation loading

- Status — Accepted for a default-off guest proof
- Date — 2026-12-20
- Builds on — ADRs 0131, 0185, 0186, 0187 and 0188

## Context

Antimatter Next reads its conversations when the window opens. Profile
60 already executes the release-derived reader with a single snapshot.
Its maximum response fits the version-3 renderer transport. The guest
needs to bind the read to the requesting task without exposing messages
through the sidebar service.

## Decision

Add the opt-in `native_renderer_conversation_test` image. Only its
version-3 session accepts method 5 for the empty-argument
`conversations:load` request. Keep the 24-byte request, increasing
request IDs and eight frames after open. Versions 1 and 2 and earlier
images keep their method sets. A missing edition returns unsupported.
A stale ID or wrong version launches no task.

Provision the program through `opt/anomalous-renderer-conversation`
and its optional snapshot through `opt/anomalous-conversation-state`.
The renderer selects neither source. Check the provisioned length and
digest against the proof fixtures. Distinguish a missing object from a
present empty document. Reject altered inputs before publication.
These checks cover known synthetic state. A persistent store will need
its own ownership and integrity rules.

### Task authority

Use ANPG version 8 with the existing 256-byte descriptor. Keep the base
edition read. At offset 48 the extension permits renderer reply bit 6
and conversation read bit 10. The scope handle at offset 56 is nonzero
and distinct from the edition handle. Share the layout decoder and
handle checks across ANPG versions 4 through 8. Keep typed grants,
version tags and allowed service masks distinct.

Bind operation 20 to one task identity, generation and conversation
route. Require its handle, sequence 1 and designated transfer page.
Read at most 4,096 bytes and clear temporary storage after transfer.
Grant no disk, clock, native console, other preference or save operation.

The NIL edition requires console output and conversation read at bit
12. Its console operation stages one renderer reply. In this proof,
first verify that the output-only ceiling refuses admission without a
snapshot read or staged reply. Use fresh handles for the permitted
launch. The controller supplies the exact bytes `fuel=4096\0reply=2048`
with one NUL separator. Keep the 45-page executable, 320-page arena
and 256-page stack limits.

### Publication and failure

A successful return requires a matching execution report, one completed
snapshot read and one staged body of at most 2,048 bytes. Revoke the
grants and reclaim the task before publishing the correlated response.
A malformed document returns application result 42 and an invalid
snapshot returns 43. A verified application rejection or execution
limit with no attempted reply produces a header-only service failure.
Preserve the session for later queries. A contradictory report or
failed provisioning stops the proof.

### Reproduction

Run `make native-renderer-conversation-smoke` with the setup and
appearance inputs from [ADR 0185](0185-qualify-native-antimatter-sidebar-loading.md).
Point `ANOMALOUS_NATIVE_RENDERER_CONVERSATION_FIXTURES` to an absolute
directory containing the desktop and sidebar fixtures used by
[ADR 0186](0186-qualify-bounded-antimatter-renderer-replies.md).
Place the [profile 60 host fixtures](0187-qualify-host-antimatter-conversation-loading.md)
in its `conversation/` subdirectory. Only the host verifier receives
the Linux reference bodies.

Exercise earlier sessions, absence, the full transfer page, both sides
of the output limit, application errors, repeated reads, altered inputs
and recovery across methods. Keep the normal image free of the test
profile. The application window, saves and inference services remain
outside this guest proof.
