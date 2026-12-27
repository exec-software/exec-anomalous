# Native filesystem direction

## Status and boundary

All native files live at one logical root. The system organizes them by
tags. A file has no parent directory, native path or file extension. A file
manager can present a hierarchy of virtual folders over that same collection.

[ADR 0184](../../docs/adr/0184-one-root-and-tagged-files.md) sets this
direction and revises the namespace in
[ADR 0062](../../docs/adr/0062-design-native-object-filesystem.md).
The design leaves the disk layout, identifier encoding, integrity algorithm
and device protocol open. General native storage remains unimplemented.

The current [durable document model](../../docs/adr/0060-model-bounded-durable-document-recovery.md)
operates over five explicitly granted sectors and one bounded document. Its
portable recovery proof is separate from the live native adapter added by
[ADR 0063](../../docs/adr/0063-prove-native-durable-document-storage.md). That opt-in
profile now proves normal save, full service destruction and cold QEMU recovery
from a dedicated disk. Neither proof is a general filesystem. The small record
and identifier fields are fixture limits, not the future native naming or
object model. Native failure cuts and lost-reply cases remain open.

Filesystem parsing, namespace policy, transactions, recovery, and indexing
belong in supervised userspace services. The kernel supplies bounded task,
memory, capability, IPC, and device mechanisms. It does not interpret paths,
document formats, project names, or AI annotations. The same semantic rites
serve Antimatter, Canticle, accessibility clients, and agents.

## Identity, versions, views, and authority

These references have different meanings and must remain separate:

| Reference | Meaning | Does not establish |
| --- | --- | --- |
| `(store, object)` | Stable logical identity within a store | A name, current bytes, liveness, or permission |
| Immutable version | One committed state of that object | The current state of every branch |
| Branch or snapshot view | A committed selection of object versions at the root | Authority to read everything reachable |
| Task-bound handle | Live, bounded authority over an object/view or operation | Permanent authority after close, revocation, or restart |

Object identities are opaque, never recycled for another logical object.
Physical extent reuse does not reuse identity. Content hashes can identify
or validate bytes, but equal bytes need not mean equal objects. Neither a
guessed identifier nor a known hash grants access. A view is explicit when
different branches can bind the same object to different versions.

Renaming, tagging and hiding preserve identity. A save checks the expected
base version in the selected live view and publishes a fresh immutable
version of the same object. Two objects may have the same display name.
An open handle stays bound to its original object even if a second one
acquires that name.

Removing a tag, removing a virtual folder, deleting an object from a live
view, revoking a grant and reclaiming extents are distinct effects. A read
handle may pin a version under its existing grant. A snapshot may retain
historical bytes. Revocation still applies to both. Reclamation requires
all retained roots and pins to release their references.

## Storage cleanup

[ADR 0239](../../docs/adr/0239-track-object-liveness-for-cleanup.md)
requires kernel exclusion for an exact version throughout reclamation.
Only a trusted owner can register provenance. It must account for each
open, mapping and pending operation before use. Keep a kernel pin while
any such dependency is live. A missing observation or an uncertain
publication blocks reuse. A reservation alone cannot authorize a mutation.

Before disclosing totals, restrict the inventory to the caller's scope.
Require positive evidence of retirement, no retained roots or pins, and
exclusive bytes. Exclude protected versions. Select only disposable cache
and temporary data by default. User trash requires its owner's specific
approval for one review. Schedules start disabled and always exclude trash.
Freeze versions and generations for both people and agents and revalidate
their authority and the exact selection at publication. Report confirmed
payload removal separately from physical space returned by an allocator.

The native document profiles exercise kernel exclusion on launch inputs.
The hosted cleanup provider uses a separate private store. No general
native deletion service connects these two profiles yet.

## Names, canon and visibility

Native names are nonempty, case-sensitive UTF-8 labels. Preserve exact
submitted bytes and reject NUL. Never split a name into a stem and an
extension. A dot is ordinary text, including at the beginning of a name.
Hiding is explicit metadata. Renaming a file cannot convert it, hide it,
make it executable or select a different handler.

A consumer reads the object's declared
[canon](../../docs/adr/0173-adopt-the-canon-category-and-term.md) and
validates the form before relying on it. A user tag, search inference or
apparent suffix cannot establish that form. Unknown or malformed content
remains unverified. Opening, converting and executing each require their
own authority.

