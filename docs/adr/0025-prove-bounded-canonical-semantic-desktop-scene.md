# ADR 0025: Prove a bounded canonical semantic desktop scene

- Status: Proposed
- Date: 2026-09-19

This record proposes one separate host proof in which a single immutable
desktop-scene revision derives an accessible human render plan, a first-class
accessibility tree, and a machine-readable semantic projection together. The
proof has eight exact nodes, two actions, fixed logical geometry, explicit
label disclosure, and a complete bounded state matrix. It does not define a
compositor, window or surface protocol, input router, action executor, stable
ABI, or normal-image desktop runtime.

## Context

ADR 0001 requires people and machines to consume projections of one typed
system model rather than reconstructing one another's interfaces. ADR 0007
requires visual depth to remain subordinate to labels, borders, focus,
keyboard operation, semantic accessibility, and nonvisual state. ADR 0024 now
proves that a fixed ring-3 task can present validated pixels without receiving
the framebuffer mapping, but explicitly leaves authoritative desktop state
above that raw presentation boundary.

The next slice must prevent three architectural traps. A renderer-owned object
tree would tempt machine clients and assistive technology to scrape pixels or
private renderer state. A separately authored accessibility sidecar could
drift from visible controls and actions. A machine-only object API could expose
actions or authority that people cannot discover and inspect.

This first scene proof should remain finite enough to exhaust. It must not hide
a general widget toolkit, layout engine, window manager, or policy service
inside a crate whose evidence covers only one fixture.

## Decision

### Add a separate host-only scene proof

Add a dependency-free `anomalous-desktop-scene` crate beside the existing
session proofs. It is `no_std`, allocation-free, and unsafe-free. It is not
linked into the kernel, `anomalous-abi`, ADR 0024's ring-3 image, a vessel, or
the normal boot image, and it defines no serialized or stable format.

`desktop_scene` and related names are deliberately conventional. This proof
does not introduce a new occult platform abstraction.

The crate owns one exact logical scene with a 1024x768 viewport and these slots
in canonical preorder:

| Order | Slot | Role | Parent |
| ---: | --- | --- | --- |
| 0 | root | desktop | none |
| 1 | masthead | region | root |
| 2 | navigation | region | root |
| 3 | content | region | root |
| 4 | heading | heading | content |
| 5 | status | status | content |
| 6 | primary action | control | navigation |
| 7 | secondary action | control | navigation |

Every slot has fixed checked integer geometry and one nonzero generational node
identity. The primary and secondary controls have exactly one nonzero
generational action identity each. Roles, parents, order, geometry, and action
kinds are validated rather than inferred from labels or pixels. The maximum
tree depth is three levels including the root.

This is an exact fixture schema, not a general tree API. Replacing it with a
variable scene graph requires a later decision and new resource, topology, and
denial-of-service evidence.

### Exhaust one bounded state space

The candidate state contains:

- enabled or disabled state for each of the two controls;
- focus at none, primary, or secondary;
- a declared-public or protected status label;
- standard or flat neumorphic depth; and
- standard or reduced motion preference.

Those dimensions form exactly `4 * 3 * 2 * 2 * 2 = 96` candidates. Exactly 64
are valid. The other 32 focus a disabled control and must reject without
changing the committed scene. Motion never produces an animation command in
version 1, so standard and reduced motion have byte-for-byte equal plans apart
from their explicit projection-context tag.

Focus is recorded canonical scene state, not focus discovery or arbitration.
It is distinct from ADR 0023's session-route focus and cannot select an input
route, authenticate a person, prove presence, or authorize an action.

### Commit a complete revision atomically

Construction allocates an unexposed, nonzero, nonwrapping process-local
instance brand and returns one move-only scene owner plus one move-only scene
control. The public generational `scene_identity` remains correlation data. A
trusted host must reserve its complete lineage; equal public identities in two
live owners confer no cross-owner authority.

The initial exact definition becomes committed revision 1 only after complete
validation and projection derivation. Later replacement has two phases:

1. `prepare_revision` verifies the exact control and base revision, preflights
   the next nonwrapping revision, validates the complete candidate, derives all
   bounded outputs, cross-checks their semantic equality, and returns a
   move-only prepared revision. Preparation does not mutate the live scene and
   exposes none of the uncommitted projections.
2. `commit_revision` revalidates the private brand, scene identity, exact base
   and next revisions, and committed lifecycle before one infallible swap. The
   new canonical definition and both precomputed projections become visible
   together. A stale, replayed, foreign, malformed, or exhausted preparation
   returns its private owner and leaves the prior revision unchanged.

