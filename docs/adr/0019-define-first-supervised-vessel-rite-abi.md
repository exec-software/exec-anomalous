# ADR 0019: Define the first supervised-vessel rite ABI

- Status: Proposed
- Date: 2026-09-13

This record proposes the first deliberately small kernel/user boundary for
future shell and display-manager vessels. It is not a stable syscall ABI, not a
Canticle runtime, not a package lifecycle, and not a promise that the current
operation numbers survive pre-alpha.

## Context

ADR 0018 proved that a persistent supervisor can observe one failed vessel
generation, authorize a bounded destructive restart, and resume after a clean
replacement. The next foundational question is what a useful vessel can ask the
kernel to do without becoming another privileged ring-0 subsystem.

The current bootstrap shell is intentionally in-kernel. It is useful for bringup
and tests, but it is not the final shell. The display manager should likewise
become a supervised user-space vessel rather than a graphics policy engine
inside the kernel. Both need a shared, typed, capability-explicit boundary that
works for people and machines.

The native kernel and rite transport target is x86-64. Required 32-bit x86
application compatibility, including future Win32 support, belongs in a
versioned user-space compatibility veil that translates foreign pointer widths,
calling conventions, handles, and object models into the same fixed-width
native rites. It does not create an IA-32 kernel target or let a foreign ABI
become the kernel's control surface.

## Decision

Add a transport-free `rite` prefix to `anomalous-abi`. A rite is the smallest
low-level kernel operation a launched vessel may request after it already holds
the relevant authority. This ABI layer is below Canticle and below the semantic
control envelope: Canticle may compile to rites, and machines may construct the
same structured requests directly, but neither route receives ambient authority.

The first proposed operations are:

- `console_write`, for bounded diagnostic or terminal text/event output;
- `input_read`, for one bounded physical-input delivery;
- `task_exit`, for explicit vessel termination;
- `task_yield`, for cooperative scheduling without authority transfer; and
- `display_update`, for bounded framebuffer/display-surface updates.

Each operation maps to one required right bit. Unknown operations remain ordinary
integer data and fail closed as `bad_operation`. Unknown payload kinds, reserved
fields, unknown rights bits, and oversized payload claims fail before payload
interpretation. Missing rights fail as `denied`. Empty input queues should return
`would_block` rather than spinning or implicitly blocking.

The `rights_present` field is a caller declaration, not authority. It may narrow
the trusted grant recovered by the kernel for one request, but every declared
bit must be a subset of that grant and the operation's required bit must appear
in both. Grants and reply sequences bind to an exact task incarnation; a
replacement vessel receives a fresh grant and sequence.

Define two initial grants without merging policy:

- `shell_minimum = console_write | input_read | task_exit`; and
- `display_manager_minimum = display_update | input_read | task_exit`.

The split is intentional. A text shell should not automatically submit display
patches, and a display manager should not automatically write terminal/diagnostic
text. Future sigils may grant both, but the minimum vessels stay distinct.

## Consequences

If accepted, this becomes the first reusable shape for moving the bootstrap
shell and display manager out of ring 0. It gives the kernel a small, auditable
contract to prove before richer Canticle, packages, compositor policy, or foreign
compatibility enter the picture.

The cost is committing to another pre-alpha ABI surface that must be guarded
carefully. The current implementation remains transport-free: the ABI crate is
consumed by an architecture-neutral kernel admission module, but there is no
x86-64 rite gate, loader, general syscall table, compositor, package resolver,
compatibility veil, or userland shell accepted by this decision.

The admission module holds a kernel-owned grant and monotonic, non-copyable
sequence for one exact task incarnation. It enforces an independent 4 KiB cap,
checked envelope length, and operation/payload-prefix compatibility. It returns
either a payload-free rejection or a non-copyable prepared guard containing only
sanitized metadata. Admission and completion both query the kernel task table
for the exact running incarnation. The guard exclusively borrows the channel
and persists a pending marker. Fallible body validation and execution preflight
must finish before completion.
Successful non-input operations then expose only an infallible, unit-returning
commit path that constructs the reply afterward; input would-block and all
errors use no-commit paths. An abandoned, forgotten, stale, or miscompleted guard
closes the channel. The module never receives a payload pointer or payload bytes,
so content validation remains operation-specific.

## Acceptance evidence required

Before acceptance, the repository needs a kernel proof that a ring-3 vessel can
invoke at least `console_write`, `input_read` with `would_block`, and `task_exit`
through a fixed feature-only x86-64 gate. The proof must show exact rights
checks, size limits, unknown operation rejection, no private payload leakage in
serial telemetry, and normal-image exclusion of all feature-only gate and
fixture payloads. Every copied prefix must have a padding-free, compile-time
checked layout; all reserved reply bytes must be written as zero.

Host tests must also prove the allocation-free ABI layout, known/unknown value
behavior, shell/display grant separation, and failure ordering: operation and
header validation before payload interpretation, rights before execution, and
size checks before copying.

The ABI helper validates only the self-consistency of a caller declaration. The
kernel admission layer owns authoritative grant, liveness, metadata-shape, and
size policy, including its documented error precedence; success from the ABI
helper alone never permits execution.

## Alternatives considered

### Reuse the semantic invocation envelope directly

The semantic envelope is for higher-level intent, preview, and commit flows. The
kernel still needs a narrower internal boundary for simple operations after a
vessel has already been admitted with explicit rights.

### Make IA-32 or a foreign application ABI native to the kernel

That would couple the substrate to legacy pointer widths, calling conventions,
and object models. A compatibility veil can preserve Windows and other 32-bit
application behavior while translating into one x86-64-native, client-neutral
rite boundary.

### Add a POSIX-like syscall table now

That would import process/file assumptions before Anomalous has packages,
objects, display surfaces, or Canticle effects. The rite prefix keeps the first
contract smaller and typed.

### Keep shell/display in ring 0 longer

That would postpone the supervision lesson we just proved. The design goal is to
make policy-rich services restartable vessels while the kernel provides the
small hard substrate.