Names can span storage blocks and transport chunks. Validate UTF-8 across
chunk boundaries. Reject an incomplete final sequence before publication.
Use checked arithmetic and finite credits for work, memory and retained
cursors. Exhaustion and cancellation return structured results and leave
the prior version intact. Proof budgets never become a fixed global name
length limit. Compare exact bytes after an index hash collision.

Case folding and normalization are optional search projections. Return
ambiguous results for disambiguation. Escape controls and expose
bidirectional formatting without changing stored bytes. Elided labels,
search ranks and display order cannot select a mutation target.

## File manager and shared queries

A virtual folder saves a selection and presentation, including a tag
filter and sort order. A nested folder can refine a parent selection.
The hierarchy belongs to the file manager. A breadcrumb can change or
disappear without changing any file. Users can also browse untagged files
at the root. A stable identity breaks ties between equal sort keys.

For example, tag a render with both `Genhenna` and `Review`. It appears in
the project view sorted by name and the review view sorted by modification
time. Editing through either changes the same object. Removing `Review`
leaves it in the project view. Removing the review folder alone preserves
both tags. An action presented as filing must preview the exact tag edits.
If a filter has no unambiguous inverse, ask which tags to change.

A hidden file stays at the root with its existing tags and identity.
Default browsing and ordinary search omit it. An explicit include-hidden
option can reveal it within the caller's scope. Hiding cannot revoke a
handle, confer confidentiality or bypass disclosure checks. Authored tags,
hidden state, names and declared forms participate in versioned metadata,
snapshot and restore. A saved view retains no grants.

## Lookup and publication

The filesystem service exposes bounded queries over a selected view.
Filter by caller authority before exposing names, tags, matching counts
or other metadata. Enumeration permission alone grants no right to read
content, change, execute or delegate. Recheck current authority on open
and on each cursor resume. Pin a committed view for one enumeration,
charge retained resources and provide explicit release and expiry.

Humans and agents inspect the same object identities, versions and
available operations. A mutation names exact objects and expected versions.
A stale rename, tag edit or visibility update conflicts without redirecting
the action to a new search result. One writer can serialize publication
without removing these preconditions.

Foreign adapters may project directories, paths or conventional extensions.
Report name collisions and incompatible representations at that boundary.
Keep foreign metadata as provenance where appropriate. Never infer native
authority or canon from an imported filename.

## Copy-on-write publication and exact saves

Data and metadata are copy-on-write and checksummed. Structural validation
checks lengths, ordering, references, ownership, and extent bounds independently
of checksum validity. Checksums detect corruption under a declared model; they
are neither authorization nor authentication against hostile modification.

A transaction stages new extents and metadata without overwriting the currently
published state. It builds an immutable commit root covering the participating
object versions and metadata. This root records a transaction and has no
directory semantics. Publication atomically selects that root through
a recoverable commit protocol; this is a logical guarantee, not an assumption
that an arbitrary disk write is physically atomic.

Before committing, reserve the data and completion metadata needed to publish
or abandon the transaction, including allocation and reclamation bookkeeping.
Insufficient space rejects before namespace publication. Cancellation before
publication abandons staged state; after possible publication, report a committed
or unknown outcome instead of pretending cancellation rolled the write back.
Orphan cleanup must not reclaim extents reachable from any retained root.

A save carries an operation identity, object/view, expected base version, and
an exact snapshot of bytes. Commit rechecks authority and compare-and-swap
preconditions. A durable acknowledgement binds that request, accepted bytes,
and resulting version after the selected durability profile's flush requirements
are satisfied. Newer unsaved editor changes remain dirty after an older save's
acknowledgement. A conflict changes neither committed content nor saved baseline.

The future filesystem needs a durable, bounded request/outcome ledger committed
consistently with the root to reconcile retries after a lost reply. Its retention,
expiry, and retry identity must be explicit; an expired result cannot imply the
write never happened. Reusing a request identity with different bytes or
preconditions is rejected, and outcome queries require live authority.
This ledger is a requirement, not an implemented property
of the current `durable.rs` model. Uncertain writes or flushes require quarantine
and device-command fencing before reuse; clients keep the save outcome unknown.

## Durability profiles and recovery

The first profile is local, single-device durability under an explicit adapter
flush contract. It does not survive loss of that device by definition. Emulator
cold boots can qualify the selected virtual device contract; they cannot prove
physical power-loss behavior or that underlying hardware truthfully flushes.

