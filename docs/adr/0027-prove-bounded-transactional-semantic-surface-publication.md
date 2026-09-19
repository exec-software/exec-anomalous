# ADR 0027: Prove bounded transactional semantic-surface publication

- Status: Proposed
- Date: 2026-09-19

This record proposes one separate host-only proof in which an exact canonical
desktop successor remains private while one renderer attempt at a time consumes
an immutable redacted snapshot. The service publishes that revision's human,
accessibility, and machine semantics together only after consuming an exact
trusted presentation receipt. One renderer may be replaced once without
publishing its abandoned candidate. The proof does not implement or validate a
renderer, transport pixels, define a window or input protocol, create a stable
ABI, or enter the normal image.

## Context

ADR 0025 accepts one host-only canonical semantic scene. Each committed scene
revision derives an accessible render plan, accessibility tree, and machine
projection together. Its replacement protocol keeps a prepared revision
private until one atomic commit, and protected source labels become one fixed
redaction in both projections.

ADR 0026 proves that one generated redacted capsule can drive a separately
linked supervised renderer. Its first renderer generation faults after staging
half a frame, its replacement stages a complete frame, and only that complete
replacement publishes. The capsule is fixed at build time. ADR 0026 explicitly
leaves live revision transfer, freshness, ownership, backpressure, policy, and
failure behavior to a later decision.

A live desktop adds a temporal boundary that neither proof settles. If semantic
revision N+1 becomes public when a renderer merely accepts it, a later renderer
fault can leave machine and accessibility clients observing N+1 while people
still see revision N. If a renderer dequeue releases producer capacity, its
crash can lose the only owned candidate. If recovery reuses the same endpoint,
lease, or attempt identity, delayed generation-N work can masquerade as the
replacement. If a service silently overwrites or coalesces a candidate, it can
lose private ownership and conceal backpressure policy.

The first proof should isolate those host-side transaction obligations before
adding native IPC, framebuffer publication, windows, focus policy, input,
actions, or renderer correctness. It should consume a deliberately trusted host
assertion that presentation completed rather than pretend a host model has
verified pixels or scanout.

## Decision

### Add a separate host-only desktop-service proof

Add an `anomalous-desktop-service` crate beside
`anomalous-desktop-scene`. It is `no_std`, allocation-free, unsafe-free, and
depends only on the accepted scene crate. It is not linked into the kernel,
`anomalous-abi`, a vessel, a renderer image, ADR 0024's display operation, or
the normal boot image. It defines no serialized representation or compatibility
ABI.

The service owns one exact ADR 0025 scene incarnation and one fixed logical
surface identity and nonzero generation selected by the trusted host. The
surface numbers describe the intended presentation target but grant no access
to a display, framebuffer, or presenter. At every observable point the service
has:

- exactly one complete committed revision exposed through its paired human,
  accessibility, and machine projections; and
- at most one complete prepared successor that is not exposed through any
  public projection.

It has no queue beyond that prepared slot. A candidate may be unleased, leased
to one renderer attempt, or returned ready, but those are phases of the same
single prepared revision rather than additional revisions.

`desktop_service`, `renderer_endpoint`, `render_lease`,
`ready_revision`, and related names are conventional descriptions of this
bounded proof. It introduces no new occult platform abstraction or
nomenclature entry.

### Separate revision and presentation control

Successful construction allocates one unexposed, nonzero, nonwrapping,
process-local service brand and returns one service owner plus distinct
move-only surface and presentation controls and one move-only renderer
endpoint. Equal public service, scene, renderer, revision, or attempt values in
separately branded owners grant no cross-owner authority; the same is true for
an equal surface identity and generation.

Surface control alone may prepare or publish a successor, authorize the one
renderer replacement, and retire the service. Presentation control alone may
attest that an exact ready owner has completed the external presentation
boundary and transform it into one move-only `presentation_receipt`. The
renderer endpoint may lease only the service's exact prepared snapshot and may
return only an exact ready owner.
No control, endpoint, lease, ready owner, or receipt is constructible from
public scalar fields.

