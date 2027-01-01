# ADR 0385 — A medium the guest never formats

- Status: Accepted; the fourth answer, still reaching no device
- Date: 2026-12-30
- Follows: [ADR 0384](0384-the-slot-is-not-a-decision.md)

## Context

[ADR 0384](0384-the-slot-is-not-a-decision.md) went looking for where a settings
record could live and came back with the mechanism instead. This closes the
question it opened: **before anything writes to a medium, how does it know the
medium is its to write to?**

## What the device actually permits, measured

Reading `native_storage_device.rs` rather than assuming:

- **`device::acquire` claims a global flag.** The module's own header says it:
  "The coordinator owns one device for the entire VM lifetime." A settings
  store cannot hold the device alongside a document profile; the second asker
  gets `already_owned`.
- **`valid_extent` is permissive** — any start where `start + 5 ≤ 2^28`. Where
  an extent begins is not the obstacle.
- ⚠ **`write_sector` is gated behind specific test features.** The shipping
  kernel has **no sector write path at all**. `read_sector` is unconditional;
  writing exists only under `native_editor_workspace_test`,
  `native_setup_completion_test` and `native_durable_test`.

That last one decides the shape of this brick. Giving the ordinary kernel the
ability to write sectors is
[ADR 0063](0063-prove-native-durable-document-storage.md)'s "temporary,
feature-private sector mechanism" becoming permanent infrastructure, and that
is a decision about the storage boundary rather than a step on the way to a
settings pane. **It gets its own ADR and is not taken here in passing.**

## What the store next door already knew, again

`native_conversation_store`'s header states the convention in two sentences
that settle the design:

> …volume marker and 504 zero bytes. **The guest never formats or upgrades it.**

> …grants no authority and cannot detect a rollback of the entire volume.

And [ADR 0190](0190-qualify-native-antimatter-conversation-persistence.md)
records the marker as **host-provisioned**, at a known LBA.

## Decision

A settings area carries an eight-byte marker, `ANOMSET1`, followed by zeros —
the same shape as `ANMCVOL1` / `ANMCVOL2`. Reading an area therefore has a
**fourth** answer:

| answer | means |
|---|---|
| `unprovisioned` | never prepared to hold settings, or no longer says it was |
| `nothing` | prepared, never written — a fresh machine |
| `unreadable(why)` | written, and not to be trusted |
| `settings(record)` | here they are |

### The guest never formats

An unmarked area is **refused, not initialised.** The reason generalises past
the store that first wrote it down: **a kernel that formats an unrecognised
medium is a kernel that can destroy data belonging to something else.** A
machine that finds no marker has found somebody else's disk, or a disk nobody
prepared, and in neither case is writing settings onto it the right answer.

This is why `unprovisioned` cannot be folded into `nothing`, though both mean
"no settings here". **`nothing` invites a first write and `unprovisioned`
forbids one**, and a machine that confused them would write onto whatever disk
it happened to find.

### The marker grants nothing

It says *this region is for settings*. It does not say that whoever wrote what
is in there was allowed to. The store next door says the same of its own marker
— it "grants no authority" — and so does
[ADR 0370](0370-who-is-asking.md) of an identity: possessing one is not
authority. **A marker is a label, and a label is not a permission.** Three
independent places in this system have now arrived at that sentence, which is
some evidence it is the right one.

### Nothing after the marker

Exact bytes and then zeros. The marker is read-only and host-written, so there
is no reason for anything else to be in that sector, and **a sector that has
drifted is a sector whose owner is no longer known.**

## The controls

| control | result |
|---|---|
| the marker check removed | 5 fail, one reporting **"an unmarked area was not refused"** |
| `unprovisioned` reported as `nothing` | 5 fail |
| only the eight marker bytes checked, not the zero tail | 1 fails |
| the foreign fixture made non-foreign | 1 fails: **"the foreign fixture was not actually foreign"** |

That last control checks a *test*, not the code, and it earned its place: see
below.

## A test that did not test what it said, for the third time

The fixture for "somebody else's disk" was built with
`first_chunk::<512>()` over a 27-byte string. That returns `None`, so it fell
back to zeros — **the case silently retested the blank disk and never tried a
foreign marker at all.** Three bricks, three fixtures that did not do what
their names claimed:

| brick | the fixture's fault |
|---|---|
| [0378](0378-absent-unreadable-and-empty.md) | flipped a byte past the end of the record |
| [0379](0379-two-copies-and-an-order.md) | tore the second body byte of a one-byte body |
| this one | fell back to zeros and tested nothing new |

Each was found by a control, and none by a passing test. The fixtures now check
themselves: the tear helper asserts the record really is torn, and this one
asserts the foreign marker really is foreign.

### A NUL byte in a source file

Writing that fixture put a literal `0x00` into `settings_slots.rs`. **It
compiled, and 25 tests passed over it** — Rust accepts a NUL in a byte string.
What it broke was `grep`, which treats the file as binary and silently reports
no matches, which is how a search for `unprovisioned` in a file containing nine
of them returned nothing. The byte is gone and a sweep confirms no source file
under `kernel/src` holds another.

## What this does not do

- **Still reaches no device.** Three regions handed in, nothing read from a
  disk.
- **Does not provision anything**, by design — that is the host's job, and the
  whole point.
- **Does not widen the write gate**, as above: that is its own ADR.
- A marker cannot detect a rollback of the whole medium, exactly as the store
  next door says of its own. Restoring an old disk image wholesale presents a
  consistent, older, correctly-marked area, and nothing here can tell.

`cargo test --package kernel --lib` passes 1261 (up 7). fmt clean; three kernel
builds and five clippy runs silent, each as its own command; no warnings added
(an `area_sectors` constant was written and then removed — nothing lays out
sectors yet, and a layout constant with no code behind it is the same trap in
miniature). Pins verify, six djinn suites pass, three images build, virtio probe
×3, plain ×6 and idle ×6 pass.
