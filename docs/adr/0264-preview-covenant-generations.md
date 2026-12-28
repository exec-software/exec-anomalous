# ADR 0264 — Preview Covenant generations

Accepted for the Linux-hosted preview on 2026-12-28.

## Context

Changing one compiler should not require delivering an entire SDK. Equally,
a compiler that needs a newer library must not replace the working one
until the whole set is ready. [ADR 0174](0174-adopt-the-rolling-version-scheme.md)
gives each unit a release number. That number alone says nothing about
compatibility or the bytes offered by a channel.

## Decision

[Split Covenant](../source-units.md#covenant) into a Ny rite that checks
the proposed component graph and a vessel that manages generations. Both
use the [package hierarchy](../package-layout.md). The Linux bootstrap can
operate independently of the managed Ny worker and plan rite, including
when recovering those components.

Bind a private store to an environment, local channel, platform, trusted
Ed25519 public key and operator-provided health check. Verify the signed
channel with OpenSSL. Stage only needed objects, by content digest. Check
the entire candidate, including retained dependencies. Have the operator
review the plan and supply its digest. Run the health check in a separate
Linux namespace using Bubblewrap before selecting the candidate. A
package cannot provide a lifecycle script for the manager to run.

Serialize writers. Publish the complete selection through one atomic
selector and retain known good selections. Resolve requested components
together under the same lock, checking every path before returning any
of them. For operator rollback, revalidate the retained selection and
publish it as a new generation. Keep the highest accepted channel
sequence. Compare component versions with the active selection.
Recovery does not restore old grants or migrate a user's data.

## Alternatives

Replacing files in place can expose a compiler with the wrong runtime
after a crash. Shipping a single SDK archive avoids that mismatch only
if activation also switches the entire archive. It still requires a full
transfer for a one-component fix. A complete selection of individually
addressed components separates that transfer cost from activation.

## Consequences

Keeping recovery objects costs storage. A local operator controls the
store, key and health program. These checks detect damaged objects and
reject failed health checks. A trusted publisher can still ship a defect
outside the test's coverage. Installation and execution remain separate
decisions. The Dimension admission contract does not grant the command
line authority over the kernel.

[ADR 0006](0006-reliquary-and-covenant.md) remains the proposed native
design. A guest loader, boot recovery, unattended updates, service
authentication, mutable-data migrations and reclamation of retained
versions need their own qualification. In particular, [object
liveness](0239-track-object-liveness-for-cleanup.md) protects in-use
versions in specific kernel profiles. This hosted store has no such
kernel binding.

## Verification

Verify both [source pins](../source-units.md#covenant). In a disposable
private store, follow the [operator workflow](../../specs/system/package-management.md#operator-workflow).
Change only the compiler and compare the retained objects. Refuse a
mismatched graph, damaged object, stale plan or failed health check
without changing the selected generation. Reopen the store and verify
that rollback restores the retained releases under a newer generation.

The vessel's `tests/anomalous.sh` uses the host
[program inspector](../../tools/xtask/src/program_manifest.rs). Run
`./setup.sh` before building the inspector. The
[assembled workspace](0265-assemble-the-public-workspace-during-setup.md)
mounts the console fixture at `crates/program-manifest/fixtures/console.nil`.
The earlier workspace at `17b5601` kept the same bytes under
`crates/anomalous-program-manifest`. The [inspection test](https://github.com/exec-software/exec-anomalous-vessels-covenant/blob/c669d949282bdb47c8129a47f6aec56549fb56d9/tests/anomalous.sh)
passed at both `17b5601` and `0f24885` with an inspector built from each
revision and the [Dimension admission contract](https://github.com/exec-software/exec-anomalous-dimension/pull/7).
An attended approval for the exact plan could not publish a signed but
invalid console image. The original image remained selected.
