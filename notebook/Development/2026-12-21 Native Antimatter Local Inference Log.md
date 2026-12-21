---
title: "Anomalous — Native Antimatter with local inference"
date: 2026-12-21
tags: [nil, matrix, antimatter, renderer, native-abi, input, storage, inference, elf]
status: active
---

# Native Antimatter with local inference

[ADR 0194](../../docs/adr/0194-correlate-local-model-replies-with-native-posts.md)
connects a guest keyboard post to a local model on the Linux host.
Anomalous renders the conversation, checks input and proposals, runs
the pinned Matrix services through NIL and verifies publication. The
host launches QEMU, handles the plaintext bridge and encrypted disk,
and runs Qwen3-0.6B on the CPU. This preview does not run a model
inside the kernel or host the full Antimatter Next application.

## Try it

Prepare the two private Matrix editions following the
[reader reference instructions](2026-12-20%20Native%20Antimatter%20ELF%20Baseline%20Log.md#rebuild-the-reference).
Set `ANOMALOUS_NATIVE_RENDERER_BASELINE_FIXTURES` to that directory.
The launcher also needs Python 3.11 or later, util-linux unshare and
setpriv, iproute2, user namespaces, an executable /tmp and trusted
local copies of the following inputs.

| Input | SHA-256 |
| --- | --- |
| Qwen3-0.6B-Q8_0.gguf, 639,447,744 bytes | `e150ed544dfe6016930c026a93913a5e3184181ebfe6ab2223ae01dd0491784c` |
| llama-server and library set | `3a02ecdd73b0be08957de94b0a89f5c132af9267dd02c95d2190847d9faf6293` |
| Tested Threshold image | `19e01913c0d595355a019dcd45dd3cc42d1c801333bab0fca76567398bbb33b8` |

The [local adapter](../../scripts/antimatter_local_model.py) stages
`llama-server` and each filename containing `.so` in a private directory.
Its set digest covers each sorted filename, a zero byte and the binary
SHA-256 digest of that file. The model stays open by descriptor.
Keep the trusted files immutable while testing. Define `RUNTIME` as the
directory containing the exact runtime set and `MODEL` as the GGUF path.

```sh
make native-renderer-baseline-image
python3 -B -m unittest discover -s scripts -p 'test_antimatter*.py'
python3 -B scripts/preview_native_antimatter.py --inference \
    --runtime "$RUNTIME" --model "$MODEL" --self-test
python3 -B scripts/preview_native_antimatter.py --inference \
    --runtime "$RUNTIME" --model "$MODEL" --kvm \
    --profile "$HOME/.local/share/anomalous-inference"
```

Omit `--kvm` for software emulation. Omit the profile option for a
disposable disk. For persistence use an owner-only directory, one writer,
secret-tool and an unlocked Secret Service. Keep the keyring item with
the encrypted disk. Use only a trusted launcher and guest image.

A fresh profile opens an empty chat alongside sample field notes. Press
F2 and type a question. Enter saves a draft, Esc cancels and Ctrl+Enter
posts and asks Qwen3. The guest shows **Thinking** after the post is
durable and **Answered** after the completion is durable. Use Up and
Down to switch conversations and Page Up, Page Down, Home or End to
read the transcript. Wait for confirmation before closing. QEMU may
automatically reopen on the same disk after the first exchange and
after two exchanges on subsequent boots. Draft saves and refusals use
the same eight-frame session budget.

## Reproduction results

Both KVM and TCG ran the disposable inference self-test. It exercises
cancellation, an unchanged draft, saving a question, posting the saved
draft, a real model call, exact assistant publication, reload and cold
boot. The prompt asked for the capital of France. The answer included
Paris. The first boot ran 22 program tasks with four commits, 516 sector
writes and eight flushes. The reopened guest ran two tasks and made no
writes. Both engines also passed the separate local chat, draft and
reader workloads. The original comparison matched the pinned exchanges,
navigation frames, disk and shutdown accounting.

An isolated GTK session used a private Secret Service profile. I saved
a draft, posted it, let QEMU reopen automatically, then closed the window
and launched it again. The follow-up asked which river runs through the
city. Qwen answered the Seine. A separate cold read recovered revision
6, both pairs of messages and the untouched field notes draft.

An independent KVM trial started with synthetic sibling metadata. The
worker received one message, then three. The guest recovered the same
1,641-byte response after a cold boot. Stock Linux Antimatter Next at
`4fb1b37db9541263f059f74ee6d4ab9786c9c9d7` rendered both turns.
Its load and two autosaves reproduced the complete response with SHA-256
`ac5a9e48bd023976df34c7af1c67f1ad9bffa46a902d38e6a96d0754287ee932`.
No Linux WebView generation call occurred. This checks the snapshot
format and rendering independently of the guest's local model adapter.

## Failure and boundary tests

- The Matrix writer, both pinned SDK implementations and independent
  reader agreed on 100 user posts and 110 assistant replies. Checks
  rejected 44 invalid inputs, 29 altered readbacks and 11 over-limit
  writes. The largest accepted document measured 16,363 bytes.
- Each QEMU engine passed 33 cases across 43 boots including ten cold
  reopens. Seven completion frames were accepted. Of 60 refusals, 59
  launched no tasks. One ran the writer pair and refused a 16,364-byte
  result. Refusals preserved the committed conversation. Cases included
  no pending turn, replay, stale or skipped IDs, draft-only and local
  posts, intervening requests, invalid UTF-8, controls and ID collisions.
- A separate two-boot test on each engine restored the exact tail pixels
  of a 44-line answer on rearming. Page Up and Page Down round-tripped.
- A forced 200 ms provider deadline on both engines produced **No reply**
  with the user post intact. A new post received a real response. The
  cold reopen preserved both user posts and the sole assistant response.
  No automatic retry occurred.

## Remaining limits

One prompt fits 1,024 printable US ASCII characters on one line. The
provider sees at most 16 recent eligible messages and 3,072 UTF-8 content
bytes. It has 60 seconds and 256 generated tokens. Incomplete replies
and text exceeding 2,048 UTF-8 bytes are refused. The complete document
and Matrix structural limits still apply. A post can fit without enough
space for an answer. The bitmap font has a fallback for unsupported
characters and displays Markdown literally. Replies arrive as one unit.

The full [native application milestone](../../docs/adr/0131-prioritize-native-antimatter-next.md)
and the [paused Linux ELF checkpoint](../Overview/Current%20State.md#paused-linux-elf-checkpoint--task-id-registration)
remain separate. This inference test is opt-in and does not replace
the deterministic reader comparison.
