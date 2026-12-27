---
title: "Anomalous — Native Antimatter thread continuation"
date: 2026-12-21
tags: [nil, matrix, antimatter, renderer, native-abi, input, storage, inference, elf]
status: active
---

# Continuing a native Antimatter conversation

[ADR 0198](../../docs/adr/0198-continue-native-antimatter-threads.md)
allows one conversation to grow across multiple documents on the existing
encrypted disk. The guest keeps earlier segments in place. The next
segment includes enough of the recent conversation for a follow-up
without reloading other pages into the model.

## Try it

Use the fixtures, trusted runtime and model from the
[local inference instructions](2026-12-21%20Native%20Antimatter%20Local%20Inference%20Log.md#try-it).
Close the previous guest before opening a persistent profile.

```sh
make native-renderer-baseline-image
python3 -B -m unittest discover -s scripts -p 'test_antimatter*.py'
python3 -B scripts/preview_native_antimatter.py --threads --self-test \
    --runtime "$RUNTIME" --model "$MODEL"
python3 -B scripts/preview_native_antimatter.py --threads --kvm \
    --runtime "$RUNTIME" --model "$MODEL" \
    --profile "$HOME/.local/share/anomalous-inference"
```

Without `--profile` the disk is disposable. Without `--kvm` QEMU uses TCG.
The self-test always uses a disposable disk.

1. Use Ctrl+N for a fresh chat. Press F2 to compose a question and
   Ctrl+Enter to send it. Wait for the answer.
2. Press F2 and write a follow-up. Press Enter to save it as a draft.
3. With the editor closed, press F9 once. Wait for **Saved**. The
   sidebar shows the parent and current page numbers. Check the recent
   messages and the unsent draft before posting.
4. Restart the launcher. Each boot starts on page 1. Use F8 to reach the
   continuation and F2 followed by Ctrl+Enter to send the question.
   F7 returns toward the original conversation.

F9 can start a separate branch each time. Use F7 and F8 to revisit a
saved branch. The operation carries at most 15 recent plain text messages
and 3,072 UTF-8 content bytes. The next question shares the prompt budget.
A linked thread can itself be continued. Older messages remain on their
original pages. A single page still holds up to 16,363 document bytes,
subject to the Matrix structural limits.

Only a saved plain text draft can be carried. A rejected edit stays in
the editor for correction. Cancelling that edit discards the unsaved
text. Continue before a page fills when possible. A chat must have a
qualifying local message and no workspace binding, directory or rich
draft. The search for a free page never wraps or passes an unreadable
page. Using secondary pages requires a history-aware launcher.

## Image budget

The initial build exceeded Threshold's 384 KiB kernel staging window.
Compiling the whole opt-in kernel for minimum size still exceeded the
limit. A separate minimum-size vessel experiment emitted an instruction
outside the qualified profile. Both experiments were discarded.
Sharing the bounded JSON append routine across call sites and removing
duplicate output literals kept the normal build settings, instruction
checks and linker limits intact.

The final file occupies exactly 393,216 bytes, including the embedded
vessel. The 163,840-byte text, 225,280-byte read-only data and 4,096-byte
data regions leave no spare staging page. Future additions need to
account for that constraint.

## Long conversation and recovery

A private COM2 driver used guest keyboard posts and controlled assistant
streams to grow one conversation to 18 distinct messages with 18,441
UTF-8 content bytes. That exceeds the single-document limit even before
counting JSON metadata. F9 created two continuations. The three documents
occupied 6,662, 8,922 and 8,922 bytes. Removing four carried context
copies during comparison recovered the original message sequence. KVM
and TCG agreed before and after a cold boot.

A separate 16,363-byte history selected a different chat from its
persisted active row. F9 skipped two occupied pages and carried only
the selected chat's 15 most recent messages and saved draft. Other
cases covered the exact 3,072-byte boundary, one byte over budget, an
older tool record, duplicate sequence numbers, stale link metadata,
and an unreadable intervening page.

## Window and model

A private GTK desktop and Secret Service opened a test profile written
by the preceding history package. The original conversation and an
unrelated chat occupied pages 1 and 2. F9 ignored a press inside the
editor. At idle it continued the first conversation on page 3 without
a model request. It refused the unrelated chat with no messages.
After a restart the new page reproduced the same guest frame. A
follow-up and a second F9 led to page 4. A fourth boot recovered all
four pages without inference or disk changes. Original and neighboring
disk regions remained byte-identical.

A separate run restarted both the VM and Qwen3 worker between the first
answer and the follow-up. The worker received the original question,
the original answer and a follow-up asking which city it had named.
It identified Paris without the follow-up specifying the city. The
third boot dispatched no model calls and wrote nothing.

| Linux comparison | Canonical document bytes | Exact responses |
| --- | ---: | ---: |
| Source chat with follow-up draft | 450 | 3 |
| New segment before sending the draft | 548 | 3 |
| New segment after the answer and another draft | 721 | 3 |

Three isolated stock Linux WebViews each loaded one canonical document
and autosaved twice. Every response matched, including the continuation
metadata. The guest owns the page layout and F9 operation. Linux still
hosts the model worker. This comparison covers application data and
leaves the [ELF baseline](../../docs/adr/0191-qualify-the-native-antimatter-elf-baseline.md)
unchanged.

## Independent checks

Fifteen cases per engine covered 46 boots, including 16 cold reopens.
The two engines agreed on all traces, terminal counters and complete
1 MiB disk comparisons. They recorded 36 successful continuations,
62 refused continuations, 116 rejected unsolicited streams, 82 commits
and 1,152 tasks. A chat occupying a full 16,363-byte document refused
another creation, then successfully continued and accepted a post on
a new page. The original document remained unchanged through recovery.

## Closing immediately after F9

A separate run closed QEMU as the launcher armed the next request
after a verified 402-byte status-9 reply. KVM reset the socket and TCG
returned EOF. Both launchers exited cleanly. The KVM close interrupted
the final diagnostic line after 38 bytes. The complete wire response,
pre-reply candidate and commit evidence, and subsequent cold retrieval
agreed. Both engines recovered the original and the copied draft with
identical disk and frame results. Neither dispatched a model or wrote
during cold recovery.

## Regression checks

The packaged eight-mode tests passed on KVM and TCG. The original
reader still matched the reference exchanges, navigation frames,
disk and shutdown accounting. A separate baseline build produced the
same image as the packaged one. All 38 standalone boot and comparison
targets passed, including the normal-image exclusion check.

The baseline configurations passed 730 kernel, 102 runtime and 167
executor tests. The separate host executor run passed 165 tests.
Earlier profiles reproduced 2,861 exact probe receipts. Matrix retained
45 invocation matches across 38 roots. VirtualBox could not run because
the host driver was inaccessible to this user.

The full `make check` run completed all 450 recipe lines in order,
including the 39 launcher tests. All 39 repository targets passed on
the first run against the same code snapshot.