Competing preparations may share a base revision; exactly the first valid
commit succeeds. The scene revision never wraps. Consuming retirement remains
available at the maximum revision without incrementing it, invalidates local
handles before clearing owned label storage, and permits replacement only
through a fresh scene generation and private brand.

Logical clearing is an owned-storage lifetime rule, not secure erasure of
caller copies, compiler temporaries, caches, swap, or hardware.

### Derive human, accessibility, and machine projections together

Every committed scene owns one precomputed projection pair. Borrowing it gives:

- an `accessible_render_plan` containing fixed semantic paint commands and an
  eight-node accessibility tree; and
- a `machine_scene_projection` containing the same eight nodes plus two ordered
  action descriptors.

Both carry the exact scene identity, revision, fixed viewport, depth and motion
context, canonical node order, parentage, roles, disclosure, enabled state,
focus, and revision-bound action references. No caller can supply an
independent accessibility label, tree, state, focus, or action set. Projection
after commit is infallible; one side cannot succeed without the other.

Standard depth produces exactly 25 paint commands. Flat depth removes only the
two highlight and two shadow commands, producing 21. Both modes retain labels,
region borders, control outlines, enabled-state markers, and the explicit
focus outline. Each projection always contains eight accessibility records,
eight machine-semantic records, and two machine action descriptors. Protected
label length or content changes none of those counts, geometry, order, or
tokens.

Paint commands carry semantic color and shape tokens rather than pixels,
device formats, font metrics, locale state, callbacks, or Rite payloads. ADR
0024 remains the separate presentation mechanism beneath a future renderer.

### Keep action and focus references non-authoritative

Every emitted action reference binds the exact public scene identity, committed
revision, node identity, action identity, and action kind. It is a selector,
not authority. Equal scalar values, labels, coordinates, focus positions,
pixels, or role tags never invoke anything.

If the local proof resolves an action or traverses focus, it uses a separate
move-only handle bound to the unexposed scene instance and exact revision. The
owner rejects a stale or foreign handle before inspecting current node state.
Resolution returns semantic metadata only and performs no effect. A future
invocation path must still revalidate the current scene and enabled state,
authenticate its principal, and pass sigil and policy checks.

Canonical focus traversal visits enabled controls in primary-then-secondary
preorder, wraps in both directions, and never sorts by geometry, label content,
hash order, or protected data. Machine action selection is explicit and does
not silently inherit the human focus target.

### Make label disclosure explicit

The proof has two move-only bounded UTF-8 text owners:

- `declared_public_text` is an intentional caller assertion that the label may
  enter both local projections. The crate does not verify that assertion or
  authorize logging, persistence, transmission, or screenshots.
- `protected_text` owns bytes that never enter either projection. Both sides
  receive only the same fixed typed redaction placeholder.

Both types accept at most 96 bytes, require nonempty UTF-8, and reject tabs,
line breaks, control scalars, bidirectional overrides, and the frozen invisible
format set. This reduces spoofing in the one-line fixture but does not claim
homoglyph resistance or locale-aware text security.

Only the nonactionable status slot may carry protected text. A protected
actionable or focusable node is rejected because neither a person nor a machine
could inspect the action label. Node existence, role, fixed geometry, and
disclosure class remain public in this proof; only protected label bytes and
their exact length are confidential.

Ordinary label text such as "verified", "trusted", "consent", or "system"
cannot create a privileged role, secure-attention surface, identity proof, or
policy result. Version 1 has no such role.

### Keep diagnostics content-free

Errors format only as static codes. The optional privacy observation contains
only a closed event and result plus `content_redacted=true` and
`history_persisted=false`. It omits labels, disclosure class, identities,
revisions, counts, geometry, lengths, excerpts, digests, and timestamps.
Neither safe formatting shape authorizes a telemetry sink or retention.

Prepared definitions, rejections that return private ownership, scene owners,
projection owners, local action/focus handles, resolution owners, and
retirement owners remain move-only and non-formatting. Scalar identities,
roles, tokens, and revision-bound references may be copied for matching, but
no API accepts them alone as authority.

## Required invariants

- Exactly one privately branded live owner and control govern a scene
  incarnation; public numbers never confer authority.
- A committed revision is complete, immutable to readers, and nonwrapping.
- Preparation validates and derives both projections without mutating the live
  scene; commit publishes the canonical definition and projection pair once.
- The fixed topology, geometry, roles, identities, actions, state, disclosure,
  focus, and all output budgets agree before commit.
