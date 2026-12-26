---
title: "Anomalous — Antimatter setup completion"
date: 2026-12-15
tags: [nil, matrix, antimatter, setup, durability]
status: active
---

# Antimatter setup completion

The renderer's Finish action calls `setup:complete`. The pinned Linux
release returned 123 response bytes and persisted 102 setup bytes on a
blank profile. It returned the same response on repeat and after restart.
With an existing pending setup, the Linux release returned 171 response
bytes and saved 150 bytes while preserving the existing settings.

Profile 56 runs the same shared Matrix paragraphs with scoped snapshot,
wall-clock and commit providers. The host proof uses timestamps observed
in the real Linux requests and compares the complete response and stored
bytes. Repeating completion through a fresh admission preserves the file
bytes, inode and modification time. An already-completed object also
returns its response without a clock read or write.

Malformed state returns the typed application error before a commit.
Withholding any required grant refuses admission. A definite refusal
before publication returns the application error and leaves no setup
file. An interrupted acknowledgement after publication halts execution
with an uncertain result and emits no success response. The disposable
provider checks the staged file, rename and directory synchronization
as separate steps.

All 26 repository, host and VM checks passed. The rebuilt read-only
setup-state guest reproduced the earlier scenario and terminal receipts
under TCG and KVM at 96 and 320 MiB. Its 146,848 RX bytes fit within the
existing 36 pages. The maximum touched stack remained 865,600 bytes,
and the conservative static bound was 1,038,232 bytes. The host replay
matched all 45 Matrix invocations and 2,861 earlier probe receipts.

Run `make setup-completion-proof` with
`ANOMALOUS_SETUP_COMPLETION_FIXTURES` set to the absolute directory of
the pinned compiler edition, Linux responses and saved inputs. The
qualification uses host storage. The guest's profile-55 setup service
still supplies a read-only snapshot.
[ADR 0218](../../docs/adr/0218-qualify-scoped-antimatter-setup-completion.md)
