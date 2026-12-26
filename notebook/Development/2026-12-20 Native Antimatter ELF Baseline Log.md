---
title: "Anomalous — Native Antimatter ELF baseline"
date: 2026-12-20
tags: [nil, matrix, antimatter, renderer, native-abi, storage, elf]
status: active
---

# Native Antimatter ELF baseline

The repeatable comparison starts with an empty guest disk, saves two
synthetic chats, reads them back, exercises the keyboard and boots
another guest against the same disk. It works without a WebView or
network adapter. The separate interactive test connects the Linux
WebView to the same Anomalous conversation service.

[ADR 0191](../../docs/adr/0191-qualify-the-native-antimatter-elf-baseline.md)
defines the boundary. The full guest application milestone in
[ADR 0131](../../docs/adr/0131-prioritize-native-antimatter-next.md)
remains open. The [Linux loader checkpoint](../Overview/Current%20State.md#paused-linux-elf-checkpoint--task-id-registration)
still ends after reply 19 at `92599dcdf9720e95fe0031102ce71abbc8e5275c`.

## Rebuild the reference

Use Antimatter Next revision `4fb1b37db9541263f059f74ee6d4ab9786c9c9d7`
and NIL SDK revision `4dad0512dfd3fa4e351f2816196cb48956f5442e`.
The two preparation scripts read these commits from local Git history.
Set `APP` and `SDK` to those repositories, `NIL_BIN` to the directory
containing the pinned compiler and interpreter, and `SERVER` to the
packaged Linux release's `share/antimatter/server.nil`. The scripts check
input identities and refuse to overwrite an existing output. Keep the
derived packages and comparison records in private storage.

From the Anomalous checkout, with the project toolchain, Python 3,
QEMU x86-64 and qemu-img available on Linux, run

```sh
umask 077
fixtures=$(mktemp -d)
export ANOMALOUS_NATIVE_RENDERER_BASELINE_FIXTURES="$fixtures"
python3 -B scripts/prepare_conversation_reader.py \
    --app "$APP" --sdk "$SDK" --bin "$NIL_BIN" \
    --output "$fixtures/conversations.re"
python3 -B scripts/verify_conversation_matrix.py \
    --app "$APP" --sdk "$SDK" --bin "$NIL_BIN" --server "$SERVER" \
    --output "$fixtures/save.re"
make native-renderer-baseline-smoke
make native-renderer-baseline-image
python3 -B scripts/preview_native_antimatter.py --self-test \
    --receipt "$fixtures/tcg.json"
```

With access to KVM, repeat on the same machine and compare

```sh
python3 -B scripts/preview_native_antimatter.py --kvm --self-test \
    --receipt "$fixtures/kvm.json"
python3 -B scripts/compare_antimatter_receipts.py \
    "$fixtures/tcg.json" "$fixtures/kvm.json"
```

For a window, run `python3 -B scripts/preview_native_antimatter.py`.
Use Up and Down to change chats and Page Up and Page Down to scroll.
Close QEMU to exit. The initial sample is installed through the guest's
normal save path. Browsing never writes state. By default the encrypted
disk is temporary. Use `--profile "$HOME/.local/share/anomalous-reader"`
to keep a separate profile with `secret-tool` and an unlocked Secret
Service. Use an owner-only directory. Losing the key makes that volume
inaccessible. Preserve the original version-4 disk separately. There
is no automatic import. Only boot trusted images. Threshold checksums
can detect corruption but do not authenticate executable code.

## Reference identities

| Artifact | SHA-256 |
| --- | --- |
| Packaged server | `8970f2dfe1cf907dbce108fb310f79a3fe361c807867d1fbe6b7735045d7eb95` |
| Packaged desktop | `57d6de76c0b4f6324aee8ed028e81ef98a9d58da39a8d53087567baef8d38175` |
| Linux WebView provider | `0338ae617c6e2c1c5e2e52a6c73dddc556442d681d57a66cefe538fa46df04a8` |
| Profile 60, 53,521 bytes | `981b150b3d9a3f59fd77ef611c4413a146403fb56bab579f75f74dfacf591f89` |
| Profile 61, 129,328 bytes | `6aad5a4bfc0ebd9e7253b95e199e55e360fc0c54221b0c27d6aea394e604e723` |
| Qualified guest image | `64eaba0c277588ffe93e4ba9bda03bc0f7909d4f397d21e06f346a5b55d1792b` |

The guest reserves 50 code pages, 480 arena pages and 320 stack pages.
The measured executable segment used 191,384 bytes. The largest recorded
stack frame was 862,216 bytes. That measurement describes a single
frame. A full call chain may require more space.

## What to compare

| Observation | Native result on both KVM and TCG |
| --- | --- |
| Empty load | 106-byte success envelope at revision 0 |
| First update | 1,256-byte proposal, 1,303-byte reply at revision 1 |
| Read after save | Exact saved envelope, including the draft |
| Keyboard | Down changed the selection, Page Down changed the transcript, inverse keys restored the initial frame |
| Cold reopen | Same 1,303 bytes, initial frame and logical disk |
| First boot | Eight retired tasks, one commit, 129 sector writes and two flushes |
| Second boot | Two retired tasks, no writes, grants revoked and resources restored |

The saved reply digest was
`0dcb493a7097b0c4285d9bf851ec306f97e5fd4336ed88bfb9f11f886bb3b556`.
The independently rebuilt packages yielded the same observations.
The comparison rejected each of 41 individual field mutations.

For a future ELF run, replay the argument bytes from `sample()` in the
[guest preview](../../scripts/preview_native_antimatter.py) with compact
JSON separators. Capture the empty load, save, reload and cold load in
that order. Use the same schema and identify the actual target. Run
the [comparator](../../scripts/compare_antimatter_receipts.py) with
`--application-only` for that cross-target comparison. It checks the
four request and reply lengths and digests. Verify the actual boot,
absence of host fallback, permissions, recovery and presentation
independently. Matching a receipt cannot prove where a program executed.

The record includes per-request wall times from send through receipt
of the full response. These include COM2 transport and VM scheduling.
They exclude boot and volume creation. The captures overlapped other
builds and establish no performance threshold.

## Qualification notes

- The compiler produced 64 functions. Sixty match the Linux server's
  resolved instructions and signatures. The entry point, output wrapper,
  snapshot input and save boundary change to remove direct durable I/O.
  The 21 public vectors matched both SDK forms, including six refusals.
  Nineteen also fit the Rust reference. The larger replay matched 251
  cases on the host and freestanding target, and 63 archived WebView
  saves matched the SDK and native executor.
- Editing all drafts in a 20-thread example took 269,355 instructions.
  The earlier 262,144 limit was too low. Only saves receive the higher
  budget. A repeat of the same 20-thread state performed no second
  publication.
- A small but structurally complex candidate once passed the writer
  and failed on the next read. Separate precommit reader execution
  now rejects it without changing disk bytes. The same holds for an
  invalid display projection. On each accelerator, 23 storage cases
  covered 16,363-byte success, one byte over, no-op, torn records,
  repair, generation gaps, damaged padding and legacy media.
- A real GNOME Keyring on an isolated, disposable D-Bus session
  provisioned and reopened both preview volumes. A fresh key lookup
  recovered the exact reply and first frame. Wrong keys, missing keys,
  unsafe directories and raw disks failed closed. Tests left the
  interactive user's keyring untouched. Two automated GTK launches
  using the temporary keyring reopened the same encrypted WebView
  preview. The second preserved every logical sector.
- The standalone GTK window accepted keyboard navigation and closed
  normally. The Linux WebView integration submitted a message through
  a loopback-only Qwen3-0.6B provider with model tools disabled. The
  two guest sessions completed 13 calls with no relay failures. A cold
  guest recovered the six-message conversation at revision 4. The
  separate Code test edited and read back a text file. It rejected a
  stale revision and seven out-of-scope operations. The two example
  files are disposable. The main Linux profile had no conversation
  file. Closing during startup drained already accepted saves.

The unmodified Linux renderer and the local service harness are private
integration inputs. The reproducible public preview targets the guest
reader. It has bitmap text, local navigation and no text entry, file
editor or inference runtime.

## Regression run

All 449 commands in `make check` completed in order. The baseline
ran 721 kernel tests, 80 native runtime tests and 167 executor tests.
The all-features kernel run passed 849 tests, and xtask passed 520.
All 38 additional qualification targets passed on the final sources.
The earlier NIL replay matched 2,861 observations, and all 45 bundled
file and time invocations matched. VirtualBox's unit tests ran, but
the host driver was inaccessible for a VirtualBox boot.

An earlier development image stopped during a TCG commit while other
builds were running. The host received an incomplete response and
no successful acknowledgement. The same image passed on retry. The
cause remains unknown. The final image passed both accelerator runs
and all 46 recovery checks. Retain the incomplete-response case as
a reason to check cold recovery before retrying an interrupted save.
