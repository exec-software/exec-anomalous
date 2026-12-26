---
title: "Anomalous — Antimatter conversation comparison baseline"
date: 2026-12-21
tags: [native-abi, antimatter, nil, matrix, linux, elf, comparison]
status: active
---

# Antimatter conversation comparison baseline

[ADR 0201](../../docs/adr/0201-freeze-antimatter-conversation-comparisons.md)
freezes the conversation behavior we can measure today. The original reader
is still the smallest comparison. The second workload adds two turns,
drafts, creation, rename, continuation, failed saves and cold recovery.
The stock WebView, full workspace and model still run outside the guest.

## Run it

Follow the [fixture instructions](2026-12-20%20Native%20Antimatter%20ELF%20Baseline%20Log.md#rebuild-the-reference)
for the pinned profile-60 reader and profile-61 writer. Keep the two
packages in a private directory and set
`ANOMALOUS_NATIVE_RENDERER_BASELINE_FIXTURES` to that directory. The
one-command smoke builds the normal comparison image, boots four times
on TCG, checks both references and removes its temporary receipts.

```sh
make native-renderer-comparison-smoke
```

To retain the records outside the checkout and compare with KVM, run

```sh
umask 077
proof=$(mktemp -d)
make native-renderer-baseline-image
for engine in tcg kvm
do
    set --
    if [ "$engine" = kvm ]; then set -- --kvm; fi
    python3 -B scripts/preview_native_antimatter.py --self-test "$@" \
        --receipt "$proof/reader-$engine.json"
    python3 -B scripts/preview_native_antimatter.py --self-test "$@" --replay \
        --receipt "$proof/replay-$engine.json"
done
for test in reader replay
do
    python3 -B scripts/compare_antimatter_receipts.py \
        "$proof/$test-tcg.json" "$proof/$test-kvm.json"
done
```

A single file argument to the comparator verifies the complete native
reference against the pinned values. For an independent candidate, pass
the native file first. Add `--application-only` for the exact portable
comparison. It still checks the native reference in full. Use
`--linux-bridge` only with a separately observed Linux host receipt.
The Linux bundle, WebView harness and recorded private sessions are
separate integration inputs.

## Native observations

The unpadded disk SHA-256 was
`0a7ca9df048a55e65a7a711ebad62d9f9c3b2977f55f59b17c46b5503cf695c0`.
The 3 MiB residency test image was
`20ae2ea05dc91b9cce617454e942d969db2353677118b48e238d0956b5ac20fb`.
Both KVM and TCG reproduced the same version-2 application and native
sections on both images. The normal reader also matched the earlier
version-1 reference. No timing comparison was made.

| Pass | Application exchanges | Retired tasks | Commits | Sector writes | Flushes |
| --- | ---: | ---: | ---: | ---: | ---: |
| First boot | 19 | 58 | 10 | 714 | 20 |
| Cold boot | 8 | 16 | 0 | 0 | 0 |

The guest saved the initial sample, posted a question and received a
fixed answer. It saved a follow-up draft, then created and renamed an
unrelated chat on page 2. F9 from page 1 skipped the occupied page and
carried the two messages and saved draft onto page 3. The provider saw
only the original question, answer and follow-up on the second turn.
It received no prompt on the cold boot.

| Reopened page | Revision | Reply bytes | Content |
| --- | ---: | ---: | --- |
| 1 | 4 | 929 | Original conversation and unconsumed follow-up draft |
| 2 | 3 | 254 | Independent chat named travel and its work draft |
| 3 | 3 | 635 | Continued chat and the second answer |

Each cold read agreed with the corresponding saved reply. The home
frame matched across boots. Navigation on the cold boot produced three
distinct page frames and reproduced page 2 on the return trip.
Rejecting both invalid updates left all logical sectors unchanged.
The final logical disk SHA-256 was
`8dc46aba68bcdfd7e39e9bab07595d64ec753e11f1b4eab87143a35dda736164`.

## Stock Linux service and WebView

Two independent runs used the [pinned Linux bundle](2026-12-20%20Native%20Antimatter%20ELF%20Baseline%20Log.md#reference-identities)
in a network namespace with only loopback. A harness started one
packaged server per page with disposable state and stopped all three
before opening three fresh servers. The harness chose the page,
constructed the continuation and derived the fixed prompts from actual
Linux responses. The stock service performed reconciliation, file
publication and reload. This checks the data path. It does not establish
that the stock application implements the guest's F9 controls.

All 25 successful responses matched the native envelopes byte for byte.
Both Linux runs produced identical HTTP request and response bodies.
Directory watches and file metadata recorded exactly three creates
(steps 2, 8 and 12) and seven replacements (4, 5, 6, 9, 10, 13 and 14).
The cold pass had no file events or metadata changes.

| Step | Guest | Linux host |
| --- | --- | --- |
| 25, incomplete JSON | Save refused, no body | HTTP 400 at the bridge, 46 bytes, before the handler |
| 26, revision 99 | Save refused, no body | HTTP 422 from the save handler, 72 bytes |

Exact comparison correctly stops at step 25. The Linux service check
verifies both distinct error bodies, all statuses, the server and
interpreter hashes and the per-step publication trace. In a separate
window experiment, three stock WebViews each loaded a final guest page
and preserved its exact reply through two autosaves.

## Regression checks

The 450 commands of `make check` ran in order. All 38 companion targets
passed. After the final Python changes, all 62 Antimatter tests and the
13 VirtualBox helper tests passed. The check recipe and all Rust,
assembly and linker inputs were unchanged. The eight live preview modes
passed on both engines, including Qwen3 streaming and cancellation. An
isolated GTK run with a disposable keyring reproduced 21 guest and 21
window captures from the [residency build](2026-12-21%20Native%20Kernel%20Residency%20Log.md).
No physical or VirtualBox guest boot is claimed.

## Linux loader handoff

The [registered TID proof](../../docs/adr/0130-return-the-pinned-linux-loader-tid.md)
is independent of the conversation checks. Use the current public source
tree and the [pinned loader inputs](../../readme.md#pinned-linux-regression-inputs).
The [next Linux request](../Overview/Current%20State.md#paused-linux-elf-checkpoint--task-id-registration)
is `set_robust_list(0x140001460, 24)`. Sequence 19 returned TID 1.
The interpreter issued sequence 20 at `0x60014f7c` with FS base
`0x140001180`. It has not entered the program or reached Linux exit.

TCG ran `make linux-loader-entry-smoke` at 96 MiB and 320 MiB. KVM ran
the same image and firmware input bytes at both sizes in parallel.
All four serial logs passed `cargo xtask verify-linux-loader-entry-transcript`
and contained 622 records covering 16 lifetimes each. The two RAM sizes
differed by 57,344 free frames. In all four final lifetimes the registered
word was zero at commit and one at retirement. Sequence 20 remained
unanswered. The loader proof uses the pinned Linux true executable,
interpreter and libc. It is separate from running Antimatter via ELF.
