# ADR 0191 — Qualify the native Antimatter ELF baseline

- Status — Accepted for an opt-in comparison target
- Date — 2026-12-20
- Builds on — ADRs 0060, 0131, 0187, 0189 and 0190

## Context

The [version-4 proof](0190-qualify-native-antimatter-conversation-persistence.md)
reconciled saves in Rust. Its reply could carry 3,051 bytes of state.
An ELF comparison needs a reproducible application workload, a way to
observe what the guest actually presents and a check that saved bytes
survive a new process with no state supplied by Linux.

## Decision

Use the opt-in `native_renderer_baseline_test` image as the native
reference. Keep the ordinary image, versions 1–3 and the separate
version-4 target intact. Keep Linux adapter work at the checkpoint in
[ADR 0131](0131-prioritize-native-antimatter-next.md) until the comparison
is resumed. Evaluate the boundaries below independently.

### Application and authority

Use the release-derived profile-60 reader for method 5. For method 6
admit only the pinned profile-61 Matrix edition. Validate its digest,
program structure, wrappers, intent and service ceiling. Compare the
release's compiled helpers against the candidate at fixture generation.
The adapter takes preloaded state and one update, returns encoded state
or an application error and leaves durable I/O to the controller. The
application's reconciliation, ordering and serialization execute in NIL.

Require the ANPG v9 edition handle and a separate task-bound update
scope. Operation 20 consumes current state. Operation 21 consumes the
proposal only after that read. Reads are single use and ordered. The
NIL input wrappers never receive a terminal, filename, filesystem
write, raw sector, workspace, display or model capability. Keep
the profile-61 collections and 524,288-instruction budget local to
that execution. Reset the scratch and effective limits on reuse.

Run the save with a denied ceiling and then an admitted ceiling. After
revocation, supply the private candidate to an independent profile-60
reader, again with denied and admitted launches. Require the complete
success envelope to equal the reader's output byte for byte. Verify the
bounded display projection too. A successful save therefore accounts for
four retired tasks. Neither a small byte count nor a successful writer
alone establishes readability. Check authority and resource restoration
before publishing. Discard failed candidates and preserve the old state.
Stop on contradictory reports or uncertain I/O.

### Frames and storage

Keep the 24-byte header, increasing nonzero request IDs, exact-length
replies and eight-frame session limit. Version 5 accepts at most 16,384
bytes of UTF-8 JSON for method 6. A successful load or save has a
16,384-byte envelope budget, leaving 16,363 bytes for the **entire**
canonical conversation document. The program, reader and display have
independent structural limits. Methods 1–4 retain their earlier bounds.
Only the explicit version-5 scope can reach the new volume.

Use the same two-generation publication rules as ADR 0190 with a distinct
layout selected by the controller. The disk cannot negotiate that layout.
The remaining bytes of the volume marker and unused payload bytes must
be zero.

| Logical sectors, 512 bytes each | Contents |
| --- | --- |
| 32 | `ANMCVOL2` marker |
| 33–160, 161 | First 64 KiB payload and `ANMCSLT2` record |
| 162–289, 290 | Second 64 KiB payload and record |

Write all 128 inactive data sectors, flush, publish one CRC32C-protected
record, flush and recover the new bytes before acknowledgement. An
unchanged durable document requires zero writes. Reject unknown formats,
ambiguous generations and unrecoverable nonblank media. Never reformat
an old disk automatically. The slot size is independent of the reply
budget. Assume a single writer and honest flushes. Checksums detect
accidental damage. An attacker can still roll back a whole disk.

### Presentation and the host boundary

Present verified titles, messages and draft text on the guest's own
1024 × 768 framebuffer. Up and Down select a local thread. Page Up,
Page Down, Home and End move through its transcript. Navigation changes
neither the canonical selection nor the disk. Unsupported glyphs use a
fallback in the bitmap font. The underlying UTF-8 state is unchanged.
This is a read-only view owned by the controller.

The standalone preview attaches no network adapter and requires no
WebView. Use a trusted local boot image and verify the two package pins.
Use a temporary encrypted QEMU volume by default. A persistent profile
requires an owner-only directory, exclusive lock and a per-volume key
in the desktop Secret Service. Pass the key to QEMU in a sealed memory
descriptor. Refuse an unavailable key or a damaged existing volume.
This protects the preview file at rest. The host and running guest
still see plaintext. Raw synthetic smoke media are separate.

The full interactive reference still uses the Linux WebView for input.
Optional local inference and a two-file scratch workspace also run on
Linux. Treat these as external services in measurements. A completed
turn through this path establishes integration with guest storage.
It does not establish a native model runtime, general workspace access
or execution of the complete Linux application.

### Comparison rule

Freeze the application, SDK and fixture identities with each run.
Compare deterministic replies and cold-reopened bytes exactly, including
revision, selection, pins, drafts and messages. Require identical refusal
outcomes, no unauthorized writes and equivalent cleanup. Compare decoded
presentation and input behavior separately from window chrome. Record
which component handled each call. A host fallback cannot count as
guest coverage. For inference, replay a fixed response for deterministic
comparison and report live model runs separately. Measure timing only
within the same accelerator, hardware and session conditions.

The [qualification log](../../notebook/Development/2026-12-20%20Native%20Antimatter%20ELF%20Baseline%20Log.md)
records reproduction steps and the limits of the reference.
