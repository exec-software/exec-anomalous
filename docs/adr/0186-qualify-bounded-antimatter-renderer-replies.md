# ADR 0186 — Qualify bounded Antimatter renderer replies

- Status — Accepted for a default-off guest proof
- Date — 2026-12-16
- Builds on — ADRs 0178, 0179, 0182 and 0185

## Context

The pinned Linux application returns 513 bytes for one saved project
tree and 519 bytes for one desktop macro. Both documents fit the
existing snapshot page. The version-2 bridge rejects both responses.
Raising its fixed width would also change what an existing client reads
for every acknowledgement and failure.

## Decision

Allow a version-3 session only on the four-method
`native_renderer_sidebar_test` image. The first frame must explicitly
open that version. Keep the readiness marker, method numbers, 24-byte
request layout, increasing IDs and budget of eight frames after opening.
Bind the version for the whole session. A different version consumes a
frame and produces a bad request with ID zero. It cannot advance the
last accepted ID or select another reply format.

Use the following little-endian reply header. The body follows immediately.

| Offset | Bytes | Value |
| ---: | ---: | --- |
| 0 | 8 | ASCII `ANMRS001` |
| 8 | 2 | Version 3 |
| 10 | 2 | Total frame bytes, exactly 24 plus body length |
| 12 | 2 | Existing reply status |
| 14 | 2 | Body length in bytes |
| 16 | 8 | Request ID, zero only for a bad request |

A successful query has a nonempty body. All other statuses have exactly
24 bytes on the wire. There is no padding. Check both lengths, status
and ID rules before reserving space or reading a payload. Consume one
whole frame and check its correlation before delivering the result.
A short transfer is incomplete. Receivers must discard it and end that
connection. A complete service failure leaves the session usable.

| Method | Version 1 | Version 2 | Version 3 |
| --- | ---: | ---: | ---: |
| `setup:get` | 256 | 256 | 256 |
| `appearance:get` | unavailable | 512 | 512 |
| `desktop:get` | unavailable | 512 | 2,048 |
| `sidebar:load` | unavailable | 512 | 2,048 |

These are maximum body sizes on the four-method image. Keep the original
280-byte and 536-byte fixed frames for versions 1 and 2. Earlier images
keep their method sets and do not negotiate version 3.

## Authority and lifetime

For version-3 desktop and sidebar launches only, the controller supplies
the exact argument bytes `fuel=65536\0reply=2048`, with a single NUL
separator. Neither the renderer request nor the task report chooses
the budget. The vessel, executor, kernel staging gate and report decoder
must agree on that bound. Keep the existing ANPG descriptors, single
snapshot read, service masks, edition checks and instruction ceilings.

The 2,048-byte maximum fits the existing transfer page after the
1,024-byte scratch offset. Keep the staged bytes private to the binding.
After report validation and task retirement, transfer one body to the
controller and scrub the binding. Check the complete response before
sending the header. Send only the declared bytes and clear the controller
buffer. Retain lengths and outcomes in the audit records. A verified
limit refusal publishes an empty service failure with the request ID.
Never truncate a successful application result.

## Qualification

Run `make native-renderer-replies-smoke` with the setup and appearance
inputs from [ADR 0185](0185-qualify-native-antimatter-sidebar-loading.md).
Set `ANOMALOUS_NATIVE_RENDERER_REPLIES_FIXTURES` to an absolute directory
with the previous desktop and sidebar fixtures. Include the desktop
output-limit and fuel-limit snapshots and the Linux output-limit reply
at the root. Under `sidebar/`, include the output-limit reply and the
snapshot and response pairs for `showcase`, `extended-2048` and
`extended-2049`. Only the verifier receives the reference bodies.

Exercise both sides of the new bound, the original version-2 refusals,
repeated reads, stale IDs, wrong versions, missing negotiation, fuel
exhaustion and recovery. Run the existing earlier-image and version-2
proofs separately. Larger documents, persistent storage and additional
application routes remain separate work.
