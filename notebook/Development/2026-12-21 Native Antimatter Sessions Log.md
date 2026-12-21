---
title: "Anomalous — Native Antimatter sessions"
date: 2026-12-21
tags: [nil, matrix, antimatter, renderer, native-abi, input, storage, inference, elf]
status: active
---

# Native Antimatter sessions

[ADR 0196](../../docs/adr/0196-renew-native-antimatter-sessions.md)
keeps the same QEMU window through repeated edits and streamed exchanges.
The guest can create and rename chats using the existing Matrix editions
and encrypted volume.

## Try it

Set up the private editions, trusted runtime and model from the
[local inference instructions](2026-12-21%20Native%20Antimatter%20Local%20Inference%20Log.md#try-it).
Close the previous launcher before sharing a profile. The existing
inference and streaming profiles need no migration.

```sh
make native-renderer-baseline-image
python3 -B -m unittest discover -s scripts -p 'test_antimatter*.py'
python3 -B scripts/preview_native_antimatter.py --session --self-test \
    --runtime "$RUNTIME" --model "$MODEL"
python3 -B scripts/preview_native_antimatter.py --session --kvm \
    --runtime "$RUNTIME" --model "$MODEL" \
    --profile "$HOME/.local/share/anomalous-inference"
```

Omit `--kvm` for TCG. Omit `--profile` and its argument for a disposable
encrypted volume. Focus QEMU and try the following sequence.

1. Press Ctrl+N. When **Saved** appears, press F3, Ctrl+A, type a name
   and press Enter. Esc cancels an edit. Titles allow 64 printable ASCII
   characters. F3 offers a blank replacement field when the old title
   cannot be represented.
2. Press F2, type a question and press Enter to save a draft. Switch
   chats with Down and Up. The saved text follows the chat. Navigation
   does not write the selection to disk.
3. Press F2 and Ctrl+Enter to send that draft. Try a second question
   and press Esc during streaming. The cancelled preview disappears,
   the user post remains and the next question can start a new worker.
4. Close the window after the save finishes. Reopen the profile to
   check the last chat selected by creating, renaming or posting.
   Page Up, Page Down, Home and End scroll the transcript.

## One window across edits

The Threshold image SHA-256 is
`24b68312a284a540967106830159032c482e040adbec88d59232cf047bbd04fc`.
The kernel occupies 385,024 bytes of the 393,216-byte allowance.
Both baseline smoke builds produced the same image.

The session self-test started from a disposable disk, saved a draft in
the original chat, created two more chats, renamed three and sent two
questions in one of the new chats. The first answer identified Paris.
The first boot completed 18 frames after opening, including two renewals,
three loads, 12 commits and close. It launched 54 tasks, identified the
device once, wrote 1,548 sectors and flushed 24 times. A cold boot
reproduced the reply and reader pixels without a write. The guest
reported restored resources and revoked authority.

The GTK test used an isolated desktop and Secret Service. An earlier
inference launcher produced a revision-4 profile. The new launcher
reached revision 16 in a single window, including a rename cancellation,
two new chats, a draft on another chat, a streamed answer, an Esc stop
and a subsequent answer. An independent boot verified the four titles,
message IDs, retained drafts, selected chat and unchanged disk.

A separate KVM test saved ten drafts under each of `--edit`, `--chat`,
`--inference`, `--stream` and `--session`. Each run renewed twice,
invoked no model and recovered revision 11 without writes. Closing QEMU
immediately after the last confirmed edit originally reset the socket
while the guest was being armed again. The launcher now recognizes a
successful process exit during the input wait. All five immediate-close
runs reproduced the reset and recovered the exact saved document.
Nonzero exit and disconnection after the reply begins still fail.

## Linux compatibility

The pinned Linux Antimatter Next renderer at
`4fb1b37db9541263f059f74ee6d4ab9786c9c9d7` received two controlled
snapshots. Both contained two streamed turns, four named chats and
synthetic saved metadata. The only difference was an F2 draft save in
an otherwise empty chat and the resulting root revision.

| Guest state | Native cold boot and Linux load | Two Linux autosaves |
| --- | --- | --- |
| Revision 12, 1,826 bytes, two drafts | Exact | The first save removed the empty unpinned chat and advanced to revision 13 |
| Revision 13, 1,878 bytes, three drafts | Exact | Both preserved the entire document byte for byte |

The retained snapshot SHA-256 is
`580217f292d93ce8e97d5019cf30266669a36f1f708e5b25a260e9dac8ca5e18`.
At this revision the Linux renderer calls `restorable()` in
`renderer/src/lib/pins.ts` before autosaving. A custom title alone does
not retain an empty unpinned chat. Anomalous keeps it on disk. Neither
Linux WebView run dispatched a model request. This comparison used
isolated copies and covered no shared live profile.

## Limits and refusal checks

On each of KVM and TCG, 28 independent cases used 39 boots. The two
engines agreed on the resulting synthetic disks. Tests included
malformed, stale and final-slot renewals, ID exhaustion, a spent reply
invitation, empty history, ID collision, timestamp overflow, escaped
titles, oversized input, failed title correction, older keyboard
methods and attempts to complete a create or rename as a model turn.

- One session issued 57 loads, renewed eight times and ran 114 tasks.
  It used one device, 228 distinct reported handles and no writes.
- A 13-chat test navigated beyond the visible sidebar. It created 12
  chats and renamed the oldest after scrolling. Four renewals and 13
  commits produced 1,677 sector writes and 26 flushes. A cold boot
  verified the updated document.
- The full lifetime test accepted 65,535 renewals, refused the next
  renewal, rejected its replay as stale and closed after 65,538 frames.
  No task launched and no disk was identified or accessed.

The pinned Matrix writer and independent reader verified 93 creates,
92 renames, 100 user posts and 110 assistant replies. The largest
successful create consumed 297,742 writer instructions. The corresponding
maximum for rename was 289,073. Eighteen management requests and eleven
earlier message cases reached expected structural or output limits.

The combined document still holds at most 16,363 bytes. Structural
limits can reject an update earlier. There is no chat deletion, paging
of history or wall-clock creation service in this preview. The model
runs on the trusted Linux host and sees the selected bounded prompt.
The [original reader comparison](2026-12-20%20Native%20Antimatter%20ELF%20Baseline%20Log.md)
remains the reproducible baseline for the
[paused Linux ELF checkpoint](../Overview/Current%20State.md#paused-linux-elf-checkpoint--task-id-registration).

## Regression evidence

Both QEMU engines passed all six packaged workloads. The original
reader matched the reference exchanges, navigation frames, disk and
shutdown accounting. A separate 200 ms model deadline left the user
message intact. The next explicit post received a reply and cold boot
dispatched no further call.

Each engine ran 50 additional stream cases over 64 boots. The first
comparison captured one TCG cancellation mid-repaint. Its status already
read **Cancelled** while the bottom row still showed the previous hint.
The second run required four successive matching frames and another
match after capture. Settled pixels agreed across engines. The two runs
had identical wire transcripts and disk results for each case, with
2,190 stream acknowledgements per engine. A separate 44-line response
test also matched across engines after cancellation, scrolling and
reopening.

The 39 repository targets passed, including the required boot suite,
normal-image exclusion and both engines for the native renderer. The
baseline configurations passed 726 kernel, 97 runtime and 167 executor
tests. The separate host executor run passed 165 tests. The earlier
profiles reproduced 2,861 probe receipts. Matrix retained 45 invocation
matches across 38 roots. VirtualBox could not run because the host
driver was inaccessible to this user.

After the launcher close fix, a fresh source copy passed the complete
`make check` sequence again. Its 450 recipe lines included all 24
Antimatter launcher tests. Both packaged six-mode runs and the isolated
GTK and Linux comparisons also passed with the final launcher.