- Every node appears exactly once and in the same order in the accessibility
  and machine projections. Every action reference and focus fact is identical.
- Human state never depends only on color, highlight, shadow, or motion.
  Labels, borders, outlines, and state markers remain in flat and reduced
  modes.
- Protected label bytes, lengths, excerpts, and digests affect no projection
  content, geometry, order, count, error, observation, or action/focus path.
- Rejection is failure-atomic and returns private ownership. Retirement remains
  possible after revision exhaustion and clears owned storage.
- Scene focus cannot select a session route. Action and focus references cannot
  execute an effect or grant authority.

## Non-goals

This decision does not define or implement:

- a compositor, window server, window/surface protocol, z-order, occlusion,
  clipping, hit testing, damage, animation, or application surface;
- input routing, pointer/touch/IME handling, focus arbitration, secure
  attention, trusted chrome, consent, clipboard, drag and drop, or screen
  reading;
- action execution, invocation, preview/effect binding, authentication, sigil
  checks, policy, audit, cancellation, or compensation;
- general scene graphs, dynamic layout, fonts, shaping, localization, scaling,
  themes, user customization, multiple displays, or a widget toolkit;
- pixels, GPU commands, ADR 0024 transport integration, capture authority, or
  Eidolon integration;
- serialization, a wire format, stable ABI, persistence, concurrency, threads,
  SMP ordering, crash recovery, secure erasure, or side-channel resistance; or
- WCAG, platform accessibility, usability, or visual-design certification.

## Acceptance requirements

Host tests must cover:

- zero, duplicate, wrong-slot, wrong-role, wrong-parent, wrong-geometry, stale,
  cross-scene, and exhausted scene, node, action, and revision identities;
- empty, exact-limit, over-limit, malformed UTF-8, control, line-break, bidi,
  and invisible-format text plus complete logical clearing;
- the complete 96-candidate matrix with exactly 64 accepts and 32
  focus-disabled rejections;
- exact 25/21 paint-command, eight-node accessibility, eight-node machine, and
  two-action budgets against an independent fixture oracle;
- repeated deterministic projection, canonical focus traversal, exact
  human/accessibility/machine role-state-focus-action parity, and the exact
  permitted standard-versus-flat difference;
- protected labels of different lengths producing identical redaction,
  geometry, counts, order, errors, and observation shape, with protected action
  or focus injection rejected;
- wrong control, equal public identity with wrong private brand, competing and
  stale preparations, replay, maximum revision, retirement, and stale handles
  against a fresh owner;
- public action references failing to resolve without an instance-bound local
  handle, disabled actions refusing resolution, and machine-explicit selection
  remaining independent of human focus;
- fixed palette contrast for the fixture, while making no certification claim;
  and
- compile-fail ownership/privacy coverage for every sensitive owner and
  absence of implicit formatting, hashing, dereference, conversion, cloning,
  or construction surface.

Acceptance also requires formatting, warning-denied Clippy, the complete
configured host suite, the established non-VirtualBox QEMU regression matrix,
and normal-image exclusion. VirtualBox is not required because this host-only
crate changes no boot, kernel, ABI, or image path.

## Consequences

Anomalous gains a falsifiable first form of its "one world model, multiple
projections" thesis. Human rendering, accessibility, and machine inspection can
be compared at the exact revision and action identity rather than reconciled
after pixels exist.

The proof is intentionally not reusable desktop infrastructure. Its exact
slots and geometry make complete state and output evidence tractable. A later
decision may generalize the model only after preserving atomic revision,
disclosure, projection-parity, action-reference, and resource-bound invariants.

The following native slice can place this accepted contract inside a
supervised user-space renderer and feed its render plan through ADR 0024's
bounded display path. Window lifecycle, input/focus policy, and action
invocation remain separate decisions.

## Alternatives considered

### Make the framebuffer or screenshot authoritative

Rejected. Pixels lose roles, relationships, action identity, disclosure, and
nonvisual state and force machine clients to scrape a human projection.

### Let the renderer author a separate accessibility tree

Rejected. Independently mutable visible and accessibility state can drift and
create controls that exist for only one client class.

### Expose a machine-only desktop object API

Rejected. It could create undiscoverable actions or state unavailable to the
person affected by them.

### Define a general compositor and window protocol now

Deferred. That would combine lifecycle, resource ownership, ordering, input,
policy, rendering, and failure recovery before the canonical-state invariant
has independent evidence.

### Put the semantic scene in the kernel

Rejected. Roles, labels, layout, accessibility, and interaction policy do not
require supervisor privilege and would add avoidable privileged complexity.
