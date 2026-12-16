# ADR 0178 — Qualify native Antimatter renderer sessions

- Status — Accepted for a default-off guest proof
- Date — 2026-12-15
- Builds on — ADRs 0174, 0176 and 0177

## Context

The Antimatter renderer can query setup more than once. One-shot bridge
boots established the application bytes and task retirement for an
individual request. The renderer needs to reuse the guest across queries
and keep the responses associated with their requests.

## Decision

The COM2 bridge retains the v1 readiness marker, 24-byte request and
280-byte reply. A first frame with method `0xfffffffe` opens a session.
Reply status 4 acknowledges the opening request ID with an empty body.
A first ordinary frame selects the single-exchange behavior defined in
ADR 0177.

A session processes up to eight complete frames after opening. Each fresh
request ID must exceed the opening ID and all previously accepted IDs
in the session. An unsupported method consumes its fresh ID. A stale ID
returns empty status 6 with that ID before method dispatch. An invalid
frame returns empty status 2 with ID zero and leaves the last ID intact.
All complete frames count toward the limit. Method `0xffffffff` with a
fresh ID returns empty status 5 and closes the session. The eighth frame
receives its usual reply before an exhausted session ends. An incomplete
frame stops on the bounded UART receive path.

The controller acquires and identifies the read-only IDE owner lazily on
the first accepted setup query and retains it across the session. Each
query launches the profile-55 ceiling control and the admitted task with
fresh edition and state handles derived from the internal launch ordinal.
Request IDs carry correlation and ordering. The controller retires each
task, withdraws its grants and verifies resource restoration before
releasing any staged body. A retired task has no surviving device binding
or reply access. An owner poisoned by a failed transfer stays poisoned
until the guest exits.

## Acceptance

Exercise one-shot compatibility and negotiated sessions under TCG and
KVM at 96 MiB and 320 MiB. Keep one connection through successful,
unsupported, malformed and stale requests. Verify explicit close and
budget exhaustion, complete reply bytes, grant retirement, one device
identification per active session and whole-disk continuity. Check that
the normal boot image excludes the profile.

Launch the pinned Linux WebView twice against one guest session using a
loopback relay. Repeat with a disk written by native setup completion.
Require successful WebView startup and exact guest responses while the
isolated Linux application server supplies the assets and other routes.
Guest WebView hosting and larger startup replies remain future work.