The proof exposes no owned `desktop_scene`, `scene_control`, prepared scene,
projection owner, protected-text owner, renderer endpoint, or service control
through a reference, generic callback, `into_inner`, or similar escape hatch.
Public service, scene, surface, renderer, revision, and attempt identities,
lengths, tokens, rectangles, node and action references, snapshot bytes, and
receipt fields remain correlation data rather than authority.

The presentation control is a deliberately named trusted-host boundary. The
proof does not inspect a framebuffer, authenticate the asserting host, verify a
renderer, prove that pixels match the snapshot, or establish scanout
completion. A future native presenter must mint equivalent evidence at the
actual operation boundary rather than trust a caller-selected integer or
receipt-shaped value.

### Prepare one complete successor or apply exact backpressure

`prepare_revision` consumes the candidate definition owner, revalidates the
exact surface control and committed base revision, preflights the next
nonwrapping revision, and invokes ADR 0025's complete validation and paired
projection derivation. It also derives the renderer snapshot before changing
service state.

If no prepared revision exists, one successful operation installs the complete
prepared owner and its immutable snapshot. The committed revision remains
unchanged and is still the only public semantic state. Preparation does not
create renderer readiness, a presentation receipt, or public action authority.

If any prepared phase is already occupied, the operation returns a static
`would_block` rejection and the complete candidate owner. It does not replace,
drop, coalesce, reorder, or compare the candidate; advance a revision, renderer
generation, or attempt; change the current projections; mint a lease; or alter
the existing prepared owner. The caller may retry only while retaining its
private owner. If another revision publishes first, the old candidate must be
prepared again against the fresh committed base.

Malformed, stale, foreign, exhausted, and wrong-control preparation likewise
returns private ownership and leaves both service phases unchanged. This first
proof has no cancellation transition. Capacity is released only by successful
publication or explicit whole-service retirement, which discards and logically
clears any private successor without advancing the committed revision.

### Derive one immutable bounded redacted renderer snapshot

Every prepared revision owns one immutable renderer snapshot whose complete
Rust value is at most 1,024 bytes. The snapshot is derived only after ADR 0025
has produced and cross-checked the complete accessible and machine projections.
It carries only the
renderer-required subset of the accessible render plan:

- canonical command order and command, shape, and semantic-color tokens;
- checked logical rectangles and canonical slot binding;
- active-state and visible-focus shape; and
- declared-public labels or the fixed `Protected status` placeholder.

The snapshot omits protected source bytes and exact length, scene and service
private brands, construction controls, projection owners, local action and
focus handles, machine-only action descriptors, renderer authority, and
presentation authority. Focus shape is drawing data, not a session route or
focus authority. A node, action, label, pixel, coordinate, or snapshot field
cannot invoke an effect.

The representation is feature-private local data. It has no magic, public
decoder, format negotiation, stable layout, media type, file extension, or
wire-version promise. A future native transport must define its own copied and
versioned boundary rather than serialize this Rust owner by convention.

The 1,024-byte cap includes every identity, state, selector, rectangle, and
command retained by the local owner. Every geometry conversion and count is
checked before the snapshot becomes leasable. Unsupported content or an
oversized value rejects preparation and returns the candidate.

### Lease one attempt and return one ready owner

The exact live renderer endpoint may lease the prepared snapshot once. A
successful lease binds the private service brand, service and scene identity,
fixed surface identity and generation, committed base and prepared next
revision, renderer generation, nonzero nonwrapping attempt, and snapshot owner
into one move-only `render_lease`. The lease provides only explicit read access
to the immutable redacted snapshot. It grants no access to either semantic
projection and no authority to prepare, cancel, publish, restart, or attest
presentation.

Only one lease or ready owner may exist. Duplicate lease, wrong endpoint,
foreign service, stale renderer generation, wrong revision, or exhausted
attempt rejects without changing either service phase. A renderer reports local
completion by consuming the exact lease and returning one move-only
`ready_revision`. That transition changes no public semantic state and does not
assert renderer correctness or presentation.

The service retains the prepared revision until publication or explicit
failure handling. Renderer dequeue, snapshot inspection, and ready return do
not release producer backpressure. A `ready_revision` is evidence of exact
local ownership progression only; it is not a trusted presentation receipt.

### Permit exactly one destructive renderer replacement

