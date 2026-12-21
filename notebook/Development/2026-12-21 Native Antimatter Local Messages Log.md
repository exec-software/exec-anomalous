---
title: "Anomalous — Native Antimatter local messages"
date: 2026-12-21
tags: [nil, matrix, antimatter, renderer, native-abi, input, storage, elf]
status: active
---

# Native Antimatter local messages

[ADR 0193](../../docs/adr/0193-post-local-antimatter-messages.md) adds
local posting in the standalone guest. The guest owns the keyboard
action, the proposal, the Matrix execution, independent readback and
publication. Linux provides QEMU and the backing volume. The full
[application milestone](../../docs/adr/0131-prioritize-native-antimatter-next.md)
still requires guest services. No inference or network adapter is needed
to reproduce this workload. The
[Linux ELF checkpoint](../Overview/Current%20State.md#paused-linux-elf-checkpoint--task-id-registration)
is unchanged.

## Try it

Prepare both pinned Matrix editions using the
[reader reference instructions](2026-12-20%20Native%20Antimatter%20ELF%20Baseline%20Log.md#rebuild-the-reference).
Set `ANOMALOUS_NATIVE_RENDERER_BASELINE_FIXTURES` to the private directory.
Run these commands in the Anomalous checkout.

```sh
make native-renderer-baseline-image
python3 -B scripts/preview_native_antimatter.py --chat --self-test
python3 -B scripts/preview_native_antimatter.py --chat
```

Use `--kvm` for hardware acceleration. For a persistent, encrypted
profile, use a new owner-only directory with secret-tool and an unlocked
Secret Service.

```sh
python3 -B scripts/preview_native_antimatter.py --chat --kvm \
    --profile "$HOME/.local/share/anomalous-chat"
```

A fresh volume starts with two sample conversations. Without a profile
the disk lasts only for this launch. Use a single writer and keep the
keyring entry with the volume. Run only a trusted boot image.

| Action | Keys |
| --- | --- |
| Choose a chat | Up or Down |
| Read messages | Page Up, Page Down, Home or End |
| Edit the current draft | F2 |
| Replace its text | Ctrl+A, then type |
| Save as a draft | Enter |
| Post to the local transcript | Ctrl+Enter |
| Discard the edit | Esc |

Wait for **Posted** or **Saved** before closing. A successful post makes
the chosen chat active, clears its draft and shows the newest message.
Posting a saved draft does not require editing it first. Ctrl+Enter
ignores a blank line. Extra Shift or Alt modifiers suppress the post.
A draft containing files or unknown fields stays draft-only. No assistant
reply is generated. The preview accepts one line of up to 1,024
printable US ASCII bytes. All chats share the 16,363-byte canonical
document budget and additional structural limits.

A recoverable refusal keeps the draft and cursor. Edit and retry, save
as a draft, or cancel. The launcher reopens the same volume after three
ordinary updates on a fresh VM and five on later boots. Refusals also
spend requests. When retries are exhausted the text remains visible
until close. A disk error instead ends the session. Preserve the volume
and inspect the recovered state before repeating any action.

## Comparison workloads

Keep the default reader comparison at
`696c828e52a510832d71dd0bf861305d8f4247f0` and the
[draft-only workload](2026-12-20%20Native%20Antimatter%20Draft%20Editing%20Log.md)
at `a15ce2e8243e552dd7f513c2d339553a3fd98cde` separate. Only the
original reader self-test emits a comparison receipt.

The chat self-test starts with a fresh encrypted volume. It cancels an
edit and checks that unchanged Enter also consumes no request. Then it
saves one draft, posts a different message in the second chat and
posts the first saved draft unchanged. It compares every resulting
document and checks the disk, first frame and reply on a fresh VM.

| Observation | Expected result |
| --- | --- |
| First boot | Three loads, four commits including seed, 22 retired tasks, 516 sector writes, eight flushes |
| Last state | Revision 4, one new user message per chat, both threads at revision 2, no drafts, first chat active |
| Second boot | Exact reply and opening frame, two retired tasks, zero writes |
| Guest image SHA-256 | `13e8c6177fd983b6c8c66dbafa2e2bc26fed1d240adf80e9f7107f9612783330` |
| Kernel size | 376,832 bytes under the 393,216-byte Threshold ceiling |

## Independent checks

The pinned Matrix writer and both SDK forms agreed on 70 synthetic
posts. Another 32 consecutive posts preserved all thread positions
and revisions. The verifier rejected 21 invalid proposals and 28
altered replies. An independent comparison changed 303 nested fields,
values, positions or lengths and rejected all changes. Equivalent JSON
with different escaping or object order still matched.

The largest measured successful post used 289,191 of 524,288 instructions.
The 16,363-byte document succeeded and one more byte failed. Different
fixtures hit collection limits with 23 simple threads, 20 threads with
metadata or 125 prior messages. These counts depend on document shape.

On both KVM and TCG, 15 refusal and recovery cases covered replay,
invalid frames, held keys, draft-only mode, unhandled attachments,
opaque data, ID collisions and an exhausted thread revision. A post
one byte over the limit retained its text and cursor. The corrected
version reopened exactly. Both Ctrl keys worked alone. Adding either
Shift or Alt suppressed the post. The packaged tests also matched the
original reader exchanges, frames, disk and shutdown counts on both
engines. The TCG comparison passed three additional consecutive runs
during concurrent builds.

## Interactive and Linux checks

In an isolated QEMU GTK window, Esc restored the previous frame and
Enter saved a draft. Ctrl+Enter posted that unchanged draft and showed
the last line. Holding Ctrl+Enter produced exactly one post. Ten further
posts survived two automatic restarts in batches of three, five and
two. Two launches of the packaged preview used an isolated Secret
Service profile. A third guest recovered both messages and the correct
selection at revision 4 with no further writes.

On the Linux side the pinned Antimatter release opened two manually
transferred, synthetic snapshots in disposable profiles. Its WebView
rendered the user turn and empty composer. The server returned byte-for-byte
identical envelopes on load and both automatic saves. No model dispatch
or assistant placeholder appeared. The final guest image reproduced
those same envelopes after an encrypted cold reopen. The test covers
snapshot exchange. No live cross-platform synchronization is implied.

| Snapshot | Reply bytes | SHA-256 |
| --- | --- | --- |
| Default sample | 1,380 | `018f3e191636f4398849adad0dbf1320dc7278256f42a181a86040817a5c6756` |
| Existing message IDs and metadata | 3,066 | `16c4827b3e9d76fc91298be30f30c96987d9b69de73d9f3dc1c5071618cb1865` |

## Delayed disk publication

An intermittent reader run closed COM2 after verified candidate readback.
The original fatal event recorded only `conversation_commit`. On a
disposable TCG profile, delaying the encrypted disk's first data sync
by 500 ms reproduced that failure. A diagnostic image measured all
1,000,000 polls consumed, ATA status 0xc0, 128 completed sector writes,
zero completed flushes and no published generation. This establishes a
reproducible cause consistent with the earlier log. That log alone
cannot distinguish every storage error.

The [storage transport](../../docs/architecture/native-storage-device.md)
now spaces out long busy waits in the version-5 image. It keeps the
original sample ceiling and never retries an uncertain write. The same
500 ms delay on both flushes completed a single publication. The
instrumented trial peaked at 210,497 samples. An interrupted first
provision can leave nonblank, uncommitted media. Do not reformat such
a volume automatically.

A separate five-second stall exhausted the unchanged budget on the
final TCG image. The commit event recorded 388 commands issued and
387 completed, 128 sectors written, zero completed flushes and no
retry. The host checks the terminal kernel event before attributing
a bridge closure to an unconfirmed disk update. Timings here describe
specific emulation trials. They are not deadlines for other hosts.