Initial recovery is read-only and never formats, patches metadata in place, or
recomputes checksums to make damaged bytes acceptable. Validating a root includes
its required reachable structure, not just its top-level checksum. Validation
can be incremental within accounted budgets; incomplete validation is not success.

Recovery after a covered interrupted publication must select a complete old or
new root and must not roll back a durably acknowledged publication under the
stated failure model. Historical versions remain subject to explicit retention;
a later acknowledged commit may supersede earlier contents.
If corruption makes the latest root uncertain, an older readable root is an
explicit degraded recovery view. It must not silently become a healthy writable
head or hide possible loss of acknowledged work. Scrubbing, corruption repair,
and recovery from hostile rollback need separate evidence beyond power-cut tests.

A future `mirrored2` profile requires two replicas in independently declared
failure domains and durable acknowledgement from both before reporting success.
Two VM disk files on one physical disk do not demonstrate independent-device
survival. Missing members, stale replicas, or conflicting heads do not cause
automatic degraded writes or a choice based only on the largest sequence number.

Membership changes and writer epochs require fencing that prevents two accepted
writers after a partition or restart. Explicitly entering a weaker durability
profile changes the disclosed contract; it cannot preserve the old promise.
Initial work excludes distributed consensus, parity, deduplication, compression,
and automatic repair. None is required to prove the first editor save.

## Snapshots, backups, and restoration

A snapshot pins an immutable commit root with its object versions, names,
authored tags, hidden flags and declared forms. It excludes unsaved application buffers. Multi-project or
application-consistent snapshots require separately defined coordination.
Reverting a document publishes historical bytes as a new live version; it does
not rewind version preconditions or a security ledger.

Snapshots provide history; replicas provide the declared availability or device
failure tolerance; backups provide independently retained recovery material.
Replication can propagate deletion or corruption, and snapshots can share the
same damaged extents. A backup needs a distinct retention policy and failure
domain, with deletion authority that does not automatically follow the source.

A full backup is self-contained for its declared scope. Its versioned manifest
covers content, exact names, object relationships, versions, provenance, required
metadata, and hashes. External exclusions are explicit. An incremental backup
names exact immutable bases and includes their complete dependency closure or
verifies that the receiver already retains it. Missing bases prevent completion.

The sender pins the source root. The receiver validates framing, references,
bounds, hashes, and the reconstructed root before durable publication. Completion
requires a receiver receipt for that published root, not merely an exhausted
stream or successful network send. Interrupted imports remain incomplete and
cannot replace a valid backup. Restore testing verifies bytes and names from
independent media; hash integrity alone does not establish trusted provenance.

Restoration establishes fresh task-bound authority from a source that the restored
backup cannot rewind. A disk mount counter or restored policy database alone
does not prove freshness after rollback. Without that proof, deny activation.
Archived ownership and policy metadata are reviewed recovery inputs, not live
credentials; old handles, grants, request authority, and sessions never replay.

Cloning creates a new store identity and an explicit provenance map to source
objects/versions. Restoring the original logical store requires fencing any
surviving original writer as well as fresh authority. Neither operation silently
merges independently writable histories. Exact identity allocation, authenticated
backup transport, encryption, key recovery, and key-loss behavior remain future
gates; snapshots and identity recovery do not solve cryptographic recovery.

## Search, AI context, and semantic operations

Search indexes, inferred tags, embeddings, summaries, and generated annotations
are derived, version-bound, rebuildable state. They cannot become the only copy
of a name, document, or authority decision. Their provenance records which
object version they describe. Stale results are labeled or rejected, not
silently current. User-authored tags and notes are explicit versioned metadata
included in transactions and backups; deleting a derived index cannot erase
authored information.

Queries filter names, content, metadata, and result counts through the caller's
authority. An index hit or model-generated object reference grants no access.
Stored annotations and retrieved text remain untrusted data, including apparent
instructions embedded in filenames or document content.

A preview freezes the selected target identities, views, versions, effects,
costs, and required grants. Commit revalidates those exact targets and authority;
it does not rerun a changing search and mutate new matches. Conflicts require a
new preview. People and agents use the same discover/preview/commit/result rites,
including attributable progress, cancellation limits, and recovery outcomes.
See [Canticle](../languages/canticle.md) and [identity and authority](identity-and-authority.md).

