# Covenant package architecture

Covenant (package manager) updates the components of an application or SDK
together as one environment. A **component** is the unit of delivery.
A **generation** is the complete set selected for use. Updating the NIL
compiler, for example, can reuse the installed runtime and library objects
when the resulting set still satisfies their compatibility requirements.

## Hosted Linux preview

[ADR 0264](../../docs/adr/0264-preview-covenant-generations.md) covers the
local command line. [Two source units](../../docs/source-units.md#covenant)
provide the Ny plan validator and the generation manager. A source pin
selects what to build. It confers no right to install or execute it.

1. Check the local channel against an independently trusted Ed25519 public
   key. Verify the content of each selected object. An authentic release
   can still be incompatible with the other installed components.
2. Validate the entire candidate graph, including unchanged components.
   Stage content by digest, away from the selected generation. Never
   overwrite a live executable to install a new release.
3. Keep the last known good selection while checking the candidate.
   Serialize writers and publish the complete selection with one atomic
   switch. Refusal before the switch leaves the previous selection in use.
4. For operator rollback, check the retained selection and publish its
   components as a new generation. Retain the manager itself where it
   belongs to that selection. Keep mutable user data outside this operation.

The channel sequence identifies a release. The local generation number
identifies an activation. A rollback from release 2 to release 1 can
therefore create local generation 3. The highest accepted channel sequence
remains 2. Compare component versions with the current selection, even
after rollback.

This preview runs no package hooks or data migrations. A signature
authenticates release metadata. It cannot prove that the package is safe,
that every application will start, or that a schema change can be undone.
The host and its trust configuration remain part of the trusted base.
A package check supplies no [execution authority](transaction-authority.md).

### Operator workflow

Use a private Linux store. Provision the public key independently of the
release directory. Choose a health executable you control. The host runs
it in a Bubblewrap namespace against the candidate before activation.
Keep the bootstrap outside the generation it manages.

An optional final `INSPECTOR` argument to `init` pins a trusted Anomalous
`xtask` executable for the health check. The [console example](https://github.com/exec-software/exec-anomalous-vessels-covenant/blob/c669d949282bdb47c8129a47f6aec56549fb56d9/examples/console-health)
checks a bounded program image against a service ceiling without running
the image. This can reject a correctly signed release containing an
invalid replacement.

```sh
covenant STORE init ENV CHANNEL PLATFORM PUBLIC_KEY HEALTH [INSPECTOR]
covenant STORE status
covenant STORE check
covenant STORE check RELEASE
covenant STORE apply RELEASE PLAN_DIGEST
covenant STORE resolve NAME OTHER_NAME
covenant STORE rollback
covenant STORE rollback ROLLBACK_DIGEST
```

Substitute the store and operator configuration on the first line.
Use `status` to read the selector and `check` to verify installed content.
Review the proposed change from `check RELEASE` before using its digest
with `apply`. Running `rollback` without a digest previews a separate
plan. Review that plan and use its own digest to commit. A conflict
requires a fresh preview. A digest binds the choice to a plan. It
does not authenticate the person making the choice.

Request one or more related components in a single `resolve` call.
Covenant checks every path under the same lock before printing any
result. Separate calls can observe different generations.

If the most recent recovery selection is damaged, use `status` to
find up to four retained hashes. Use an exact hash to preview another
selection, then confirm that specific preview. Committing consumes
that recovery point and any newer ones skipped.

```sh
covenant STORE rollback --to RETAINED_HASH
covenant STORE rollback --to RETAINED_HASH ROLLBACK_DIGEST
```

The [Dimension development kit](https://github.com/exec-software/exec-anomalous-dimension/pull/7)
provides a separate hosted `anomalous.covenant` admission contract.
People and agents use the same `org.anomalous.covenant.environment`
operations, `check`, `update` and `rollback`. The standalone CLI relies
on control of the private store. It does not broker native warrants.

## Native design

The following architecture is proposed for Anomalous. The Linux command
does not install packages in a guest, switch a boot image or implement a
native Reliquary loader.

Under [ADR 0184](../../docs/adr/0184-one-root-and-tagged-files.md), native
Reliquaries live in the single file root and have no extension. Admission
validates the artifact against its canon. A package plan identifies the
scoped object and version, and activation rechecks authority. Repository
filenames and foreign adapter paths follow their own conventions. Transport
and resource budgets must never silently truncate names. The package format
encoding and loader remain unimplemented.

### Core model

A **Reliquary** is an immutable, signed, metadata-rich artifact. A
**covenant_manifest** is a declarative statement of desired environment state.
The **Covenant** vessel resolves that statement into a graph and proposes an
atomic transition between generations.

The content-addressed store separates immutable artifacts from mutable state.
Activation changes references to a complete generation rather than editing a
live installation file by file.

### Transaction phases

1. **Resolve** versions, variants, platform constraints, and policy.
2. **Explain** the complete plan, including downloads, removals, sigils,
   services, storage impact, trust changes, and known irreversibility.
3. **Authorize** against policy and explicit human or enterprise gates.
4. **Fetch** from one or more configured archives.
5. **Verify** hashes, signatures, transparency evidence, provenance, and SBOM.
6. **Stage** into an isolated, immutable generation.
7. **Validate** declared health checks without ambient system authority.
8. **Activate** the generation atomically.
9. **Observe** health and offer automatic or operator-directed rollback.

A failed transaction before activation has no visible partial installation.

### Reliquary goals

Reliquary is intended to be both the native executable framing and the package
distribution artifact, not merely a wrapper around a foreign binary. The first
revision may carry conventional architecture-specific machine code while its
native entry records, segment descriptions, semantic schemas, and governed
context mature. Later execution forms must remain expressible without breaking
older readers.

The format should be versioned and chunked so readers can ignore unknown
optional sections. Candidate sections include:

- one or more architecture-specific code payloads;
- semantic object and rite schemas;
- human-facing presentation metadata;
- AI-facing context with explicit ownership and disclosure policy;
- requested sigils and resource intent;
- dependency constraints and compatibility tier;
- cryptographic identity and signatures;
- source and build provenance;
- software bill of materials;
- debug maps, symbols, and crash-unwinding data; and
- deterministic health-check declarations.

Executable code and context have separate trust labels. A valid signature does
not make embedded instructions, model context, or prompts trustworthy.

The kernel should not parse the full format. A constrained loader vessel
validates a Reliquary and passes a compact launch contract across a narrow
kernel ABI.

### Lifecycle behavior

Traditional package scripts often execute arbitrary code with ambient root
privilege. Covenant instead describes lifecycle work as typed rites with
declared inputs, outputs, side effects, network access, and required sigils.
Compatibility hooks run inside a temporary circle and produce an audit record.

User data, secrets, databases, and caches are not blindly rolled back with an
artifact generation. Their migration and compensation behavior must be declared
separately.

### Human and AI clients

The GUI and exec-hag receive the same structured transaction plan. A human may
see an accessible visual explanation while an agent consumes the plan's schema,
but both approve the same digest and policy decision. An AI cannot convert
uncertainty into authority or suppress material effects from the human view.

### Foreign ecosystems

Adapters may ingest packages from Linux distributions, language registries,
Windows installers, or other ecosystems. An adapter is an isolated vessel that:

- resolves foreign metadata;
- captures content into the immutable store;
- produces provenance and an SBOM where possible;
- translates lifecycle work into constrained rites; and
- declares the veil required to execute the result.

Imported packages never become “native” merely by being copied into the store.
Their trust and compatibility origin remains visible.

### Enterprise surface

The open Covenant protocol can support commercial policy archives, signed
release channels, fleet generations, attestations, compliance reporting, staged
rollout, support lifecycles, and managed recovery. Those services do not alter
the MIT rights of the open-source core.
