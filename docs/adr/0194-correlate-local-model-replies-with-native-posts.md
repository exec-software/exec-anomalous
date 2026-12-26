# ADR 0194 — Correlate local model replies with native posts

- Status — Accepted for the opt-in version-5 renderer
- Date — 2026-12-21
- Builds on — ADRs 0131 and 0191 through 0193

## Context

The [local composer](0193-post-local-antimatter-messages.md) can commit
a user message without invoking a model. A model call can time out or
produce text that does not fit. Preserve the user's post independently
of that result. Keep the original reader comparison, draft editor and
local post available without model inputs.

## Decision

Add an explicit `--inference` mode to the trusted Linux preview. The
guest owns input, display, snapshot construction, Matrix execution and
publication. The host already handles the plaintext bridge and encrypted
backing volume. In this mode it also runs the pinned CPU model. Only the
bootstrap renderer bridge changes. No general network, model, file or
workspace authority is added to a native task.

| Version-5 request | Body | Guest action |
| --- | --- | --- |
| 9, `compose_turn` | Empty | Arm the keyboard for one draft update or model-directed post |
| 10, `assistant_reply` | Up to 2,048 UTF-8 bytes | Complete one pending post. An empty body reports failure |

Reserve a completion and close frame before accepting method 9.
F2 opens the editor, Enter saves a draft and Esc cancels the edit.
Only Ctrl+Enter followed by a verified durable user post opens the
completion slot. Pin the view to that selection. Accept only the very
next frame, in the same session, with the immediately following ID.
Spend the slot even on stale, malformed or unrelated input. Closing,
reopening or loading a snapshot cannot create a slot. Request numbers
correlate operations within one session and do not authenticate a peer.

The launcher checks the entire user update against its prior snapshot.
Pass only a contiguous suffix of plain user and assistant entries from
the posted thread with increasing history-local IDs. Retain at most
16 messages and 3,072 UTF-8 content bytes. Exclude draft maps, sample
entries without IDs, sibling chats, titles, grants and attachments. An
imported message can have a matching ID shape. This filter does not
prove message provenance.

Verify the supplied runtime and GGUF before opening the guest profile.
For each call, start a separate worker with a clean environment, a
private network namespace containing only loopback, and a private PID
namespace. Drop capabilities before starting inference. Use a fixed
loopback endpoint, a 60-second process deadline and at most 256 generated
tokens. Accept one completed plain assistant message. Reject partial
results, tool calls and separate reasoning fields. The model and host
remain trusted local dependencies. These namespaces provide no general
filesystem isolation or protection from the host.

The guest treats the response as data. Check the active thread, absence
of a new draft and the expected user tail against the current revision.
Reject empty or whitespace-only text and controls except LF and tab.
Quote the entire response as one content field. Assign the assistant
role and next local ID inside the guest. Reuse the conditional Matrix
writer and independent reader, compare all decoded fields, then publish
through the [existing volume protocol](0191-qualify-the-native-antimatter-elf-baseline.md).
Display **Answered** only after durable readback.

## Consequences

A user post and a successful reply advance the document and selected
thread twice. On a recoverable refusal show **No reply**, retain the
post and clear model text. Never regenerate on load, retry a completion
or publish a partial reply. Stop on uncertain storage outcomes.

Method 6 remains a whole-document proposal for the trusted preview.
The stricter completion protocol constrains the new route and does
not make a hostile launcher safe. The
[full application milestone](0131-prioritize-native-antimatter-next.md)
still requires guest application services and the actual renderer.