## Failure obligations

| Failure or race | Required result |
| --- | --- |
| Rename, retag or duplicate name after open | Retain the original handle target and refuse stale edits. |
| Save from an old base or view | Conflict without changing the live root or editor baseline. |
| UTF-8 split, malformed final name, or hash collision | Validate incrementally, compare exact bytes and refuse partial publication. |
| Large tag query, credit exhaustion or cancellation | Bounded resumable work or structured failure with complete resource cleanup. |
| Delete a virtual folder or remove a tag | Preserve the file and every unrelated tag and view. |
| Hidden file and an unauthorized caller | Including hidden items cannot reveal the object or its contribution to counts. |
| Misleading name or tag | Validate the canon independently of names and tags. Reject unsupported interpretation or execution. |
| Space exhaustion while staging | Preserve old namespace; completion metadata reservation prevents a half-published transaction. |
| Torn write, failed flush, or lost acknowledgement | Known committed result or explicit unknown outcome; fence uncertain I/O before reuse. |
| Corrupt newest root or invalid reachable metadata | Explicit degraded read-only recovery, never a silent healthy fallback. |
| Stale mirror, missing member, or competing writer | Reject the old durability promise; require membership and writer fencing. |
| Interrupted backup or absent incremental base | No complete receipt or activation; retain previously valid backups. |
| Restored snapshot contains old grants or epochs | Fresh external authority proof required; otherwise deny activation. |
| Stale index, malicious annotation, or revoked cursor | No authority from derived data; revalidate targets and stop unauthorized disclosure. |

## Implementation gates

1. **Actual native disk persistence.** Connect the existing bounded document model
   to a narrowly authorized disposable data extent. Prove exact save/read bytes,
   write-free semantic rejection, uncertain-I/O handling, service destruction,
   and recovery after a cold VM boot with the disk preserved. Keep the boot disk
   separate and record flush settings. Proposed
   [ADR 0063](../../docs/adr/0063-prove-native-durable-document-storage.md) specifies this
   gate. Its initial normal-path save, pair destruction and cold QEMU recovery
   are qualified; native uncertain-I/O fault cuts and lost-reply reconciliation
   remain pending. It remains ahead of a general filesystem.
2. **Native objects and usable editing.** Introduce chunked document storage and
   streamed names, scoped queries and exact saves in Antimatter. Prove
   that duplicate names, multiple tags, virtual folders, visibility and
   sorting preserve identity. Exercise long names, query pagination,
   exhaustion, cancellation and cleanup without imposing global limits.
   Compare the qualified native behavior through ELF separately.
3. **Snapshots and independent backups.** Qualify complete roots, retention,
   space accounting, full/incremental export, receiver completion, and restore
   into a fresh authority instance, including missing-base and corruption cases.
4. **Mirrored durability.** Qualify independent failure domains, acknowledgement
   from both members, recovery, and fencing before offering `mirrored2`.

These gates support native Antimatter running and rendering, then editing and
persisting work. They do not make a general filesystem or distributed storage
system a prerequisite for the first application proof.

## Source principles

These sources inform requirements; the choices above are Anomalous's design,
not an adoption of Btrfs's format, algorithms, compatibility, or guarantees.

- [Btrfs introduction](https://btrfs.readthedocs.io/en/latest/Introduction.html)
  describes copy-on-write storage and data/metadata checksums. Those motivate
  explicit immutable publication and integrity requirements here.
- [Tree checker](https://btrfs.readthedocs.io/en/latest/Tree-checker.html)
  distinguishes structural validation from checksum verification. A valid
  checksum alone cannot establish a valid filesystem structure.
- [Scrub](https://btrfs.readthedocs.io/en/latest/btrfs-scrub.html) distinguishes
  checking from repair using a good replica. Checksums cannot reconstruct
  missing bytes, and scrubbing is not a complete consistency checker.
- [Send](https://btrfs.readthedocs.io/en/latest/btrfs-send.html) documents full
  and incremental transfer with immutable, matching bases. This motivates
  explicit backup dependency closure and receiver verification.
- [Subvolumes](https://btrfs.readthedocs.io/en/latest/Subvolumes.html) explains
  shared snapshot extents and snapshot boundaries. This motivates separating
  local history from independently retained backups and declaring backup scope.
