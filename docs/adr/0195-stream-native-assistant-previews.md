# ADR 0195 — Stream native assistant previews

- Status — Accepted for the opt-in version-5 renderer
- Date — 2026-12-21
- Builds on — ADRs 0191 through 0194

## Context

The [local inference preview](0194-correlate-local-model-replies-with-native-posts.md)
can save a complete assistant answer. Users also need progress while
generation is underway and a way to stop it. Publishing each fragment
would spend revisions, expose incomplete messages to other clients and
exhaust the session's eight-request budget.

## Decision

Add `--stream` alongside `--inference`. Preserve the earlier whole-answer
protocol. A bodyless version-5 method 11 (`compose_stream`) arms the same
keyboard editor and reserves room for completion and close. Only a
verified, committed Ctrl+Enter post authorizes an immediately following
bodyless method 12 (`assistant_stream`) with the next request ID. Record
the expected reply route as well as its ID. A whole-answer request cannot
complete a streaming post or vice versa. Any intervening request consumes
the invitation, including a stale or malformed frame.

### One completion exchange

Within method 12 the guest sends a readiness acknowledgement before
the host starts inference. The host then sends one fixed-size record
and waits for its acknowledgement before sending another. All integers
are unsigned little-endian. Sequence zero belongs to readiness. Request
IDs bind every record to the current exchange.

| Offset | Host record, 152 bytes | Guest acknowledgement, 24 bytes |
| --- | --- | --- |
| 0 | Eight bytes `ANMST001` | Eight bytes `ANMSA001` |
| 8 | 64-bit method-12 request ID | Same ID |
| 16 | 16-bit sequence starting at 1 | Expected sequence |
| 18 | 16-bit prior byte count | Accepted byte count |
| 20 | 16-bit operation | 16-bit outcome |
| 22 | 16-bit content length | Zero |
| 24 | 128 bytes of content and zero padding | End |

Operation 0 appends one UTF-8 fragment. Zero length polls for cancellation
without a repaint. Operation 1 finishes and operation 2 abandons the
preview. Both terminal records have zero length. Reject split scalars,
controls other than LF and tab, nonzero padding, out-of-order records,
unknown operations and text beyond 2,048 bytes. Count heartbeats toward
the 1,024-record ceiling and reserve the last record for termination.
The UART transfer budget applies even before the first byte of a progress
record. Only an idle interactive request can wait indefinitely.

Outcome 0 allows another record. Outcomes 1 (cancelled), 2 (refused) and
3 (ready for publication) end the record exchange. Follow each terminal
acknowledgement with the ordinary correlated version-5 response. Only
that response can report durable success. A valid finish may still fail
Matrix limits. Never infer success from a preview, a finish record or a
transport disconnect.

### Preview and publication

Keep the draft editor's cleared buffer for the preview. Display the
growing tail with an explicit preview label. No conversation task,
storage operation or new revision is needed for an intermediate update.
Poll the local keyboard during the exchange. Esc or input loss discards
the preview. Drain the outstanding record before repainting. Cancellation
is available until the guest accepts the finish. The previously committed
user message remains in the transcript.

Build the conditional assistant update from the exact accumulated
bytes. A finish cannot supply replacement text. Run the existing
Matrix writer and independent reader, verify the complete append and
publish through the [volume protocol](0191-qualify-the-native-antimatter-elf-baseline.md).
Clear the preview on refusal. Never resubmit on failure or cold boot.

### Linux worker lifetime

For both local model modes, reuse one lazy worker within the launcher
context, including automatic QEMU reopens. This changes the per-call
lifetime in ADR 0194. Keep a private loopback network, a private PID
namespace, dropped capabilities and a clean environment. The worker
receives bounded explicit prompts over a private sequenced-packet socket.
Disable prompt and RAM caching. Never rely on implicit model history.
The host retains plaintext access. Worker reuse provides no isolation
against the host or guarantees about erased model memory.

Validate the pinned server's event stream, including one completion
identity, assistant role, choice index, cumulative text limit, stop
reason, final marker and end of input. Withhold partial control markers
across fragments. No tool invocation or reasoning field is supported.
Interrupting an active call, an invalid response, transport failure or
a deadline discards the worker. The next explicit request can start a
new one. Closing the launcher terminates the worker and server.

## Consequences

The disk format, Matrix packages, earlier comparison workloads and task
grants stay unchanged. A stopped preview has no assistant entry to
resume. The display and storage remain in Anomalous, while the model
continues to run on Linux. This change does not introduce a system-wide
model daemon, guest network adapter or production application service.
