# ADR 0222 — Qualify native Antimatter appearance queries

- Status — Accepted for a default-off guest proof
- Date — 2026-12-15
- Builds on — ADRs 0131, 0217, 0220 and 0221

## Context

The Antimatter Next WebView reads appearance settings and setup state
during the same startup. The Linux reference returns 318 bytes for the
default appearance and 284 bytes for the captured saved settings. Each
exceeds the 256-byte body in the original setup bridge. Appearance also
needs its own read authority and a way to distinguish missing settings
from unreadable settings.

## Decision

The opt-in `native_renderer_preferences_test` image supports both the
existing v1 bridge and a v2 session. The first frame selects v2 only
when it is a valid version-2 open request. Requests keep the 24-byte
layout from ADR 0220. All replies in that session use version 2 and
encode a width of 536 bytes. The same 24-byte header precedes up to 512
body bytes and zero padding. Opening, errors and closing use this width
with no body. The ID, ordering, frame budget and termination rules of
ADR 0221 apply. A frame from another version is malformed and consumes
a slot without advancing the accepted ID.

Method 1 retains the profile-55 setup program, ANPG v4 grant scope and
256-byte publication limit. Method 2 selects the zero-argument
`appearance:get` request in v2. Version 1 continues to report method 2
as unsupported. The guest decides the edition and grants. The renderer
supplies neither a path nor a handle.

Profile 57 admits the bounded textual NIL edition with the compiler's
exact appearance read wrapper and one literal text initializer. Its
scoped zero-argument read returns optional text. The initializer must
run before a load, and its state is private to one execution. Admission
requires the appearance read bit 9 and output bit 0. A separate ceiling
control withholds the read and must retire without opening a snapshot.
The admitted task gets 4,096 instructions and at most 512 output bytes.

ANPG v5 keeps the 256-byte launch descriptor. Its extension binds the
scope handle at offset 56 to appearance read bit 7 and renderer reply
bit 6. Only edition read remains in the base descriptor. Operation 17
admits one complete snapshot read at sequence 1 into the task's checked
4 KiB scratch page. Operation 16 stages the private response. The
controller checks the report, revokes the grants and restores resources
before publishing. Appearance has no console, clock, disk or setup
authority. Only setup causes the controller to acquire the IDE device.

The proof supplies the sealed edition through a named firmware entry.
An omitted edition returns unsupported without launching a task.
An omitted state entry selects the application's built-in default.
Present input must match a provisioned length and digest, including
the deliberately malformed application fixture. Invalid provisioning
fails the proof before publication. Malformed application data returns
the program's typed failure and an empty service-failure frame. A
subsequent setup request can still run in that session.

The preferences image checks the entire private data, stack and arena
before installing the descriptor. It validates one retained alias per
page and reads each byte through that alias. Code installation writes
and reads back 512-byte blocks, including zero padding. After the task
exits, the controller identifies the first changed stack word and
checks it through a separate word read. Only this image uses x86 string
input for bounded firmware transfers. The original length, digest and
lease checks still apply.

## Acceptance

Compare complete replies with the pinned Linux captures for first-run,
completed, default and saved state. Verify malformed input, missing
authority, frame ordering, cross-version rejection, fresh handles, task
retirement, whole-disk continuity and an appearance-only session with no
IDE traffic. Check normal-image exclusion, v1 compatibility and both
memory sizes under TCG and KVM. Launch the original WebView through a
loopback relay and require both routes to reach the guest in each launch.

The renderer and remaining startup routes still run on Linux. Persistent
appearance writes, desktop preferences and native WebView hosting remain
separate work. Keep the release, compiler outputs, captures and disk
images outside the public repository.