Surface control may record one renderer failure while the first renderer has
an outstanding lease or ready owner and before any presentation receipt
exists. The operation invalidates that renderer generation before a
replacement becomes available, advances a fresh nonwrapping renderer
generation, and returns one new move-only renderer endpoint. The same immutable
prepared snapshot remains private and may be leased again only under the fresh
attempt. Old owners may still exist in caller storage, but the service rejects
them through their stale private binding; this host proof does not claim that
an external task was withdrawn or its memory cleared.

The committed revision and public projections remain unchanged across the
replacement. A delayed old endpoint, lease, ready owner, or receipt is stale
even when all public numeric fields match. The replacement does not advance the
semantic revision and does not count as replay acceptance: it is an explicitly
controller-authorized new delivery attempt for the same privately owned
candidate.

The restart budget is exactly one. A second failure returns a static
`restart_exhausted` result with all supplied owners and leaves the last
committed revision public and the prepared successor private. It creates no
third renderer, retry loop, implicit cancellation, or publication. Explicit
whole-service retirement remains available to clear the prepared and committed owners
without incrementing exhausted freshness counters.

Dropping an endpoint, lease, ready owner, or service cannot perform protocol
cancellation, create a receipt, publish a revision, or prove that an external
renderer was withdrawn. The embedding host must complete the explicit bounded
failure or retirement path while such ownership is live. Owned scene text is
logically cleared by its accepted ADR 0025 lifetime path; no secure-erasure
claim follows.

### Publish semantics only at the trusted receipt boundary

After an external presenter has completed whatever work its separate contract
requires, presentation control takes the exact `ready_revision` by value,
validates it, and transforms it into one new move-only
`presentation_receipt`. Receipt creation binds the private service
brand, scene identity, fixed surface identity and generation, committed base
and prepared next revision, renderer generation and attempt, and exact
snapshot owner. It does not trust or accept caller-supplied versions of those
fields. Rejection returns the ready owner and presentation control unchanged.

`publish_revision` requires the exact surface control and consumes the receipt,
which owns the renderer-ready progression. It first revalidates every binding, the unchanged committed
base, the complete prepared successor, and lifecycle state. Every fallible
check occurs before publication. Wrong, stale, replayed, competing, foreign,
or mismatched owners return the receipt while leaving the borrowed surface
control, committed projections, and prepared candidate unchanged. Successful
publication consumes the receipt and keeps the surface control bound to the
new committed revision.

After successful preflight, one infallible local swap:

1. commits the prepared ADR 0025 scene revision;
2. makes its accessible render plan, accessibility tree, and machine
   projection public together;
3. consumes the ready owner and receipt exactly once; and
4. clears the prepared slot so producer capacity becomes available.

Readers therefore observe either the complete old semantic revision or the
complete new semantic revision, never a prepared or mixed pair. Publication
cannot be triggered by renderer readiness, snapshot bytes, a revision number,
or an observation-shaped value. This is atomic host semantic publication at a
trusted presentation-receipt boundary. It is not simultaneous hardware
scanout, cross-process memory ordering, a page flip, or proof that an external
display contains correct pixels.

### Keep protected content and diagnostics bounded

Protected source bytes, exact length, excerpt, digest, allocation residue, and
private owner never enter the renderer snapshot, error, observation, endpoint,
lease metadata, ready owner, or receipt. Two otherwise identical candidates
with different valid protected status values and lengths must derive byte-
identical snapshots and identical public projections after publication, apart
from ordinary freshness selected by the same test fixture.

This content claim does not hide activity metadata. Preparation, backpressure,
leasing, readiness, replacement, receipt, publication, and
retirement can reveal that activity occurred through their ordering, result,
revision progression, resource pressure, and host-added cadence or timing. A
protected-only candidate may therefore be externally distinguishable as an
operation even though its value and exact length are absent. This proof adds no
padding, batching, traffic shaping, private revision channel, or claim of
activity, cadence, volume, or timing noninterference.

