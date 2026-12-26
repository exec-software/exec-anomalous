---
title: "Anomalous — Native Antimatter streaming"
date: 2026-12-21
tags: [nil, matrix, antimatter, renderer, native-abi, input, storage, inference, elf]
status: active
---

# Native Antimatter streaming

[ADR 0195](../../docs/adr/0195-stream-native-assistant-previews.md)
adds a cancellable assistant preview in the Anomalous window. A local
Qwen3 worker stays available on the Linux host across successful
requests. The guest receives bounded text increments and displays them
without sending a partially constructed message to Matrix.

## Try it

Use the two Matrix editions and the exact runtime and GGUF in the
[local inference instructions](2026-12-21%20Native%20Antimatter%20Local%20Inference%20Log.md#try-it).
Close any existing launcher before reusing its encrypted profile.

```sh
make native-renderer-baseline-image
python3 -B -m unittest discover -s scripts -p 'test_antimatter*.py'
python3 -B scripts/preview_native_antimatter.py --stream --self-test \
    --runtime "$RUNTIME" --model "$MODEL"
python3 -B scripts/preview_native_antimatter.py --stream --kvm \
    --runtime "$RUNTIME" --model "$MODEL" \
    --profile "$HOME/.local/share/anomalous-inference"
```

Omit `--kvm` for TCG. Omit the profile option for a disposable disk.
Use F2 to compose. Enter saves the draft. Ctrl+Enter sends the current
line to the local model. Try asking it to count from one to two hundred
in words, then press Esc while it counts. The user message stays.
The unfinished count disappears. Send a different question and reopen
the profile to check the saved transcript.

| Window state | What has reached disk |
| --- | --- |
| Thinking | User post |
| Streaming | User post. The visible assistant text is a preview |
| Cancelled or No reply | User post only |
| Answered | User post and one complete assistant response |

The eight-frame session limit still applies. Heartbeats and fragments
share one completion request. QEMU may reopen automatically on the
same disk after an exchange. The launcher also reports cancellation
and confirmed revisions on its terminal. If storage confirmation
fails, check the recovered revision before sending again.

## What ran

The tested Threshold image has SHA-256
`525b0cf8f4a21d9202db99af2515d3d64049b38243deaf0e487572122c2f6f63`.
Its kernel occupies 385,024 bytes of the 393,216-byte image allowance.
No change to the Matrix packages, disk format or normal boot was needed.

- The streaming self-test on KVM and TCG saved a draft, posted it and
  displayed at least two previews of a real answer before committing it.
  A second boot recovered the exact reply and frame. On a third boot
  the test posted a follow-up, sent Esc after the first visible fragment
  and confirmed a bodyless refusal with zero tasks and no publication.
  A fourth boot recovered the user post without an assistant reply.
- A two-turn KVM run sent a question about France and a follow-up
  asking about the river through its capital. One worker and one
  server handled both requests. The prompts contained one and three
  messages. The guest showed three then four updates and committed
  the Paris and Seine answers. Update counts depend on scheduling.
- The 1,641-byte response had SHA-256
  `ac5a9e48bd023976df34c7af1c67f1ad9bffa46a902d38e6a96d0754287ee932`.
  This matched the previous whole-answer run, encrypted cold reopen,
  stock Linux Antimatter Next load and two autosaves. The Linux
  WebView dispatched no new model calls.
- A separate provider-only run observed first text after 695 ms on
  startup, 99 ms for the contextual follow-up and 55 ms for a fresh
  independent prompt on the same server. These single-host observations
  exclude UART, framebuffer and disk work. They are not service targets.

## Encrypted profile handoff

A disposable Secret Service profile began with the previous whole-reply
launcher in a real GTK window. The streaming launcher opened that profile
and answered a follow-up using the earlier exchange. Esc stopped a long
response at revision 7. After automatic QEMU reopen a new question
received a complete answer at revision 9. An independent read confirmed
the two consecutive user messages, one subsequent assistant reply and
the untouched sibling draft. No profile migration was necessary.

## Failure and boundary checks

Per QEMU engine, 50 cases used 64 disposable boots including 14 cold
reopens. Both engines produced identical wire and disk results. The
39 admitted streams exchanged 2,190 acknowledgements. Seven completed
assistant messages reached disk. Of 100 refused requests, 99 launched
no tasks. One accepted a valid finish and then refused a 16,364-byte
Matrix result. A 16,363-byte document and a 2,048-byte UTF-8 answer
each passed their respective boundary tests.

The suite exercised four Esc timings, a forced quit, wrong routes,
stale IDs, incorrect offsets, invalid text, nonzero padding, duplicate
records, and exhaustion of the 1,024-record limit. The last record
could finish but could not extend a stream. An additional two-boot test
on each engine showed eleven distinct preview frames for a 44-line
answer. Cancelling a later preview restored the exact prior transcript
pixels. Cold reopen and rearming restored the saved tail.

A separate 200 ms provider deadline test on KVM and TCG left the post
intact. A second explicit question received a real answer. Cold reopen
preserved the two posts and sole reply without another model request.

## Limits

The model runs on the trusted Linux host. It sees the explicit bounded
chat context and has no tools. The host handles plaintext and the model
worker can retain process memory between successful calls. A cancelled
active call discards that worker. Generation is serialized. The input,
font, token, deadline and document limits from the local inference
preview still apply. Cancellation ends when the guest accepts finish.
A partially displayed answer is never resumed.

The [native application milestone](../../docs/adr/0131-prioritize-native-antimatter-next.md)
and [paused Linux ELF checkpoint](../Overview/Current%20State.md#paused-linux-elf-checkpoint--task-id-registration)
remain open. The original deterministic reader still provides the ELF
comparison workload.
