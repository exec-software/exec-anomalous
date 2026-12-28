# ADR 0239 — Track object liveness for Storage Cleanup

Accepted for the pre-alpha document and hosted desktop profiles on 2026-12-27.

## Context

A display name, age or hidden flag says nothing about whether the last
copy of a file is expendable. Another view may retain its version. A
driver can still have an I/O request in flight after the initiating task
faults. Cleanup must leave live software, recovery data and user settings
intact. [ADR 0184](0184-one-root-and-tagged-files.md) defines the flat
namespace. The [filesystem contract](../../specs/system/filesystem.md)
assigns retention, queries and transactions to supervised services.

## Decision

Use a bounded [kernel table](../../kernel/src/object_liveness.rs) for
each supervisor instance. Track a store, object and immutable version
across views. Bind origin and active leases to kernel custody or the
exact user task incarnation. A task identity identifies a kernel resource
owner. The service separately checks the person and their authority.

A pin prevents reclamation. A reservation refuses new pins and requires
the entire current observation, including its generation. A new pin
invalidates an earlier observation even if immediately released. Reject
unknown, protected, stale or busy objects. Exhausted budgets fail closed.
Hold the service task and the reservation through uncertain outcomes until
the storage owner reconciles publication. Teardown cannot recycle a task
with outstanding object leases.

In the opt-in native and ELF document profiles, pin the admitted program
and the client's initial document version before first user execution.
Check both refusals and release the pins only after both tasks are terminal,
all channels are closed and both contexts are withdrawn. This covers the
immutable launch inputs. The RAM service owns subsequent versions.

Ship [Storage Cleanup](https://github.com/exec-software/exec-anomalous-vessels-cleanup)
independently at `vessels/cleanup`. The Ny service filters retired, exclusive
objects and freezes the review. On the hosted desktop a trusted producer
can hand over released payloads to a bounded private store. The profile
owner serializes replacements, checks the exact snapshot and commits its
new deadline with any scheduled removal. The hosted provider has no
native filesystem or kernel grant. No guest ABI changes.

Expose manual review in [Settings](https://github.com/exec-software/exec-anomalous-grimoire-oculus/blob/main/readme.md#review-storage-and-set-a-schedule).
Trash needs explicit selection each time. A saved system schedule is off
by default and never includes trash. Atoma can request the same policy
through [Dimension](https://github.com/exec-software/exec-anomalous-dimension/tree/32f0cb08b462cec2c805fa4675911dc7cc3e1211/code/anomalous.cleanup).
The hosted adapter requires a live agent session, a user request, independent
approvals and attendance at apply. A live chat dispatcher remains open.

## Tradeoffs

A fixed capacity can delay work. Every producer must account for its pins
and retained roots. The hosted store uses staging space and reports logical
payload bytes. It demonstrates selective reclamation without exposing a
general deletion interface. Connecting the native store still requires
authenticated storage events, coverage of opens, mappings and pending I/O,
reference accounting across views, and crash recovery through publication.

## Verification

Run `cargo test -p kernel --lib`, then `./djinn run -- native-document-smoke`
and `./djinn run -- elf-document-smoke`. Each launch reports the
protected input and pinned document counts observed after both contexts
are withdrawn, then the remaining pins after release. Require one protected
input, one pinned version and zero remaining pins in every scenario,
including faults on both sides of the document save.

In a checkout with the cleanup submodule initialized, run
`./djinn run -- cleanup-smoke` and `./djinn run -- cleanup-atoma-smoke`
with the hosted SDK and matching kit. The first checks allocation,
retained payloads, revalidation, disabled defaults and reopening. The
second tests the real hosted provider with a fixture session. Run
`oculus-commands-smoke`, `oculus-profile-smoke` and `oculus-uniscreen-smoke`
through Djinn for keyboard and pointer controls, persistence and rendering.