Errors format only as static content-free codes. Any privacy-safe observation
contains only a closed event and outcome plus explicit redaction and
nonpersistence booleans. It omits labels, snapshot bytes, disclosure class,
identities, revisions, attempts, counts, geometry, lengths, excerpts, digests,
and timestamps. A safe format authorizes no telemetry sink, audit provenance,
or retention. The crate writes no log, trace, screenshot, crash artifact, or
history.

Logical clearing is an owned-storage lifetime rule, not secure erasure of
caller copies, compiler temporaries, caches, swap, devices, or
microarchitectural state.

## Required invariants

- Exactly one privately branded live service owner and its move-only controls
  govern each service incarnation; public data never confers authority.
- The service exposes exactly one complete committed semantic revision and at
  most one complete prepared successor.
- A prepared, leased, or ready successor is never visible through the public
  human, accessibility, or machine projections.
- Full prepared capacity returns the candidate owner with no mutation; there
  is no implicit overwrite, drop, coalescing, or unbounded queue.
- Each immutable renderer snapshot is at most 1,024 bytes, completely bounded
  before leasing, and contains only declared-public drawing material or fixed
  redaction.
- The exact endpoint, lease, ready owner, receipt, service brand, scene,
  surface, revisions, renderer generation, and attempt agree before every
  transition.
- Renderer readiness cannot publish. Only one exact trusted presentation
  receipt can make the complete paired semantic revision public.
- One controller-authorized renderer replacement preserves the same private
  prepared candidate under a fresh endpoint and attempt. Old-generation work
  remains stale; a second replacement is never created.
- A revision, attempt, renderer generation, receipt, lease, or ready owner is
  never accepted twice and no freshness value wraps.
- Protected source values and lengths affect no snapshot or public projection
  content, while operation activity and cadence remain explicitly observable.
- Rejection is failure-atomic and returns every private owner needed for retry,
  failure handling, or retirement.
- Retirement remains possible at freshness exhaustion, clears owned storage,
  and creates no successor or public revision.
- The crate adds no native path and remains absent from the kernel, ABI,
  feature images, and normal image.

## Non-goals

This proposal does not define or implement:

- a renderer, rasterizer, pixel oracle, framebuffer presenter, display
  transport, shared memory, kernel rite, native IPC, vessel, or normal-image
  runtime;
- renderer integrity, correct pixels, scanout completion, tear-free display,
  page flipping, GPU commands, DMA, fences, vsync, or color management;
- a compositor, window or surface protocol, z-order, occlusion, clipping,
  damage, application surface, multiple display clients, or display manager;
- input routing, focus arbitration, action invocation, hit testing, secure
  attention, consent, authentication, authorization policy, clipboard, drag and
  drop, or application launch;
- a general scene graph, arbitrary topology, variable commands, layout, fonts,
  shaping, localization, scaling, animation, themes, or multiple displays;
- concurrency, threads, SMP ordering, distributed revocation, fairness,
  deadlines, producer admission, or denial-of-service containment;
- more than one prepared revision, more than one active renderer, more than one
  restart, automatic retry, latest-wins behavior, or persistence;
- protected activity, cadence, volume, timing, resource-pressure, or
  side-channel noninterference; secure erasure; or crash-safe host persistence;
- telemetry transport, trusted audit provenance, screenshot or capture
  authority, Oracle or Eidolon integration, or retention policy;
- serialization, a wire format, format negotiation, stable scene/snapshot/
  surface/graphics ABI, or compatibility promise; or
- a new occult platform abstraction or nomenclature term.

## Acceptance requirements

Host tests must cover:

- zero, maximum, exhausted, stale, foreign, equal-public-ID/different-brand,
  and nonwrapping service, scene, surface, revision, renderer, attempt, lease,
  ready, and receipt identities;
- successful preparation plus malformed, invalid, oversized, competing, and
  full-slot preparation with exact ownership return and complete state
  equality on rejection;
- the complete snapshot value beneath the 1,024-byte cap and every checked
  command-count and rectangle-conversion edge;
- exact equality of the committed accessible and machine projections before
  and after publication, with the prepared projection inaccessible at every
  earlier phase;
- endpoint leasing, duplicate leasing, immutable repeated snapshot reads,
  ready return, wrong endpoint and wrong revision, and proof that readiness
  alone never changes public state;
