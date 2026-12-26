---
title: "Anomalous — Native Antimatter draft editing"
date: 2026-12-20
tags: [nil, matrix, antimatter, renderer, native-abi, input, storage, elf]
status: active
---

# Native Antimatter draft editing

The guest now owns the draft buffer, keyboard handling, framebuffer,
Matrix update and independent NIL readback. The Linux launcher provides
the VM, bridge and encrypted volume. Saving changes only the local
draft. Sending prompts, model execution, workspaces and the full
Antimatter WebView remain outside this guest.

[ADR 0192](../../docs/adr/0192-edit-antimatter-drafts-from-the-guest-keyboard.md)
defines the editing contract. Keep the
[reader comparison](2026-12-20%20Native%20Antimatter%20ELF%20Baseline%20Log.md)
at `696c828e52a510832d71dd0bf861305d8f4247f0` as the original workload.
The [Linux ELF checkpoint](../Overview/Current%20State.md#paused-linux-elf-checkpoint--task-id-registration)
has not moved.

## Try it

Follow the reader comparison's fixture preparation instructions. Use
the same pinned editions and set `ANOMALOUS_NATIVE_RENDERER_BASELINE_FIXTURES`
to the private directory containing `conversations.re` and `save.re`.
Build and run the disposable test from the Anomalous checkout.

```sh
make native-renderer-baseline-image
python3 -B scripts/preview_native_antimatter.py --edit --self-test
```

Append `--kvm` to use hardware acceleration. For an interactive GTK
window remove `--self-test`. For persistence use a new private directory,
`secret-tool` and an unlocked Secret Service on Linux.

```sh
python3 -B scripts/preview_native_antimatter.py --edit \
    --profile "$HOME/.local/share/anomalous-drafts"
```

Without `--profile`, the disk disappears when the launcher exits. Keep
the profile's keyring entry with the encrypted disk. Use only a trusted
image and one writer. A new profile starts with two synthetic chats.

| Action | Keys |
| --- | --- |
| Choose a chat or read its messages | Up, Down, Page Up, Page Down |
| Start editing the selected draft | F2 |
| Move the caret | Left, Right, Home, End |
| Replace the entire draft | Ctrl+A, then type |
| Erase | Backspace or Delete |
| Save a changed draft | Enter, then wait for **Saved** |
| Cancel without a disk update | Esc or Enter on unchanged text |

The guest accepts one line of up to 1,024 printable US ASCII bytes.
An incompatible existing draft remains readable with the bitmap font's
usual fallback. It cannot be overwritten here. All chats still share
the 16,363-byte canonical document limit and independent structural
limits. A full field requires deletion or cancel. A rejected update
leaves the previous durable revision intact. If the draft remains
editable, shorten it and press Enter again or discard it with Esc.

The launcher reopens QEMU on the same encrypted disk after three
ordinary saves on a newly seeded VM and five on a reopened VM. Refusals
also use requests. A session that runs out of retries leaves the unsaved
draft visible until close. Navigation is local. After a reboot the
persisted active chat opens, so select the other chat to see its draft.

## What ran

The tested code was `ecaa029e364461f4ce31edfa11b76cebb184d025`. The
image SHA-256 was
`06712878695bf0b27caf356230696235383fbcb5a1377919db8e7dbd43ea85bf`.
The kernel occupied 364,544 bytes under Threshold's 393,216-byte limit.
The workload already spans the loader boundary so this image omits
the artificial padding used to exercise small kernels.

The editing self-test used a disposable encrypted disk on KVM and
TCG. It verified cancellation, an unchanged submission, insertion,
deletion, punctuation, replacement and a second update to the same
locally selected chat. Each reply matched the entire expected document.

| Observation | Result |
| --- | --- |
| Fresh VM | Seed at revision 1, three keyboard saves through revision 4 |
| First boot | Three loads, four commits, 22 retired tasks, 516 sector writes and eight flushes |
| Independent cold boot | Same reply, opening frame and logical disk, two retired tasks and zero writes |
| Original reader self-test | Both engines matched the pinned exchanges, navigation frames, disk and shutdown counters |

Use `--self-test --receipt FILE` without `--edit` for the original
comparison. Keep those receipts separate from editor tests.

Additional checks used synthetic fixtures and disposable profiles.

- The profile-61 writer and both SDK forms agreed on 35 updates.
  Sixteen lossy cases were refused. The most expensive measured
  update used 277,213 of 524,288 instructions.
- Each engine passed 11 refusal and recovery cases. They included an
  oversized proposal, a correction at the same caret, unrepresentable
  drafts and exhaustion of retries. A separate typing test edited
  153 characters, cleared the draft and reopened the empty text.
- A private fault-injection build interrupted a draft while Shift was
  held. Both engines kept the caret, cleared the modifier and ignored
  Enter until the user changed the text. Esc left the disk unchanged.
  A forced controller timeout kept the text on screen and returned
  one bodyless refusal. The sampled IRQ1 mask stayed set throughout.
- A disposable Secret Service on a private session bus reopened the
  encrypted profile at revision 4 after a second key lookup. The test
  used no existing desktop keyring entries. Two interactive launches
  with the same persistent profile edited both chats. A third guest
  recovered both exact drafts and performed no further disk writes.
- In isolated GTK windows, ten edits survived two automatic restarts.
  Shortening a rejected draft in place produced the exact 16,384-byte
  envelope on cold reopen. Closing after refusal or using all retries
  preserved the old revision. With QEMU's PS/2 controller disabled, the
  launcher reported editing unavailable once and waited for close.
