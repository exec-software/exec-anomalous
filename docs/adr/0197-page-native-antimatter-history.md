# ADR 0197 — Page native Antimatter conversation history

- Status — Accepted for the opt-in version-5 renderer
- Date — 2026-12-21
- Extends — [ADR 0191](0191-qualify-the-native-antimatter-elf-baseline.md) and [ADR 0196](0196-renew-native-antimatter-sessions.md)

## Context

A guest conversation save must fit one 16,363-byte Matrix document,
including titles, messages, drafts, pins and metadata. A long history
can fill that document. Increasing the transport buffer alone would
leave the parser, collection sizes, task budgets and Linux comparison
unresolved. The existing 1 MiB encrypted preview disk has enough unused
space for 24 additional documents with independent recovery records.

## Decision

Offer 25 independent pages through `--history`. Page 1 is the existing
document. Start there on every boot. Show the active page and the stored
document size in the sidebar. The byte meter cannot predict every refusal.
Structural limits and the size of the next update still apply.

F7 and F8 select the previous and next page while idle. Stop at the ends.
Require a key release before the next step. Leave the request armed at
either boundary. Finish or cancel editing before changing pages. On an
empty page Ctrl+N creates its first chat. Keep every chat, draft, pin,
active thread and revision local to its page. Never evict or split a
thread to make space. A page turn restores the destination's saved
selection and leaves the source document unchanged.

### Guest and launcher

Use version-5 bodyless method 15 (`history_chat`) with the same renewal,
correlation, keyboard and single-use stream rules as method 14. The
request supplies no page number or disk address. The guest selects the
target from a local key transition.

- On an edit, keep the existing conditional update, candidate readback
  and durable publication. Status 0 carries the verified result. Only a
  verified Ctrl+Enter post can invite the next streamed answer.
- On a page turn, run the admission check and ordinary profile-60 load.
  Verify the projection separately before replacing the visible reader.
  Return status 7 for previous or 8 for next with the complete, nonempty
  version-5 load envelope. Count a read and one reply publication.
  Do not write, renew between a post and its reply, or dispatch a model.
- When the target has damaged secondary records with no recoverable
  generation, suppress the reader result and return bodyless status 3.
  Keep the old page selected. Device errors, uncertain commits and a
  damaged primary retain their existing fail-closed behavior.
- Method 5 reads the current page. On secondary pages reject legacy
  updates, including method 6 and the older keyboard methods. Only
  method 15 and its immediately solicited method 12 stream can edit
  secondary state. No new task grant or disk handle crosses the bridge.

The launcher validates the reply header, request ID, direction, bounds,
body and reload fingerprint before advancing its page number. Only a
digest is needed to check a previously visited page. Two pages can
have identical thread IDs, message IDs and revision counters. An editor
compares changes only within the current page. The local model receives
only the selected conversation's permitted context.

### Disk layout and recovery

Keep the existing sector size of 512 bytes, read-only `ANMCVOL2` marker
at LBA 32 and primary pair at LBAs 33–290. Preserve the original leading
guards and the gap through LBA 319. Number pages from zero internally.
For each secondary index `p` in 1–24 the first LBA is
`320 + 72 * (p - 1)`.

| Offset within the 72-sector region | Purpose |
| --- | --- |
| 0–31, 33–64 | Zero-padded payloads for alternating generations |
| 32, 65 | Publication records for the preceding payload |
| 66–71 | Unchanged provisioning guards |

Secondary records use `ANMCHS01` and store the little-endian 32-bit
page index at bytes 24–27 under the record CRC32C. Primary records keep
`ANMCSLT2` with zero in those bytes. Validate length, parity, generation
order, padding, record and payload checksums before using a slot. Recover
a valid older copy when the new one is incomplete. Both secondary slots
must consist entirely of the original `0xa5` fill to represent absence.
A never-used secondary page gets the empty application document. It
cannot inherit the primary firmware snapshot.

A changed secondary save writes 32 data sectors, flushes, writes its
record, flushes and verifies the result. A primary save still writes 129
sectors with two flushes. An exact no-op or page turn writes nothing.
Checksums detect damage. They provide no authentication against tampering.

## Consequences

The version-5 envelope, Matrix editions and original read-only ELF
comparison stay fixed. Each page can be compared with the Linux
application as a separate canonical document. The Linux renderer has
no knowledge of the guest page layout. Inference still runs on Linux.

Opening an earlier profile in history mode requires no conversion.
After saving on a secondary page, keep using a history-aware launcher.
Older modes treat the extended area as a guard and refuse that profile.
The profile has one key and one owner. Pages organize conversations
within that profile and provide no access boundary between principals.
There is no cross-page search, automatic rollover, deletion or merge.