- the first failure at unleased, leased, and ready phases; one fresh endpoint
  and attempt; rejection of every old-generation owner; preservation of the
  prepared candidate; and exact `restart_exhausted` behavior on a second
  failure;
- trusted receipt creation, wrong/foreign/stale/duplicate receipt rejection,
  competing ready owners, exact-once publication, and producer capacity
  release only after successful publication or explicit retirement;
- complete reachable-state enumeration for the declared single-prepared,
  two-renderer-generation model, plus directed retirement and exhaustion tests;
- two valid protected source sentinels of different byte lengths producing
  byte-identical snapshots, public redaction, error shapes, and observation
  shapes, with no raw, encoded, truncated, or digested sentinel in generated
  test artifacts;
- explicit evidence that protected-only work may still change operation,
  revision, backpressure, and cadence metadata, so acceptance cannot be read as
  a timing-noninterference claim;
- static content-free errors, no ambient observation or telemetry sink, and
  one logical-clear path for owned scene text across rejection and retirement,
  with no claim that dropping a protocol owner performs a transition; and
- compile-fail ownership/privacy coverage showing that controls, endpoints,
  leases, ready owners, receipts, prepared revisions, private snapshots, and
  service owners cannot be cloned, formatted, hashed, publicly constructed, or
  converted through implicit content-bearing string or byte access.

Acceptance also requires formatting, warning-denied Clippy and rustdoc, the
complete configured host suite, every established QEMU regression, and
`normal-exclusion`. The normal kernel dependency tree must exclude the service
crate, and ordinary-image inspection must exclude every proof marker and
private sentinel. No new QEMU or VirtualBox result is required because this
proposal changes no boot, kernel, ABI, vessel, or native image path.

Before acceptance, the threat model, roadmap, architecture/current-state
documents, and notebook status must be updated to describe the implemented
boundary and evidence. Those acceptance updates are intentionally not part of
the proposal checkpoint.

## Consequences

Anomalous gains a falsifiable transaction boundary between canonical semantic
preparation and an external presentation mechanism. Producer pressure is
explicit, renderer failure cannot expose a prepared semantic revision, and one
fresh renderer may retry the same private candidate without making old work
valid again. Human, accessibility, and machine semantics become public together
only after the trusted host reports completed presentation.

The proof also exposes the remaining gap honestly. Its receipt is a trusted
host assertion, its renderer snapshot is a local private representation, and
its renderer may produce incorrect or deceptive output. A later native
decision must define copied transport, task and surface authority, actual
presentation evidence, supervision composition, and privacy policy without
turning this host model into a stable ABI by accident.

The strict one-prepared slot intentionally trades throughput for a complete
state space and exact ownership. General queues, coalescing, cancellation,
parallel rendering, and latency policy need separate evidence.

## Alternatives considered

### Commit semantics when the renderer dequeues

Rejected. A renderer fault after dequeue could expose the new machine and
accessibility state while the old human frame remains visible, and it could
release producer capacity before presentation owns the candidate.

### Treat renderer readiness as presentation

Rejected. Readiness is a renderer-controlled lifecycle claim. It proves
neither correct pixels nor completed presentation and cannot replace a trusted
operation-boundary receipt.

### Queue or coalesce multiple prepared revisions

Deferred. FIFO, latest-wins, cancellation, coalescing, memory budgets, and
protected activity leakage are distinct policies. One occupied slot and exact
ownership return make the first live transaction exhaustible.

### Give the renderer the canonical scene owner

Rejected. It would move scene control, machine/action metadata, protected
source ownership, and publication authority into a component that needs only a
redacted render projection.

### Use revision numbers or a snapshot digest as authority

Rejected. Both are copyable correlation data. A digest may help compare bytes
but cannot prove holder, freshness, presentation, or authorization.

### Define the native scene/surface wire now

Deferred. A host-only state machine can first prove transaction ownership,
backpressure, retry, and semantic publication without simultaneously adding a
kernel operation, task grants, shared memory, parser, or stable ABI.

### Introduce an occult name for the service

Rejected. This is a bounded composition of existing scene, service,
supervision, and presentation concepts, not a new platform-level abstraction.
Conventional searchable terminology is more precise.
