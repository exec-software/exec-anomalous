---
title: "Anomalous — Native Antimatter history"
date: 2026-12-21
tags: [nil, matrix, antimatter, renderer, native-abi, input, storage, inference, elf]
status: active
---

# Native Antimatter history

[ADR 0197](../../docs/adr/0197-page-native-antimatter-history.md)
adds 24 independent conversation pages to the original one. The guest
selects the active page. The application still sees a single canonical
conversation document per load, edit or model turn.

## Try it

Use the fixtures, trusted runtime and model from the
[local inference instructions](2026-12-21%20Native%20Antimatter%20Local%20Inference%20Log.md#try-it).
Close any previous guest using the same profile. Earlier profiles open
on page 1 without conversion. Once another page has saved data, older
launchers refuse that profile. Keep using `--history` for it.

```sh
make native-renderer-baseline-image
python3 -B -m unittest discover -s scripts -p 'test_antimatter*.py'
python3 -B scripts/preview_native_antimatter.py --history --self-test \
    --runtime "$RUNTIME" --model "$MODEL"
python3 -B scripts/preview_native_antimatter.py --history --kvm \
    --runtime "$RUNTIME" --model "$MODEL" \
    --profile "$HOME/.local/share/anomalous-inference"
```

Omit `--profile` and the directory for a disposable disk. Omit `--kvm`
to use TCG. The self-test always creates a disposable disk.

1. Focus QEMU. Press F8 to move to page 2. On an empty page press
   Ctrl+N to start a chat. Use F3, Ctrl+A and Enter to change its title.
2. Press F2 to edit. Enter saves a draft. Ctrl+Enter posts a question
   and asks Qwen3 on the Linux host. Esc cancels editing or stops a
   streaming answer. Finish or cancel before changing pages.
3. Wait for the save to finish. Press F7 to return to the first page.
   Use F8 to revisit the second page. Try the same after closing QEMU
   and restarting the launcher. Each boot begins on page 1.

The sidebar reports bytes in the last verified document. Titles, drafts,
messages and metadata all count. Each document has a 16,363-byte ceiling.
Matrix collection and node limits can refuse a dense update sooner.
If a page fills, use another page for a new chat. The guest keeps the
original transcript intact. A single conversation cannot span pages.

## Capacity and recovery

The version-5 kernel used 389,120 of Threshold's 393,216 file bytes.
The packaged image and the separate baseline smoke build had identical
SHA-256 digests. All disk experiments used synthetic state.

An independent COM2 driver sent keyboard requests to the guest on KVM
and TCG. Nine cases per engine used 32 boots in total, including 14
cold reopens. Each action compared the full 1 MiB disk against a separate
model, including inactive generations and guards. The traces and final
disks agreed across the two engines.

| Exercise | Observed result |
| --- | --- |
| Guest updates across three pages | 26,467 document bytes survived cold reopen. |
| All 25 pages preloaded at the ceiling | 409,075 bytes were read exactly without a write. |
| Full documents | Four refused creations left the documents intact. A new page still accepted Ctrl+N. |
| Damaged secondary records or incomplete first write | Sixteen refused loads left the original selection intact. A subsequent edit targeted the original page. |
| Interrupted replacement | A valid older generation recovered and could be updated. |
| Legacy edits on secondary pages and unsolicited streams | The guest withheld update authority, including 44 rejected streams. |

The runs recorded 904 task launches, 280 successful page changes and 32
commits across both engines. Separate store tests interrupted each
publication command and checked page identity, padding, record parity,
checksums, write barriers and exact no-ops.

## Desktop and Linux comparison

The packaged GTK test used a private desktop, session bus and Secret
Service. The previous session launcher saved a draft on page 1. The new
launcher opened the same encrypted disk, created chats on pages 2 and 3,
and kept F8 from interrupting a draft. A real streamed answer and a draft
survived the switch. The original disk region stayed byte-identical.
A fresh process started on page 1 and reproduced the saved page-2 frame.
Revisiting the saved pages wrote nothing.

A separate comparison started with two empty pages. Each guest page
created its own first chat, saved a title, posted a different question,
stored an answer and saved a draft. Thread and message IDs, creation
order and revisions overlapped. One Linux model worker handled both
questions. Each request included only the intended question. Ten
commits used 810 sector writes and 20 flushes. The second boot reopened
both documents with six task launches and no writes.

Linux Antimatter received each canonical document in a separate temporary
profile. Its two initial loads and four automatic save responses matched
the 435-byte and 430-byte guest snapshots exactly. The Linux windows
showed the correct titles, answers and drafts. This verifies individual
page content. The guest owns page selection and disk recovery. The
[original reader](../../docs/adr/0191-qualify-the-native-antimatter-elf-baseline.md)
remains the reproducible Linux ELF comparison.

## Close and reopen

An immediate-close test saved ten drafts on page 2 and reached revision
11 across three renewals. A transport reset while waiting for the next
action ended the interactive run cleanly. The next boot recovered the
exact documents on pages 1 and 2 without any model call, commit, write
or flush. All five earlier editing modes matched the previous package's
page-1 disk, frame, snapshot, request sequence and terminal counters.

## Regression checks

Both packaged seven-mode runs passed on KVM and TCG. The original
reader matched the reference exchanges, navigation frames, disk and
shutdown accounting. The isolated GTK test used three normal window
closes and its own temporary keyring. No personal profile was opened.

All 38 separate boot and comparison targets passed, including normal
image exclusion. The baseline passed 730 kernel, 98 runtime and 167
executor tests. The host executor passed 165 tests. Earlier profiles
reproduced 2,861 exact probe receipts and all 45 Matrix invocations
across 38 roots. VirtualBox could not run because the host driver was
inaccessible to this user.

The full `make check` run completed all 450 recipe lines in order,
including 32 launcher tests and 858 all-features kernel tests. All
39 targets passed on their first run against the same code snapshot.
